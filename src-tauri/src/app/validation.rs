//! # 数据校验
//! 
//! 供加载器与管理器在修改数据前进行的一致性检查.

use std::collections::HashMap;

use anyhow::{bail, Result};

use crate::{
    domain::{
        banner::TaggedBanner,
        deck::{
            Deck, EventGroup, EventGroupCondition, Membership, MembershipCondition, TaggedDeck,
        },
        logic::definition::LogicVariant,
        tag::EventTag,
        tag_registry::{TagId, TagRegistry},
    },
    infrastructure::registry::{CardRegistry, LogicRegistry},
};

/// 校验一组标签 Id 均已注册.
/// 
/// # 参数
/// - `registry`: 标签注册表.
/// - `ids`: 待校验的标签 Id.
/// - `context`: 出错时的上下文描述 (对象类型 + Id + 文件路径).
pub fn check_tag_ids<'a, I>(registry: &TagRegistry, ids: I, context: &str) -> Result<()>
where
    I: IntoIterator<Item = &'a TagId>,
{
    for id in ids {
        if !registry.contains_tag(*id) {
            bail!("{} 引用了未注册的标签 Id `{}`", context, id);
        }
    }
    Ok(())
}

/// 校验卡组成员规则中的标签 Id.
pub fn check_membership(registry: &TagRegistry, membership: &Membership, context: &str) -> Result<()> {
    for condition in &membership.conditions {
        let tags = match condition {
            MembershipCondition::TagAll { tags }
            | MembershipCondition::TagAny { tags }
            | MembershipCondition::FilterTagAll { tags }
            | MembershipCondition::FilterTagAny { tags } => tags,
            MembershipCondition::IncludeIds { .. } | MembershipCondition::ExcludeIds { .. } => continue,
        };
        check_tag_ids(registry, tags.iter(), context)?;
    }

    Ok(())
}

/// 校验活动组: 键必须属于 `event` 命名空间, 条件中的标签 Id 必须已注册.
pub fn check_event_groups(
    registry: &TagRegistry,
    groups: &HashMap<EventTag, EventGroup>,
    context: &str,
) -> Result<()> {
    for (event_tag, group) in groups {
        if !registry.is_event_tag(event_tag.0) {
            bail!(
                "{} 的活动组键 `{}` 不属于 `event` 命名空间",
                context,
                event_tag.0
            );
        }

        for condition in &group.conditions {
            match condition {
                EventGroupCondition::TagAll { tags }
                | EventGroupCondition::TagAny { tags }
                | EventGroupCondition::FilterTagAll { tags }
                | EventGroupCondition::FilterTagAny { tags } => {
                    check_tag_ids(registry, tags.iter(), context)?;
                }
                EventGroupCondition::IncludeGroups { groups }
                | EventGroupCondition::ExcludeGroups { groups } => {
                    for group_tag in groups {
                        if !registry.is_event_tag(group_tag.0) {
                            bail!(
                                "{} 的活动组条件引用了非活动标签 `{}`",
                                context,
                                group_tag.0
                            );
                        }
                    }
                }
                EventGroupCondition::All
                | EventGroupCondition::IncludeIds { .. }
                | EventGroupCondition::ExcludeIds { .. } => {}
            }
        }
    }

    Ok(())
}

/// 校验整个卡组: 顶层标签、成员规则与活动组.
pub fn check_deck(registry: &TagRegistry, deck: &Deck, context: &str) -> Result<()> {
    check_membership(registry, &deck.members, context)?;
    check_event_groups(registry, &deck.event_groups, context)
}

/// 校验卡组是否覆盖了卡池逻辑可能输出的全部标签组合.
/// 
/// 硬编码逻辑会输出若干 (普通标签, 活动标签) 组合, 卡组必须能为每个组合
/// 至少提供一张卡片, 否则抽卡时会出现"候选卡片为空"的失败.
pub fn check_banner_coverage(
    banner: &TaggedBanner,
    deck: &TaggedDeck,
    card_registry: &CardRegistry,
    logic_registry: &LogicRegistry,
) -> Result<()> {
    let logic_def = logic_registry
        .get_definition_including_shadowed(banner.logic_id)
        .ok_or_else(|| anyhow::anyhow!("Logic 定义 {} 不存在", banner.logic_id.0))?;

    if let LogicVariant::Hardcoded { executor_name } = &logic_def.variant {
        let combos = logic_registry
            .hardcoded_possible_output_combinations(executor_name)
            .unwrap_or_default();

        let mut missing = Vec::new();
        for (tags, event_tags) in combos {
            let candidates = deck.query_cards(card_registry, &tags, &event_tags);
            if candidates.is_empty() {
                missing.push((tags, event_tags));
            }
        }

        if !missing.is_empty() {
            anyhow::bail!(
                "Deck {} 未能覆盖 Logic {} 的所有输出组合, 缺失组合: {:?}",
                deck.global_id,
                logic_def.global_id,
                missing
            )
        }
    }

    Ok(())
}
