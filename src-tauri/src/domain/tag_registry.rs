//! # 标签注册表 `TagRegistry`
//! 
//! 数据格式 v3 起, 数据文件中不再直接存储 `命名空间 + 值`, 而是存储**稳定标识**
//! `TagId`. 标签的命名空间归属、技术键 (`value`) 与多语言显示名, 统一由
//! `TagRegistry` 提供.
//! 
//! # 为什么使用 Id
//! 
//! - 标签的显示名需要随界面语言变化, 存储层不应包含任何面向用户的文本.
//! - 标签可以被重新翻译而无需改写所有引用它的数据文件.
//! - 活动标签 (`EventTag`) 复用 `event` 命名空间下的标签实体, 未来的自定义逻辑
//!   只需与普通标签一样调用注册表, 不需要另一套注册与翻译机制.
//! 
//! # UUID 规则
//! 
//! 官方内置标签使用 **Uuid v5**, 由固定种子派生, 因此在不同实例、不同平台上一致:
//! 
//! ```txt
//! ROOT          = v5(UUID_NAMESPACE_DNS, "wishes.gacha")
//! 命名空间       = v5(ROOT, "namespace:{name}")
//! 标签           = v5(ROOT, "tag:{namespace}:{value}")
//! ```
//! 
//! 用户创建的标签使用 **Uuid v7** (时间有序), 持久化在
//! `data/local/tag_registry.json`, 内置标签不写入该文件.
//! 
//! 完整 UUID 对照表见 `docs/tag-ids.md`; 该文档、本文常量与 `data/official`
//! 三者的一致性由 `tests/tag_registry_tests.rs` 强制校验.
//! 
//! # `value` 与显示名
//! 
//! `TagEntity` 同时保留**技术键** `value` 与**显示名** `display`:
//! 
//! - `value` (`pyro` / `5` / `character`) 是与语言无关的稳定键, 用于 CSS 类名、
//!   搜索与调试, 也是 v5 种子的一部分.
//! - `display` 是 `zh-CN` / `en` / `ja` 的显示名, 前端按当前界面语言回退解析.
//! - 用户标签至少记录创建时所用语言的显示名; 未填写时 `display` 为空, 前端回退到 `value`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use anyhow::{bail, Context, Result};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{domain::{localized_string::{DEFAULT_LOCALE, LocalizedString}, origin::Origin, tag::Tagged}, utils::path::atomic_write_json};


/// 用户标签注册表的文件名 (位于 `data/local/` 下).
pub const TAG_REGISTRY_FILE_NAME: &str = "tag_registry.json";

/// 用户标签注册表的格式版本.
pub const TAG_REGISTRY_FORMAT_VERSION: u32 = 1;

/// 内置标签 UUID 的根命名空间: `v5(UUID_NAMESPACE_DNS, "wishes.gacha")`.
pub const ROOT_NAMESPACE: Uuid = Uuid::from_u128(0x8417_97eb_b4c4_5725_810d_a50d_d0c1_7faa);

/// 英文显示名使用的语言标签.
pub const LOCALE_EN: &str = "en";

/// 日文显示名使用的语言标签.
pub const LOCALE_JA: &str = "ja";

/// 命名空间或标签的最大名称长度.
const MAX_NAME_LEN: usize = 64;

/// 标签的全局唯一标识 (`Uuid`).
/// 
/// 序列化为标准 Uuid 字符串, 因此数据文件中看到的是 `"caf9eec5-…"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TagId(pub Uuid);

impl TagId {
    /// 生成一个新的用户标签 Id (Uuid v7, 时间有序).
    pub fn new_v7() -> Self {
        Self(Uuid::now_v7())
    }

    /// 由已有的 `Uuid` 构造.
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// 由 `u128` 构造, 便于以常量形式书写内置标签.
    pub const fn from_u128(value: u128) -> Self {
        Self(Uuid::from_u128(value))
    }

    /// 由 Uuid 字符串解析.
    pub fn parse(s: &str) -> Result<Self, uuid::Error> {
        Uuid::parse_str(s).map(Self)
    }

    /// 内部 `Uuid` 的引用.
    pub const fn as_uuid(&self) -> &Uuid {
        &self.0
    }

     /// 标准 Uuid 字符串.
    pub fn to_hyphenated(&self) -> String {
        self.0.hyphenated().to_string()
    }

    /// 用于界面展示的短标识 (前 8 位十六进制).
    pub fn short(&self) -> String {
        self.to_hyphenated().chars().take(8).collect()
    }
}

impl std::fmt::Display for TagId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_hyphenated())
    }
}

impl From<Uuid> for TagId {
    fn from(value: Uuid) -> Self {
        Self(value)
    }
}

/// 命名空间的全局唯一标识 (`Uuid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NamespaceId(pub Uuid);

impl NamespaceId {
    /// 生成一个新的命名空间 Id (Uuid v7).
    pub fn new_v7() -> Self {
        Self(Uuid::now_v7())
    }

    /// 由已有的 `Uuid` 构造.
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// 由 `u128` 构造.
    pub const fn from_u128(value: u128) -> Self {
        Self(Uuid::from_u128(value))
    }

    /// 由 Uuid 字符串解析.
    pub fn parse(s: &str) -> Result<Self, uuid::Error> {
        Uuid::parse_str(s).map(Self)
    }

    /// 内部 `Uuid` 的引用.
    pub const fn as_uuid(&self) -> &Uuid {
        &self.0
    }

    /// 标准 Uuid 字符串.
    pub fn to_hyphenated(&self) -> String {
        self.0.hyphenated().to_string()
    }

    /// 用于界面展示或技术键的短标识 (前 8 位十六进制).
    pub fn short(&self) -> String {
        self.to_hyphenated().chars().take(8).collect()
    }
}

impl std::fmt::Display for NamespaceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_hyphenated())
    }
}

impl From<Uuid> for NamespaceId {
    fn from(value: Uuid) -> Self {
        Self(value)
    }
}

/// 内置命名空间的 `NamespaceId` 常量.
/// 
/// 执行器与加载器可以直接引用这些常量, 无需在运行时查表.
pub mod namespace_ids {
    use super::NamespaceId;
    use uuid::Uuid;

    /// `game`: 游戏名.
    pub const GAME: NamespaceId = NamespaceId(Uuid::from_u128(0xea6b_bc3e_5148_5608_85fe_0eb9_7560_bcbe));
    /// `type`: 对象类型.
    pub const TYPE: NamespaceId = NamespaceId(Uuid::from_u128(0x29bd_2a12_629f_51aa_92e9_e2a5_14c9_cdd7));
    /// `rarity`: 稀有度.
    pub const RARITY: NamespaceId = NamespaceId(Uuid::from_u128(0x83f3_4857_b483_53eb_8e11_1a62_7000_5d0d));
    /// `fate`: 命途.
    pub const FATE: NamespaceId = NamespaceId(Uuid::from_u128(0x7bfb_0062_ab3e_581f_988b_3f5c_0675_d696));
    /// `attribute`: 属性 / 元素.
    pub const ATTRIBUTE: NamespaceId = NamespaceId(Uuid::from_u128(0x8e7b_af7f_d9a3_5b01_a9a2_7cba_e9b4_16bf));
    /// `profession`: 武器类型.
    pub const PROFESSION: NamespaceId = NamespaceId(Uuid::from_u128(0x59b3_83e5_951d_5a3d_ab26_ea2a_a173_bfbb));
    /// `event`: 活动标签.
    pub const EVENT: NamespaceId = NamespaceId(Uuid::from_u128(0xb848_db07_d6e4_5885_8299_c018_51c1_bbac));
}


/// 内置标签的 `TagId` 常量.
/// 
/// 硬编码执行器只使用这些常量, 不在运行时查表, 因此抽取序列与注册表内容无关.
/// 实际上, 并不是所有标签都会成为抽卡时的依据.
pub mod tag_ids {
    use super::TagId;
    use uuid::Uuid;

    /// `game:genshin`.
    pub const GAME_GENSHIN: TagId = TagId(Uuid::from_u128(0xcaf9_eec5_35d2_5464_938c_ea4a_15b1_0705));
    /// `game:starrail`.
    pub const GAME_STARRAIL: TagId = TagId(Uuid::from_u128(0xf770_207e_6742_5eba_8e87_42e2_948a_bd37));
    /// `type:character`.
    pub const TYPE_CHARACTER: TagId = TagId(Uuid::from_u128(0x1320_3702_2d40_5fd6_b2da_d18d_7822_58b6));
    /// `type:weapon`.
    pub const TYPE_WEAPON: TagId = TagId(Uuid::from_u128(0xc009_861a_7e99_5e7b_8679_46b3_f845_db5e));
    /// `type:light_cone`.
    pub const TYPE_LIGHT_CONE: TagId = TagId(Uuid::from_u128(0x5ac4_1478_7d15_5a2c_a8fc_7004_d89b_2f64));
    /// `rarity:3`.
    pub const RARITY_3: TagId = TagId(Uuid::from_u128(0x673e_76e0_54a2_525d_b7c1_6ce4_bdea_c10a));
    /// `rarity:4`.
    pub const RARITY_4: TagId = TagId(Uuid::from_u128(0xb06e_7e59_0c44_5ec2_aa89_d106_3b9f_c4d4));
    /// `rarity:5`.
    pub const RARITY_5: TagId = TagId(Uuid::from_u128(0xdddf_81c1_3a58_52b6_b0c0_0222_e258_8489));
    /// `attribute:anemo`.
    pub const ATTRIBUTE_ANEMO: TagId = TagId(Uuid::from_u128(0x65e7_0eb7_b3d7_5c39_95ec_7227_5725_ecb4));
    /// `attribute:cryo`.
    pub const ATTRIBUTE_CRYO: TagId = TagId(Uuid::from_u128(0xd2a5_716e_2c7c_5988_a87a_fd0c_1757_dbec));
    /// `attribute:dendro`.
    pub const ATTRIBUTE_DENDRO: TagId = TagId(Uuid::from_u128(0x3838_60ed_26ba_5dca_9489_43f4_0cd8_94a5));
    /// `attribute:electro`.
    pub const ATTRIBUTE_ELECTRO: TagId = TagId(Uuid::from_u128(0x357b_255b_6087_57e9_8de3_23ec_292b_9f76));
    /// `attribute:geo`.
    pub const ATTRIBUTE_GEO: TagId = TagId(Uuid::from_u128(0x9702_2187_9aea_5be6_9610_4246_7f66_fccd));
    /// `attribute:hydro`.
    pub const ATTRIBUTE_HYDRO: TagId = TagId(Uuid::from_u128(0x6435_1dd2_9d12_56ec_81e1_1509_bce3_9c20));
    /// `attribute:imaginary`.
    pub const ATTRIBUTE_IMAGINARY: TagId = TagId(Uuid::from_u128(0x8f76_00d4_53b1_5945_9516_735f_9e82_4070));
    /// `attribute:physical`.
    pub const ATTRIBUTE_PHYSICAL: TagId = TagId(Uuid::from_u128(0x935c_bac4_f52d_5be2_a057_3191_ac8c_9ce6));
    /// `attribute:pyro`.
    pub const ATTRIBUTE_PYRO: TagId = TagId(Uuid::from_u128(0xd418_5f11_bfc6_5168_8a88_513c_7f75_1533));
    /// `attribute:quantum`.
    pub const ATTRIBUTE_QUANTUM: TagId = TagId(Uuid::from_u128(0x654b_6ac2_577a_5b6f_bc47_1b59_41d2_b096));
    /// `fate:abundance`.
    pub const FATE_ABUNDANCE: TagId = TagId(Uuid::from_u128(0x2166_bb5a_ed55_5898_968e_51d4_7b1d_e71d));
    /// `fate:destruction`.
    pub const FATE_DESTRUCTION: TagId = TagId(Uuid::from_u128(0x58a5_1325_4b67_539e_9e1b_6ac7_1ad2_36ca));
    /// `fate:elation`.
    pub const FATE_ELATION: TagId = TagId(Uuid::from_u128(0x302a_5c36_ee3b_5286_81e7_0e28_269a_34f3));
    /// `fate:erudition`.
    pub const FATE_ERUDITION: TagId = TagId(Uuid::from_u128(0xb8ac_218d_6335_5a85_a306_8d84_e246_5c9c));
    /// `fate:harmony`.
    pub const FATE_HARMONY: TagId = TagId(Uuid::from_u128(0x7ff5_7400_6102_5c7a_9b04_8e15_669d_100d));
    /// `fate:nihility`.
    pub const FATE_NIHILITY: TagId = TagId(Uuid::from_u128(0x2830_5d7a_2acb_55f1_b633_7c82_faac_4b59));
    /// `fate:preservation`.
    pub const FATE_PRESERVATION: TagId = TagId(Uuid::from_u128(0xb584_7735_8de9_535b_a364_e06a_8818_257c));
    /// `fate:remembrance`.
    pub const FATE_REMEMBRANCE: TagId = TagId(Uuid::from_u128(0x4224_02f2_3f19_5821_9904_3a51_8e00_dde1));
    /// `fate:the_hunt`.
    pub const FATE_THE_HUNT: TagId = TagId(Uuid::from_u128(0x27ff_eafb_0afa_53e5_953c_9303_afbf_b878));
    /// `profession:bow`.
    pub const PROFESSION_BOW: TagId = TagId(Uuid::from_u128(0xdce3_2322_b194_5ec4_acc6_6e4b_4ecb_dbf0));
    /// `profession:catalyst`.
    pub const PROFESSION_CATALYST: TagId = TagId(Uuid::from_u128(0xcb36_ad78_f70c_553d_9d85_e615_a0be_43ca));
    /// `profession:claymore`.
    pub const PROFESSION_CLAYMORE: TagId = TagId(Uuid::from_u128(0xce7c_3b43_636b_55bf_bafd_cb22_3469_644c));
    /// `profession:polearm`.
    pub const PROFESSION_POLEARM: TagId = TagId(Uuid::from_u128(0x4591_9032_7940_5fea_8bda_d699_c99c_5d1c));
    /// `profession:sword`.
    pub const PROFESSION_SWORD: TagId = TagId(Uuid::from_u128(0x50f6_e98d_2387_5a99_88d6_5772_a88f_50e1));
    /// `event:up`.
    pub const EVENT_UP: TagId = TagId(Uuid::from_u128(0x2ea0_c51d_d106_5a5b_b97f_6a08_499e_c315));
    /// `event:standard`.
    pub const EVENT_STANDARD: TagId = TagId(Uuid::from_u128(0x5cd9_dd53_f91f_5a10_95ba_5e7e_e18f_2a82));
    /// `event:fes`.
    pub const EVENT_FES: TagId = TagId(Uuid::from_u128(0x965e_385e_98f0_56c8_ad69_0bd0_c1d6_6ea2));
    /// `event:appoint`.
    pub const EVENT_APPOINT: TagId = TagId(Uuid::from_u128(0x9a77_b12b_3735_5ad5_9ce8_ebbe_3884_34eb));
}

/// 内置命名空间定义 (编译期常量).
#[derive(Debug, Clone, Copy)]
pub struct NamespaceDef {
    /// 命名空间 Id.
    pub id: NamespaceId,
    /// 命名空间名称 (稳定技术键, 如 `game`).
    pub name: &'static str,
    /// 简体中文显示名.
    pub zh_cn: &'static str,
    /// 英文显示名.
    pub en: &'static str,
    /// 日文显示名.
    pub ja: &'static str,
}

/// 内置标签定义 (编译期常量).
#[derive(Debug, Clone, Copy)]
pub struct TagDef {
    /// 标签 Id.
    pub id: TagId,
    /// 所属命名空间 Id.
    pub namespace: NamespaceId,
    /// 标签值 (稳定技术键, 如 `pyro`).
    pub value: &'static str,
    /// 简体中文显示名.
    pub zh_cn: &'static str,
    /// 英文显示名.
    pub en: &'static str,
    /// 日文显示名.
    pub ja: &'static str,
}

/// 官方内置命名空间 (7 个).
pub const BUILTIN_NAMESPACES: &[NamespaceDef] = &[
    NamespaceDef { id: namespace_ids::GAME, name: "game", zh_cn: "游戏", en: "Game", ja: "ゲーム" },
    NamespaceDef { id: namespace_ids::TYPE, name: "type", zh_cn: "类型", en: "Type", ja: "種類" },
    NamespaceDef { id: namespace_ids::RARITY, name: "rarity", zh_cn: "稀有度", en: "Rarity", ja: "レアリティ" },
    NamespaceDef { id: namespace_ids::FATE, name: "fate", zh_cn: "命途", en: "Path", ja: "運命" },
    NamespaceDef { id: namespace_ids::ATTRIBUTE, name: "attribute", zh_cn: "属性", en: "Attribute", ja: "属性" },
    NamespaceDef { id: namespace_ids::PROFESSION, name: "profession", zh_cn: "武器类型", en: "Weapon Type", ja: "武器種" },
    NamespaceDef { id: namespace_ids::EVENT, name: "event", zh_cn: "活动", en: "Event", ja: "イベント" },
];

/// 官方内置标签 (36 个).
/// 
/// 其中 33 个当前被 `data/official` 使用; `event:standard` / `event:fes` /
/// `event:appoint` 为预留项: `event:standard` 已被卡组活动组作为键使用,
/// 后两者供活动组编辑器与未来的自定义逻辑使用.
pub const BUILTIN_TAGS: &[TagDef] = &[
    TagDef { id: tag_ids::GAME_GENSHIN, namespace: namespace_ids::GAME, value: "genshin", zh_cn: "原神", en: "Genshin Impact", ja: "原神" },
    TagDef { id: tag_ids::GAME_STARRAIL, namespace: namespace_ids::GAME, value: "starrail", zh_cn: "崩坏：星穹铁道", en: "Honkai: Star Rail", ja: "崩壊：スターレイル" },
    TagDef { id: tag_ids::TYPE_CHARACTER, namespace: namespace_ids::TYPE, value: "character", zh_cn: "角色", en: "Character", ja: "キャラクター" },
    TagDef { id: tag_ids::TYPE_WEAPON, namespace: namespace_ids::TYPE, value: "weapon", zh_cn: "武器", en: "Weapon", ja: "武器" },
    TagDef { id: tag_ids::TYPE_LIGHT_CONE, namespace: namespace_ids::TYPE, value: "light_cone", zh_cn: "光锥", en: "Light Cone", ja: "光円錐" },
    TagDef { id: tag_ids::RARITY_3, namespace: namespace_ids::RARITY, value: "3", zh_cn: "3", en: "3", ja: "3" },
    TagDef { id: tag_ids::RARITY_4, namespace: namespace_ids::RARITY, value: "4", zh_cn: "4", en: "4", ja: "4" },
    TagDef { id: tag_ids::RARITY_5, namespace: namespace_ids::RARITY, value: "5", zh_cn: "5", en: "5", ja: "5" },
    TagDef { id: tag_ids::ATTRIBUTE_ANEMO, namespace: namespace_ids::ATTRIBUTE, value: "anemo", zh_cn: "风", en: "Anemo", ja: "風" },
    TagDef { id: tag_ids::ATTRIBUTE_CRYO, namespace: namespace_ids::ATTRIBUTE, value: "cryo", zh_cn: "冰", en: "Cryo", ja: "氷" },
    TagDef { id: tag_ids::ATTRIBUTE_DENDRO, namespace: namespace_ids::ATTRIBUTE, value: "dendro", zh_cn: "草", en: "Dendro", ja: "草" },
    TagDef { id: tag_ids::ATTRIBUTE_ELECTRO, namespace: namespace_ids::ATTRIBUTE, value: "electro", zh_cn: "雷", en: "Electro", ja: "雷" },
    TagDef { id: tag_ids::ATTRIBUTE_GEO, namespace: namespace_ids::ATTRIBUTE, value: "geo", zh_cn: "岩", en: "Geo", ja: "岩" },
    TagDef { id: tag_ids::ATTRIBUTE_HYDRO, namespace: namespace_ids::ATTRIBUTE, value: "hydro", zh_cn: "水", en: "Hydro", ja: "水" },
    TagDef { id: tag_ids::ATTRIBUTE_IMAGINARY, namespace: namespace_ids::ATTRIBUTE, value: "imaginary", zh_cn: "虚数", en: "Imaginary", ja: "虚数" },
    TagDef { id: tag_ids::ATTRIBUTE_PHYSICAL, namespace: namespace_ids::ATTRIBUTE, value: "physical", zh_cn: "物理", en: "Physical", ja: "物理" },
    TagDef { id: tag_ids::ATTRIBUTE_PYRO, namespace: namespace_ids::ATTRIBUTE, value: "pyro", zh_cn: "火", en: "Pyro", ja: "炎" },
    TagDef { id: tag_ids::ATTRIBUTE_QUANTUM, namespace: namespace_ids::ATTRIBUTE, value: "quantum", zh_cn: "量子", en: "Quantum", ja: "量子" },
    TagDef { id: tag_ids::FATE_ABUNDANCE, namespace: namespace_ids::FATE, value: "abundance", zh_cn: "丰饶", en: "Abundance", ja: "豊穣" },
    TagDef { id: tag_ids::FATE_DESTRUCTION, namespace: namespace_ids::FATE, value: "destruction", zh_cn: "毁灭", en: "Destruction", ja: "壊滅" },
    TagDef { id: tag_ids::FATE_ELATION, namespace: namespace_ids::FATE, value: "elation", zh_cn: "欢愉", en: "Elation", ja: "愉悦" },
    TagDef { id: tag_ids::FATE_ERUDITION, namespace: namespace_ids::FATE, value: "erudition", zh_cn: "智识", en: "Erudition", ja: "知恵" },
    TagDef { id: tag_ids::FATE_HARMONY, namespace: namespace_ids::FATE, value: "harmony", zh_cn: "同谐", en: "Harmony", ja: "調和" },
    TagDef { id: tag_ids::FATE_NIHILITY, namespace: namespace_ids::FATE, value: "nihility", zh_cn: "虚无", en: "Nihility", ja: "虚無" },
    TagDef { id: tag_ids::FATE_PRESERVATION, namespace: namespace_ids::FATE, value: "preservation", zh_cn: "存护", en: "Preservation", ja: "存護" },
    TagDef { id: tag_ids::FATE_REMEMBRANCE, namespace: namespace_ids::FATE, value: "remembrance", zh_cn: "记忆", en: "Remembrance", ja: "記憶" },
    TagDef { id: tag_ids::FATE_THE_HUNT, namespace: namespace_ids::FATE, value: "the_hunt", zh_cn: "巡猎", en: "The Hunt", ja: "巡狩" },
    TagDef { id: tag_ids::PROFESSION_BOW, namespace: namespace_ids::PROFESSION, value: "bow", zh_cn: "弓", en: "Bow", ja: "弓" },
    TagDef { id: tag_ids::PROFESSION_CATALYST, namespace: namespace_ids::PROFESSION, value: "catalyst", zh_cn: "法器", en: "Catalyst", ja: "法器" },
    TagDef { id: tag_ids::PROFESSION_CLAYMORE, namespace: namespace_ids::PROFESSION, value: "claymore", zh_cn: "双手剑", en: "Claymore", ja: "両手剣" },
    TagDef { id: tag_ids::PROFESSION_POLEARM, namespace: namespace_ids::PROFESSION, value: "polearm", zh_cn: "长柄武器", en: "Polearm", ja: "長柄武器" },
    TagDef { id: tag_ids::PROFESSION_SWORD, namespace: namespace_ids::PROFESSION, value: "sword", zh_cn: "单手剑", en: "Sword", ja: "片手剣" },
    TagDef { id: tag_ids::EVENT_UP, namespace: namespace_ids::EVENT, value: "up", zh_cn: "概率提升", en: "Increased Rate", ja: "確率アップ" },
    TagDef { id: tag_ids::EVENT_STANDARD, namespace: namespace_ids::EVENT, value: "standard", zh_cn: "常驻", en: "Standard", ja: "常設" },
    TagDef { id: tag_ids::EVENT_FES, namespace: namespace_ids::EVENT, value: "fes", zh_cn: "节日限定", en: "Festival Limited", ja: "フェス限定" },
    TagDef { id: tag_ids::EVENT_APPOINT, namespace: namespace_ids::EVENT, value: "appoint", zh_cn: "定轨", en: "Designated", ja: "指定" },
];

/// 由命名空间名称派生官方的 `NamespaceId` (Uuid v5).
pub fn namespace_id(name: &str) -> NamespaceId {
    NamespaceId(Uuid::new_v5(&ROOT_NAMESPACE, format!("namespace:{name}").as_bytes()))
}

/// 由 `命名空间 + 值` 派生官方的 `TagId` (Uuid v5).
pub fn tag_id(namespace: &str, value: &str) -> TagId {
    TagId(Uuid::new_v5(&ROOT_NAMESPACE, format!("tag:{namespace}:{value}").as_bytes()))
}

/// 构造一个内置标签显示名的 `LocalizedString`.
fn localized(zh_cn: &str, en: &str, ja: &str) -> LocalizedString {
    LocalizedString::from_pairs([
        (DEFAULT_LOCALE, zh_cn),
        (LOCALE_EN, en),
        (LOCALE_JA, ja),
    ])
}

/// 规范化用户输入的命名空间名或标签值.
fn normalize_name(kind: &str, raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() {
        bail!("{}不能为空", kind);
    }
    if name.len() > MAX_NAME_LEN {
        bail!("{}过长 (最多 {} 字节): {}", kind, MAX_NAME_LEN, name);
    }
    if name.contains(':') {
        bail!("{}不能包含 ':' : {}", kind, name);
    }
    if name.chars().any(char::is_control) {
        bail!("{}不能包含控制字符: {}", kind, name);
    }
    Ok(name.to_string())
}

/// 规范化并校验用户填写的多语言显示名.
///
/// 至少一种语言非空; 每个显示名去除首尾空白, 非空, 不超过 `MAX_NAME_LEN` 字节,
/// 且不含控制字符. 空白的语言条目会被丢弃.
fn normalize_display(display: LocalizedString) -> Result<LocalizedString> {
    let mut normalized = LocalizedString::new();
    for (locale, text) in display.0 {
        let locale = locale.trim();
        if locale.is_empty() {
            bail!("显示名的语言标签不能为空");
        }
        if locale.chars().any(char::is_control) {
            bail!("显示名的语言标签不能包含控制字符: {}", locale);
        }

        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if text.len() > MAX_NAME_LEN {
            bail!("显示名过长 (最多 {} 字节): {}", MAX_NAME_LEN, text);
        }
        if text.chars().any(char::is_control) {
            bail!("显示名不能包含控制字符: {}", text);
        }
        normalized.insert(locale, text);
    }

    if normalized.is_empty() {
        bail!("显示名不能为空");
    }
    Ok(normalized)
}

/// 把显示名转换为 ASCII 技术键 (`[a-z0-9]`, 其余字符折叠为 `_`).
///
/// 纯非 ASCII 显示名 (如中文或日文) 会得到空字符串, 由调用方回退到短 Id.
fn slugify(text: &str) -> String {
    let mut slug = String::new();
    let mut pending_sep = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_sep && !slug.is_empty() {
                slug.push('_');
            }
            pending_sep = false;
            slug.push(ch.to_ascii_lowercase());
        } else {
            pending_sep = true;
        }
    }
    slug
}

/// 标签实体的完整定义.
/// 
/// 这是标签在内存中的唯一表示: 数据文件里只有 `TagId`, 显示名与技术键都来自这里.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagEntity {
    /// 标签 Id.
    pub id: TagId,

    /// 所属命名空间 Id.
    pub namespace: NamespaceId,

    /// 标签值 (稳定技术键, 如 `pyro`).
    pub value: String,

    /// 多语言显示名; 用户标签未填写时为空, 由前端回退到 `value`.
    pub display: LocalizedString,

    /// 来源标记.
    pub origin: Origin,
}

/// 命名空间的完整定义.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagNamespace {
    /// 命名空间 Id.
    pub id: NamespaceId,

    /// 命名空间名称 (稳定技术键, 如 `game`).
    pub name: String,

    /// 多语言显示名; 用户命名空间为空.
    pub display: LocalizedString,

    /// 来源标记.
    pub origin: Origin,
}

/// 标签注册表: 内置标签 + 用户标签.
/// 
/// 使用 `DashMap` 以支持运行时的标签注册 (用户自由输入标签时按需创建),
/// 同时保持读取路径无锁竞争. 方法均返回克隆的实体, 不暴露内部引用.
pub struct TagRegistry {
    namespaces: DashMap<NamespaceId, TagNamespace>,
    namespace_ids_by_name: DashMap<String, NamespaceId>,
    tags: DashMap<TagId, TagEntity>,
    tag_ids_by_key: DashMap<(NamespaceId, String), TagId>,
    /// 每次插入命名空间或标签时递增, 用于判断是否需要写回用户注册表.
    revision: AtomicU64,
}


impl Default for TagRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl TagRegistry {
    /// 创建一个只含内置标签的注册表.
    pub fn with_builtins() -> Self {
        let registry = Self {
            namespaces: DashMap::new(),
            namespace_ids_by_name: DashMap::new(),
            tags: DashMap::new(),
            tag_ids_by_key: DashMap::new(),
            revision: AtomicU64::new(0),
        };

        for def in BUILTIN_NAMESPACES {
            registry.insert_namespace(TagNamespace {
                id: def.id,
                name: def.name.to_string(),
                display: localized(def.zh_cn, def.en, def.ja),
                origin: Origin::Official,
            });
        }

        for def in BUILTIN_TAGS {
            registry.insert_tag(TagEntity {
                id: def.id,
                namespace: def.namespace,
                value: def.value.to_string(),
                display: localized(def.zh_cn, def.en, def.ja),
                origin: Origin::Official,
            });
        }

        registry
    }

    /// 从数据目录的 `local/` 读取用户标签, 与内置标签合并.
    /// 
    /// 注册表文件不存在时只返回内置标签.
    pub fn load(local_dir: &Path) -> Result<Self> {
        let registry = Self::with_builtins();
        let path = local_dir.join(TAG_REGISTRY_FILE_NAME);
        if !path.is_file() {
            return Ok(registry);
        }

        let raw = fs::read_to_string(&path)
            .with_context(|| format!("无法读取标签注册表文件 - file: {}", path.display()))?;
        let file: RegistryFile = serde_json::from_str(&raw)
            .with_context(|| format!("解析标签注册表文件失败 - file: {}", path.display()))?;

        if file.format_version != TAG_REGISTRY_FORMAT_VERSION {
            bail!(
                "标签注册表格式版本不兼容: 文件为 v{}, 当前程序需要 v{} - file: {}",
                file.format_version, TAG_REGISTRY_FORMAT_VERSION, path.display()
            );
        }

        for entry in file.namespaces {
            registry.import_namespace(entry)
                .with_context(|| format!("导入用户命名空间失败 - file: {}", path.display()))?;
        }
        for entry in file.tags {
            registry.import_tag(entry)
                .with_context(|| format!("导入用户标签失败 - file: {}", path.display()))?;
        }

        Ok(registry)
    }

    /// 把用户标签写入数据目录的 `local/tag_registry.json`.
    /// 
    /// 内置标签不写入该文件: 它们由代码中的常量定义.
    pub fn save(&self, local_dir: &Path) -> Result<()> {
        let path = local_dir.join(TAG_REGISTRY_FILE_NAME);

        let mut namespaces: Vec<UserNamespaceEntry> = self
            .namespaces
            .iter()
            .filter(|entry| !is_builtin_namespace(entry.value().id))
            .map(|entry| UserNamespaceEntry {
                id: entry.value().id,
                name: entry.value().name.clone(),
                display: entry.value().display.clone(),
            })
            .collect();
        namespaces.sort_by(|a, b| a.name.cmp(&b.name));

        let mut tags: Vec<UserTagEntry> = self
            .tags
            .iter()
            .filter(|entry| !is_builtin_tag(entry.value().id))
            .map(|entry| UserTagEntry {
                id: entry.value().id,
                namespace_id: entry.value().namespace,
                value: entry.value().value.clone(),
                display: entry.value().display.clone(),
            })
            .collect();
        tags.sort_by(|a, b| {
            self.namespace_name(a.namespace_id)
                .cmp(&self.namespace_name(b.namespace_id))
                .then_with(|| a.value.cmp(&b.value))
        });

        let file = RegistryFile {
            format_version: TAG_REGISTRY_FORMAT_VERSION,
            namespaces,
            tags,
        };

        atomic_write_json(&path, &file, "TagRegistry")
    }

    /// 获取标签实体.
    pub fn get_tag(&self, id: TagId) -> Option<TagEntity> {
        self.tags.get(&id).map(|entry| entry.value().clone())
    }

    /// 获取命名空间实体.
    pub fn get_namespace(&self, id: NamespaceId) -> Option<TagNamespace> {
        self.namespaces.get(&id).map(|entry| entry.value().clone())
    }

    /// 按名称获取命名空间.
    pub fn namespace_by_name(&self, name: &str) -> Option<TagNamespace> {
        let id = self.namespace_ids_by_name.get(name).map(|entry| *entry)?;
        self.get_namespace(id)
    }

    /// 命名空间的名称; 未注册时返回 `None`.
    pub fn namespace_name(&self, id: NamespaceId) -> Option<String> {
        self.get_namespace(id).map(|namespace| namespace.name)
    }

    /// 按 `命名空间 + 值` 查找标签.
    pub fn lookup(&self, namespace: &str, value: &str) -> Option<TagEntity> {
        let namespace_id = self.namespace_ids_by_name.get(namespace).map(|entry| *entry)?;
        let tag_id = self
            .tag_ids_by_key
            .get(&(namespace_id, value.to_string()))
            .map(|entry| *entry)?;
        self.get_tag(tag_id)
    }

    /// 按 `命名空间 + 值` 解析 `TagId`.
    pub fn resolve_id(&self, namespace: &str, value: &str) -> Option<TagId> {
        self.lookup(namespace, value).map(|tag| tag.id)
    }

    /// 标签是否存在.
    pub fn contains_tag(&self, id: TagId) -> bool {
        self.tags.contains_key(&id)
    }

    /// 标签是否属于 `event` 命名空间 (即是否可作为活动标签使用).
    pub fn is_event_tag(&self, id: TagId) -> bool {
        self.get_tag(id)
            .is_some_and(|tag| tag.namespace == namespace_ids::EVENT)
    }

    /// 某个命名空间下的全部标签, 按 `value` 排序.
    pub fn tags_in_namespace(&self, name: &str) -> Vec<TagEntity> {
        let Some(namespace) = self.namespace_by_name(name) else {
            return Vec::new();
        };

        let mut tags: Vec<TagEntity> = self
            .tags
            .iter()
            .filter(|entry| entry.value().namespace == namespace.id)
            .map(|entry| entry.value().clone())
            .collect();
        tags.sort_by(|a, b| a.value.cmp(&b.value));
        tags
    }

    /// 全部命名空间, 按名称排序 (用于接口响应与测试).
    pub fn all_namespaces_sorted(&self) -> Vec<TagNamespace> {
        let mut namespaces: Vec<TagNamespace> =
            self.namespaces.iter().map(|entry| entry.value().clone()).collect();
        namespaces.sort_by(|a, b| a.name.cmp(&b.name));
        namespaces
    }

    /// 全部标签, 按 `命名空间名称 -> value` 排序 (用于接口响应与测试).
    pub fn all_tags_sorted(&self) -> Vec<TagEntity> {
        let mut tags: Vec<TagEntity> =
            self.tags.iter().map(|entry| entry.value().clone()).collect();
        tags.sort_by(|a, b| {
            self.namespace_name(a.namespace)
                .cmp(&self.namespace_name(b.namespace))
                .then_with(|| a.value.cmp(&b.value))
        });
        tags
    }

    /// 就地按 `命名空间名称 -> value` 排序一组标签 Id.
    /// 
    /// 未注册的 Id 排在最前, 保证输出顺序稳定且可预测.
    pub fn sort_ids(&self, ids: &mut [TagId]) {
        ids.sort_by_key(|id| self.sort_key(*id));
    }

    /// 排序键: (是否未注册, 命名空间名称, value).
    fn sort_key(&self, id: TagId) -> (u8, String, String) {
        match self.get_tag(id) {
            Some(tag) => (0, self.namespace_name(tag.namespace).unwrap_or_default(), tag.value),
            None => (1, String::new(), id.to_hyphenated()),
        }
    }

    /// 注册一个命名空间; 已存在时直接返回已有的.
    ///
    /// 用户新建的命名空间使用 Uuid v7, 且没有翻译.
    pub fn register_namespace(&self, name: &str) -> Result<TagNamespace> {
        let name = normalize_name("命名空间", name)?;
        if let Some(namespace) = self.namespace_by_name(&name) {
            return Ok(namespace);
        }

        let namespace = TagNamespace {
            id: NamespaceId::new_v7(),
            name,
            display: LocalizedString::new(),
            origin: Origin::Local,
        };
        self.insert_namespace(namespace.clone());
        Ok(namespace)
    }

    /// 按显示名注册一个用户命名空间 (Id 与技术键由系统生成).
    ///
    /// 技术键优先取显示名的 ASCII slug, 纯非 ASCII 显示名回退到 `ns_<短Id>`;
    /// 与已有命名空间冲突时追加 `_2` 等后缀.
    pub fn register_namespace_with_display(&self, display: LocalizedString) -> Result<TagNamespace> {
        let display = normalize_display(display)?;

        let id = NamespaceId::new_v7();
        let slug = display
            .sorted_entries()
            .into_iter()
            .map(|(_, text)| slugify(text))
            .find(|slug| !slug.is_empty())
            .unwrap_or_default();
        let fallback = format!("ns_{}", id.short());
        let name = self.unique_namespace_name(&slug, &fallback);

        let namespace = TagNamespace {
            id,
            name,
            display,
            origin: Origin::Local,
        };
        self.insert_namespace(namespace.clone());
        Ok(namespace)
    }

    /// 为新的用户命名空间生成在注册表内唯一的技术键.
    fn unique_namespace_name(&self, base: &str, fallback: &str) -> String {
        let base: String = base.chars().take(MAX_NAME_LEN - 8).collect();
        let base = if base.is_empty() { fallback.to_string() } else { base };
        if !self.namespace_ids_by_name.contains_key(base.as_str()) {
            return base;
        }

        let mut suffix = 2u64;
        loop {
            let candidate = format!("{}_{}", base, suffix);
            if !self.namespace_ids_by_name.contains_key(candidate.as_str()) {
                return candidate;
            }
            suffix += 1;
        }
    }

    /// 注册一个标签; 已存在时直接返回已有的.
    /// 
    /// 命名空间不存在时会一并创建, 便于用户直接输入新的 `命名空间 + 值`.
    pub fn register_tag(&self, namespace: &str, value: &str) -> Result<TagEntity> {
        let value = normalize_name("标签值", value)?;
        let namespace = self.register_namespace(namespace)?;

        if let Some(tag) = self.lookup(&namespace.name, &value) {
            return Ok(tag);
        }

        let tag = TagEntity {
            id: TagId::new_v7(),
            namespace: namespace.id,
            value,
            display: LocalizedString::new(),
            origin: Origin::Local,
        };
        self.insert_tag(tag.clone());
        Ok(tag)
    }

    /// 按显示名注册一个用户标签 (Id 与技术键由系统生成).
    ///
    /// 命名空间必须已存在, 不会自动创建新的命名空间.
    /// 同显示名不会自动合并, 每次调用都会创建一个新的用户标签.
    pub fn register_tag_with_display(
        &self,
        namespace_name: &str,
        display: LocalizedString,
    ) -> Result<TagEntity> {
        let Some(namespace) = self.namespace_by_name(namespace_name) else {
            bail!("命名空间不存在: {}", namespace_name);
        };
        let display = normalize_display(display)?;

        let id = TagId::new_v7();
        let slug = display
            .sorted_entries()
            .into_iter()
            .map(|(_, text)| slugify(text))
            .find(|slug| !slug.is_empty())
            .unwrap_or_default();
        let fallback = format!("tag_{}", id.short());
        let value = self.unique_value(namespace.id, &slug, &fallback);

        let tag = TagEntity {
            id,
            namespace: namespace.id,
            value,
            display,
            origin: Origin::Local,
        };
        self.insert_tag(tag.clone());
        Ok(tag)
    }

    /// 为新的用户标签生成在命名空间内唯一的技术键.
    fn unique_value(&self, namespace: NamespaceId, base: &str, fallback: &str) -> String {
        let base: String = base.chars().take(MAX_NAME_LEN - 8).collect();
        let base = if base.is_empty() { fallback.to_string() } else { base };
        if !self.tag_ids_by_key.contains_key(&(namespace, base.clone())) {
            return base;
        }

        let mut suffix = 2u64;
        loop {
            let candidate = format!("{}_{}", base, suffix);
            if !self.tag_ids_by_key.contains_key(&(namespace, candidate.clone())) {
                return candidate;
            }
            suffix += 1;
        }
    }

    /// 注册表修订号, 每次插入命名空间或标签后递增.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    /// 标签总数.
    pub fn tag_count(&self) -> usize {
        self.tags.len()
    }

    /// 命名空间总数.
    pub fn namespace_count(&self) -> usize {
        self.namespaces.len()
    }

    /// 插入命名空间 (内部使用, 调用方保证不与已有内容冲突).
    fn insert_namespace(&self, namespace: TagNamespace) {
        self.namespace_ids_by_name
            .insert(namespace.name.clone(), namespace.id);
        self.namespaces.insert(namespace.id, namespace);
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    /// 插入标签 (内部使用).
    fn insert_tag(&self, tag: TagEntity) {
        self.tag_ids_by_key
            .insert((tag.namespace, tag.value.clone()), tag.id);
        self.tags.insert(tag.id, tag);
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    /// 导入用户命名空间条目, 冲突时返回错误.
    fn import_namespace(&self, entry: UserNamespaceEntry) -> Result<()> {
        if let Some(existing) = self.get_namespace(entry.id) {
            if existing.name == entry.name {
                return Ok(());
            }
            bail!(
                "命名空间 Id 冲突: {} 已注册为 `{}`, 文件中却是 `{}`",
                entry.id, existing.name, entry.name
            );
        }

        if let Some(id) = self.namespace_ids_by_name.get(&entry.name).map(|entry| *entry) {
            bail!("命名空间名称冲突: `{}` 已被 {} 占用", entry.name, id);
        }

        self.insert_namespace(TagNamespace {
            id: entry.id,
            name: entry.name,
            display: entry.display,
            origin: Origin::Local,
        });
        Ok(())
    }

    /// 导入用户标签条目, 冲突时返回错误.
    fn import_tag(&self, entry: UserTagEntry) -> Result<()> {
        if let Some(existing) = self.get_tag(entry.id) {
            if existing.namespace == entry.namespace_id && existing.value == entry.value {
                return Ok(());
            }
            bail!(
                "标签 Id 冲突: {} 已注册为 `{}.{}`",
                entry.id,
                self.namespace_name(existing.namespace).unwrap_or_default(),
                existing.value
            );
        }

        let Some(namespace) = self.get_namespace(entry.namespace_id) else {
            bail!("标签 {} 引用了不存在的命名空间 {}", entry.id, entry.namespace_id);
        };

        if let Some(existing) = self.lookup(&namespace.name, &entry.value) {
            bail!(
                "标签冲突: `{}:{}` 已注册为 {}",
                namespace.name, entry.value, existing.id
            );
        }

        self.insert_tag(TagEntity {
            id: entry.id,
            namespace: entry.namespace_id,
            value: entry.value,
            display: entry.display,
            origin: Origin::Local,
        });
        Ok(())
    }
}


/// `TagRegistry` 的持久化文件结构.
#[derive(Debug, Serialize, Deserialize)]
struct RegistryFile {
    #[serde(default = "default_registry_format_version")]
    format_version: u32,
    #[serde(default)]
    namespaces: Vec<UserNamespaceEntry>,
    #[serde(default)]
    tags: Vec<UserTagEntry>,
}

/// 持久化的用户命名空间条目.
#[derive(Debug, Serialize, Deserialize)]
struct UserNamespaceEntry {
    id: NamespaceId,
    name: String,
    #[serde(default, skip_serializing_if = "LocalizedString::is_empty")]
    display: LocalizedString,
}

/// 持久化的用户标签条目.
#[derive(Debug, Serialize, Deserialize)]
struct UserTagEntry {
    id: TagId,
    namespace_id: NamespaceId,
    value: String,
    #[serde(default, skip_serializing_if = "LocalizedString::is_empty")]
    display: LocalizedString,
}


/// `format_version` 的默认值: 允许不带版本字段的历史文件.
const fn default_registry_format_version() -> u32 {
    TAG_REGISTRY_FORMAT_VERSION
}

/// 该命名空间 Id 是否属于内置命名空间.
fn is_builtin_namespace(id: NamespaceId) -> bool {
    BUILTIN_NAMESPACES.iter().any(|def| def.id == id)
}

/// 该标签 Id 是否属于内置标签.
fn is_builtin_tag(id: TagId) -> bool {
    BUILTIN_TAGS.iter().any(|def| def.id == id)
}

/// 用户标签注册表的默认路径 (`<local_dir>/tag_registry.json`).
pub fn registry_file_path(local_dir: &Path) -> PathBuf {
    local_dir.join(TAG_REGISTRY_FILE_NAME)
}

pub fn sorted_tag_ids<T>(obj: &Tagged<T>, registry: &TagRegistry) -> Vec<TagId> {
    let mut tags: Vec<_> = obj.tags.iter().copied().collect();
    registry.sort_ids(&mut tags);
    tags
}
