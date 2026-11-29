//! # 数据加载器
//! 
//! 负责从文件系统加载各类数据 (卡片、卡组、逻辑、卡池) 并构建注册器.
//! 
//! # 加载顺序与来源
//! 
//! 数据格式 v2 把数据按**来源物理分离**, 加载时以 `official` -> `local` -> `packs/<name>`
//! 的顺序扫描, 因此用户数据总是覆盖在官方数据之上:
//! 
//! ```txt
//! data/official/<cards|decks|logics|banners>/*.json
//! data/local/<cards|decks|logics|banners>/*.json
//! data/packs/<name>/<cards|decks|logics|banners>/*.json
//! ```
//! 
//! 加载时会进行:
//! - **版本校验**: 读取 `data/version.json`, 版本不符直接失败.
//! - **唯一性校验**: 跨来源不允许出现重复的 `global_id`.
//! - **引用完整性校验**: 卡池引用的卡组与逻辑必须存在.
//! - **标签覆盖性校验**: 硬编码逻辑可能输出的标签组合, 卡组必须都能给出卡片.

use std::{collections::HashSet, fs, path::{Path, PathBuf}};
use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use walkdir::WalkDir;
use crate::{
    domain::{
        banner::TaggedBanner, card::TaggedCard, deck::{EventGroupCondition, TaggedDeck}, ids::GlobalId, logic::definition::{
            LogicVariant,
            TaggedLogicDefinition
        }, origin::Origin, tag_registry::{TagId, TagRegistry}, version::DataVersion
    }, infrastructure::registry::{
        BannerRegistry,
        CardRegistry,
        DeckRegistry,
        LogicRegistry
    }, utils::data_paths::DataPaths
};

/// 加载结果: 四类对象注册器 + 标签注册表.
pub struct LoadedData {
    /// 卡片注册器.
    pub cards: CardRegistry,
    /// 卡组注册器.
    pub decks: DeckRegistry,
    /// 逻辑定义注册器.
    pub logics: LogicRegistry,
    /// 卡池注册器.
    pub banners: BannerRegistry,
    /// 标签注册表 (内置 + 用户).
    pub tags: TagRegistry,
}

/// 加载器.
/// 所有方法均为静态风格.
pub struct Loader;

impl Default for Loader {
    fn default() -> Self {
        Self::new()
    }
}

impl Loader {
    /// 创建一个新的加载器.
    pub fn new() -> Self {
        Self {}
    }

    /// 按数据格式 v3 的目录布局加载**全部**数据.
    /// 
    /// # 流程
    /// 1. 校验 `data/version.json`.
    /// 2. 读取 `data/local/tag_registry.json`, 与内置标签合并为 `TagRegistry`.
    /// 3. 依次加载 official / local / packs 的卡片、卡组、逻辑、卡池, 并逐个校验标签.
    /// 
    /// # 错误
    /// 版本不符、Id 重复、标签未注册、活动组键不属于 `event` 命名空间、
    /// 引用缺失、标签覆盖不足等都会返回错误.
    pub fn load_all(&self, paths: &DataPaths) -> Result<LoadedData> {
        DataVersion::load_and_verify(paths.root())
            .with_context(|| format!("数据格式版本校验失败 - dir: {}", paths.root().display()))?;

        // 0. 标签注册表: 内置标签 + 用户标签
        let tag_registry = TagRegistry::load(&paths.local())
            .with_context(|| format!("标签注册表加载失败 - dir: {}", paths.local().display()))?;
        tracing::info!(
            tags = tag_registry.tag_count(),
            namespaces = tag_registry.namespace_count(),
            "标签注册表已加载"
        );

        // 1. 卡片
        let card_registry = CardRegistry::new();
        let mut seen_cards = HashSet::new();
        self.for_each_source(paths, "cards", |origin, path| {
            let card: TaggedCard = Self::read_json(path, "Card")?;
            Self::bind_origin(&card.origin, origin, card.global_id, "Card", path)?;
            Self::check_unique(&mut seen_cards, card.global_id, "Card", path)?;
            Self::check_object_tags(&tag_registry, &card.tags, "Card", card.global_id, path)?;

            let id = card.global_id;
            card_registry.insert(card);
            card_registry.insert_path(id, path.to_path_buf());
            Ok(())
        })?;

        // 2. 卡组
        let deck_registry = DeckRegistry::new();
        let mut seen_decks = HashSet::new();
        self.for_each_source(paths, "decks", |origin, path| {
            let deck: TaggedDeck = Self::read_json(path, "Deck")?;
            Self::bind_origin(&deck.origin, origin, deck.global_id, "Deck", path)?;
            Self::check_unique(&mut seen_decks, deck.global_id, "Deck", path)?;
            Self::check_object_tags(&tag_registry, &deck.tags, "Deck", deck.global_id, path)?;
            Self::check_deck_tags(&tag_registry, &deck, path)?;
            Self::check_unsupported_event_conditions(&deck, &tag_registry, path)?;

            let id = deck.global_id;
            deck_registry.insert(deck);
            deck_registry.insert_path(id, path.to_path_buf());
            Ok(())
        })?;

        // 3. 逻辑定义
        let logic_registry = LogicRegistry::new();
        let mut seen_logics = HashSet::new();
        self.for_each_source(paths, "logics", |origin, path| {
            let logic_def: TaggedLogicDefinition = Self::read_json(path, "Logic")?;
            Self::bind_origin(&logic_def.origin, origin, logic_def.global_id, "Logic", path)?;
            Self::check_unique(&mut seen_logics, logic_def.global_id, "Logic", path)?;

            if let LogicVariant::Hardcoded { executor_name } = &logic_def.variant {
                if !logic_registry.contains_hardcoded_executor(executor_name) {
                    anyhow::bail!(
                        "Logic `{}` 引用了未注册的硬编码执行器 (Hardcoded Executor) {} - file: {}",
                        logic_def.global_id, executor_name, path.display()
                    )
                }
            }

            logic_registry.insert_definition(logic_def);
            
            Ok(())
        })?;

        // 4. 卡池
        let banner_registry = BannerRegistry::new();
        let mut seen_banners = HashSet::new();
        self.for_each_source(paths, "banners", |origin, path| {
            let banner: TaggedBanner = Self::read_json(path, "Banner")?;
            Self::bind_origin(&banner.origin, origin, banner.global_id, "Banner", path)?;
            Self::check_unique(&mut seen_banners, banner.global_id, "Banner", path)?;

            Self::check_banner_references(&banner, &deck_registry, &logic_registry, path)?;
            Self::check_banner_coverage(&banner, &card_registry, &deck_registry, &logic_registry, path)?;

            let id = banner.global_id;
            banner_registry.insert(banner);
            banner_registry.insert_path(id, path.to_path_buf());

            Ok(())
        })?;

        Ok(LoadedData {
            cards: card_registry,
            decks: deck_registry,
            logics: logic_registry,
            banners: banner_registry,
            tags: tag_registry,
        })
    }

    /// 遍历全部数据来源 (`official` / `local` / `packs/*`) 中某类对象的目录.
    /// 
    /// `object_dir` 取值为 `cards` / `decks` / `logics` / `banners`.
    /// 目录不存在时静默跳过 —— 允许用户只备份 `data/local/`.
    fn for_each_source<F>(&self, paths: &DataPaths, object_dir: &str, mut f: F) -> Result<()>
    where 
        F: FnMut(&Origin, &Path) -> Result<()>
    {
        // official 与 local 是固定来源
        for origin in [Origin::Official, Origin::Local] {
            let dir = paths.objects(&origin, object_dir);
            self.for_each_json(&dir, &origin, &mut f)?;
        }

        let packs_dir = paths.packs();
        if packs_dir.is_dir() {
            let mut names: Vec<String> = fs::read_dir(&packs_dir)
                .with_context(|| format!("无法读取拓展包目录 - dir: {}", packs_dir.display()))?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .collect();
            names.sort();

            for name in names {
                let origin = Origin::Pack(name);
                let dir = paths.objects(&origin, object_dir);
                self.for_each_json(&dir, &origin, &mut f)?;
            }
        }

        Ok(())
    }

    /// 遍历单个目录下的全部 JSON 文件 (递归).
    fn for_each_json<F>(&self, dir: &Path, origin: &Origin, f: &mut F) -> Result<()>
    where 
        F: FnMut(&Origin, &Path) -> Result<()>
    {
        if !dir.is_dir() {
            return Ok(());
        }

        let mut entries: Vec<PathBuf> = WalkDir::new(dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
            .map(|e| e.path().to_path_buf())
            .collect();
        entries.sort();             // 保证加载顺序稳定

        for path in entries {
            f(origin, &path)?;
        }

        Ok(())
    }

    /// 读取并解析一个 JSON 文件.
    fn read_json<T>(path: &Path, kind: &str) -> Result<T>
    where 
        T: DeserializeOwned
    {
        let data = fs::read_to_string(path)
            .with_context(|| format!("无法读取 {} 定义文件 - file: {}", kind, path.display()))?;
        serde_json::from_str(&data)
            .with_context(|| format!("解析 {} 定义文件中的 JSON 数据失败 - file: {}", kind, path.display()))
    }

    /// 校验对象声明的 `origin` 与其所在目录对应的来源一致.
    /// 
    /// 数据文件里的 `origin` 是冗余但重要的语义字段, 必须与物理位置一致,
    /// 否则"官方数据只读"的保证就失效了.
    fn bind_origin(declared: &Origin, located: &Origin, id: GlobalId, kind: &str, path: &Path) -> Result<()> {
        if declared != located {
            anyhow::bail!(
                "{} `{}` 声明的 origin 为 `{}`, 但其位于 `{}` 来源的目录中 - file: {}",
                kind, id, declared, located, path.display()
            );
        }
        Ok(())
    }

    /// 校验 `global_id` 在全部来源中唯一.
    fn check_unique(seen: &mut HashSet<GlobalId>, id: GlobalId, kind: &str, path: &Path) -> Result<()> {
        if !seen.insert(id) {
            anyhow::bail!("重复声明的 {} global_id `{}` - file: {}", kind, id, path.display());
        }
        Ok(())
    }

    /// 校验对象顶层 `tags` 中的标签 Id 均已注册.
    fn check_object_tags(
        registry: &TagRegistry,
        tags: &HashSet<TagId>,
        kind: &str,
        id: GlobalId,
        path: &Path,
    ) -> Result<()> {
        let context = format!("{} {} - file: {}", kind, id, path.display());
        crate::app::validation::check_tag_ids(registry, tags.iter(), &context)
    }

    /// 校验卡组的成员规则与活动组 (标签 Id 已注册, 活动组键属于 `event` 命名空间).
    fn check_deck_tags(registry: &TagRegistry, deck: &TaggedDeck, path: &Path) -> Result<()> {
        let context = format!("Deck {} - file: {}", deck.global_id, path.display());
        crate::app::validation::check_deck(registry, deck, &context)
    }

    /// 卡组中暂时不允许出现尚未支持的 `IncludeGroups` / `ExcludeGroups`.
    fn check_unsupported_event_conditions(
        deck: &TaggedDeck,
        registry: &TagRegistry,
        path: &Path
    ) -> Result<()> {
        for (event_tag, group) in &deck.event_groups {
            let event_name = registry
                .get_tag(event_tag.0)
                .map(|tag| tag.value)
                .unwrap_or_else(|| event_tag.0.to_hyphenated());
            for cond in &group.conditions {
                match cond {
                    // IncludeIds 执行时会与 Deck::members 取交集, 自动过滤不存在 id
                    // 故这里不需要检查
                    EventGroupCondition::IncludeGroups { .. } |
                    EventGroupCondition::ExcludeGroups { .. } => {
                        anyhow::bail!(
                            "Deck {} 的 EventGroup {} 使用了未支持的 IncludeGroups/ExcludeGroups - file: {}",
                            deck.global_id, event_name, path.display()
                        )
                    }
                    _ => {},
                }
            }
        }
        Ok(())
    }

    /// 校验卡池引用的卡组与逻辑定义存在.
    fn check_banner_references(
        banner: &TaggedBanner,
        deck_registry: &DeckRegistry,
        logic_registry: &LogicRegistry,
        path: &Path,
    ) -> Result<()> {
        if !logic_registry.contains_definition(banner.logic_id) {
            anyhow::bail!(
                "Banner {} 引用了未定义的 Logic {} - file: {}",
                banner.global_id, banner.logic_id, path.display()
            );
        }

        if !deck_registry.contains_including_shadowed(banner.deck_id) {
            anyhow::bail!(
                "Banner {} 引用了未定义的 Deck {} - file: {}",
                banner.global_id, banner.deck_id, path.display()
            );
        }

        Ok(())
    }

    /// 标签覆盖性检验: 硬编码逻辑可能输出的每个 (普通标签, 活动标签) 组合,
    /// 卡池使用的卡组都必须能查到至少一张卡片.
    fn check_banner_coverage(
        banner: &TaggedBanner,
        card_registry: &CardRegistry,
        deck_registry: &DeckRegistry,
        logic_registry: &LogicRegistry,
        path: &Path,
    ) -> Result<()> {
        let Some(tagged_deck) = deck_registry.get_including_shadowed(banner.deck_id) else {
            return Ok(());      // 引用缺失由 check_banner_references 负责报告
        };

        let Some(tagged_logic_def) = logic_registry.get_definition_including_shadowed(banner.logic_id) else {
            return Ok(());
        };

        if let LogicVariant::Hardcoded { executor_name } = &tagged_logic_def.variant {
            let mut missing = Vec::new();
            let combos = logic_registry.hardcoded_possible_output_combinations(executor_name)
                .unwrap_or_default();

            for combo in combos {
                let candidates = tagged_deck.query_cards(card_registry, &combo.0, &combo.1);
                if candidates.is_empty() {
                    missing.push(combo);
                }
            }

            if !missing.is_empty() {
                anyhow::bail!(
                    "Banner {} 中的 Deck {} 缺少 Logic {} 可能输出的 Tag 组合 - file: {}\n{}",
                    banner.global_id, tagged_deck.global_id, tagged_logic_def.global_id, path.display(),
                    missing.iter()
                        .map(|p| format!("  - {:?}", p))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
            }
        }

        Ok(())
    }
}