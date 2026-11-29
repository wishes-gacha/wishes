//! # v2 wire 兼容层 (临时)
//! 
//! 数据格式 v3 起后端以 `TagId` 表示标签, 但前端在 v0.2.1 的这一步仍按 v2 的
//! `{ namespace, value }` 结构收发标签. 本模块在接口边界上做一次性转换,
//! 使后端切换数据格式时前端无需改动.
//! 
//! **这层兼容代码计划在 PR4 (前端接入 `useTagRegistry`) 后删除**.

use std::collections::{HashMap, HashSet};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

use crate::domain::{
    deck::{EventGroup, EventGroupCondition, Membership, MembershipCondition},
    ids::GlobalId,
    tag::EventTag,
    tag_registry::{TagId, TagRegistry},
};


/// 标签的 v2 表示: `{ namespace, value }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagView {
    /// 命名空间名称 (如 `attribute`).
    pub namespace: String,

    /// 标签值 (如 `pyro`).
    pub value: String,
}

impl TagView {
    /// 由 `TagId` 构造; 未注册的 Id 返回 `None`.
    pub fn from_id(registry: &TagRegistry, id: TagId) -> Option<Self> {
        let tag = registry.get_tag(id)?;
        let namespace = registry.namespace_name(tag.namespace)?;
        Some(Self {
            namespace,
            value: tag.value,
        })
    }

    /// 解析为 `TagId`; 未注册时返回错误.
    pub fn to_id(&self, registry: &TagRegistry) -> Result<TagId> {
        registry
            .resolve_id(&self.namespace, &self.value)
            .ok_or_else(|| anyhow!("未注册的标签 `{}:{}`", self.namespace, self.value))
    }

    /// 把一组 `TagId` 按注册表顺序转换为视图.
    pub fn list(registry: &TagRegistry, ids: impl IntoIterator<Item = TagId>) -> Vec<Self> {
        let mut ids: Vec<TagId> = ids.into_iter().collect();
        registry.sort_ids(&mut ids);
        ids.into_iter()
            .filter_map(|id| Self::from_id(registry, id))
            .collect()
    }

    /// 把一组视图解析为 `TagId`.
    pub fn to_ids(registry: &TagRegistry, views: &[Self]) -> Result<Vec<TagId>> {
        views.iter().map(|view| view.to_id(registry)).collect()
    }

    /// 把一组视图解析为 `TagId`, 未注册的标签会按用户标签 (Uuid v7) 注册.
    /// 
    /// 用于"自由输入标签"的写入路径: 前端在 v0.2.1 仍允许直接输入
    /// `命名空间 + 值`, 此时标签需要先进入注册表才能被数据引用.
    pub fn to_ids_or_register(registry: &TagRegistry, views: &[Self]) -> Result<Vec<TagId>> {
        views
            .iter()
            .map(|view| match registry.resolve_id(&view.namespace, &view.value) {
                Some(id) => Ok(id),
                None => registry
                    .register_tag(&view.namespace, &view.value)
                    .map(|tag| tag.id),
            })
            .collect()
    }

    /// 把一组视图解析为 `TagId`, 未注册的标签被跳过 (用于查询条件).
    pub fn to_known_ids(registry: &TagRegistry, views: &[Self]) -> Vec<TagId> {
        views
            .iter()
            .filter_map(|view| registry.resolve_id(&view.namespace, &view.value))
            .collect()
    }
}


/// 卡组成员条件 (v2 表示).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MembershipConditionView {
    /// 拥有所有指定标签.
    #[serde(rename = "tag_all")]
    TagAll { tags: Vec<TagView> },

    /// 拥有任意指定标签.
    #[serde(rename = "tag_any")]
    TagAny { tags: Vec<TagView> },

    /// 本地过滤: 保留拥有所有指定标签的卡片.
    #[serde(rename = "filter_tag_all")]
    FilterTagAll { tags: Vec<TagView> },

    /// 本地过滤: 保留拥有任意指定标签的卡片.
    #[serde(rename = "filter_tag_any")]
    FilterTagAny { tags: Vec<TagView> },

    /// 直接包含这些卡片.
    #[serde(rename = "include_ids")]
    IncludeIds { ids: HashSet<GlobalId> },

    /// 直接排除这些卡片.
    #[serde(rename = "exclude_ids")]
    ExcludeIds { ids: HashSet<GlobalId> },
}

/// 卡组成员规则 (v2 表示).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MembershipView {
    /// 按顺序应用的条件列表.
    #[serde(default)]
    pub conditions: Vec<MembershipConditionView>,
}

impl MembershipView {
    /// 由领域模型转换为 v2 表示.
    pub fn from_domain(membership: &Membership, registry: &TagRegistry) -> Self {
        let conditions = membership
            .conditions
            .iter()
            .map(|condition| match condition {
                MembershipCondition::TagAll { tags } => MembershipConditionView::TagAll {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                MembershipCondition::TagAny { tags } => MembershipConditionView::TagAny {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                MembershipCondition::FilterTagAll { tags } => MembershipConditionView::FilterTagAll {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                MembershipCondition::FilterTagAny { tags } => MembershipConditionView::FilterTagAny {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                MembershipCondition::IncludeIds { ids } => MembershipConditionView::IncludeIds {
                    ids: ids.clone(),
                },
                MembershipCondition::ExcludeIds { ids } => MembershipConditionView::ExcludeIds {
                    ids: ids.clone(),
                },
            })
            .collect();

        Self { conditions }
    }

    /// 由 v2 表示转换为领域模型.
    pub fn into_domain(self, registry: &TagRegistry) -> Result<Membership> {
        let conditions = self
            .conditions
            .into_iter()
            .map(|condition| match condition {
                MembershipConditionView::TagAll { tags } => Ok(MembershipCondition::TagAll {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                MembershipConditionView::TagAny { tags } => Ok(MembershipCondition::TagAny {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                MembershipConditionView::FilterTagAll { tags } => Ok(MembershipCondition::FilterTagAll {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                MembershipConditionView::FilterTagAny { tags } => Ok(MembershipCondition::FilterTagAny {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                MembershipConditionView::IncludeIds { ids } => {
                    Ok(MembershipCondition::IncludeIds { ids })
                }
                MembershipConditionView::ExcludeIds { ids } => {
                    Ok(MembershipCondition::ExcludeIds { ids })
                }
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Membership { conditions })
    }
}


/// 活动组条件 (v2 表示).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EventGroupConditionView {
    /// 全选.
    #[serde(rename = "all")]
    All,

    /// 拥有所有指定标签.
    #[serde(rename = "tag_all")]
    TagAll { tags: Vec<TagView> },

    /// 拥有任意指定标签.
    #[serde(rename = "tag_any")]
    TagAny { tags: Vec<TagView> },

    /// 本地过滤: 保留拥有所有指定标签的卡片.
    #[serde(rename = "filter_tag_all")]
    FilterTagAll { tags: Vec<TagView> },

    /// 本地过滤: 保留拥有任意指定标签的卡片.
    #[serde(rename = "filter_tag_any")]
    FilterTagAny { tags: Vec<TagView> },

    /// 直接包含这些卡片.
    #[serde(rename = "include_ids")]
    IncludeIds { ids: HashSet<GlobalId> },

    /// 直接排除这些卡片.
    #[serde(rename = "exclude_ids")]
    ExcludeIds { ids: HashSet<GlobalId> },

    /// 引用其他活动组 (暂未实现).
    #[serde(rename = "include_groups")]
    IncludeGroups { groups: Vec<TagView> },

    /// 排除其他活动组 (暂未实现).
    #[serde(rename = "exclude_groups")]
    ExcludeGroups { groups: Vec<TagView> },
}

/// 活动组 (v2 表示).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventGroupView {
    /// 按顺序应用的条件列表.
    #[serde(default)]
    pub conditions: Vec<EventGroupConditionView>,
}

impl EventGroupView {
    /// 由领域模型转换为 v2 表示.
    pub fn from_domain(group: &EventGroup, registry: &TagRegistry) -> Self {
        let conditions = group
            .conditions
            .iter()
            .map(|condition| match condition {
                EventGroupCondition::All => EventGroupConditionView::All,
                EventGroupCondition::TagAll { tags } => EventGroupConditionView::TagAll {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                EventGroupCondition::TagAny { tags } => EventGroupConditionView::TagAny {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                EventGroupCondition::FilterTagAll { tags } => EventGroupConditionView::FilterTagAll {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                EventGroupCondition::FilterTagAny { tags } => EventGroupConditionView::FilterTagAny {
                    tags: TagView::list(registry, tags.iter().copied()),
                },
                EventGroupCondition::IncludeIds { ids } => EventGroupConditionView::IncludeIds {
                    ids: ids.clone(),
                },
                EventGroupCondition::ExcludeIds { ids } => EventGroupConditionView::ExcludeIds {
                    ids: ids.clone(),
                },
                EventGroupCondition::IncludeGroups { groups } => EventGroupConditionView::IncludeGroups {
                    groups: TagView::list(registry, groups.iter().map(|tag| tag.0)),
                },
                EventGroupCondition::ExcludeGroups { groups } => EventGroupConditionView::ExcludeGroups {
                    groups: TagView::list(registry, groups.iter().map(|tag| tag.0)),
                },
            })
            .collect();

        Self { conditions }
    }

    /// 由 v2 表示转换为领域模型.
    pub fn into_domain(self, registry: &TagRegistry) -> Result<EventGroup> {
        let conditions = self
            .conditions
            .into_iter()
            .map(|condition| match condition {
                EventGroupConditionView::All => Ok(EventGroupCondition::All),
                EventGroupConditionView::TagAll { tags } => Ok(EventGroupCondition::TagAll {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                EventGroupConditionView::TagAny { tags } => Ok(EventGroupCondition::TagAny {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                EventGroupConditionView::FilterTagAll { tags } => Ok(EventGroupCondition::FilterTagAll {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                EventGroupConditionView::FilterTagAny { tags } => Ok(EventGroupCondition::FilterTagAny {
                    tags: TagView::to_ids_or_register(registry, &tags)?,
                }),
                EventGroupConditionView::IncludeIds { ids } => Ok(EventGroupCondition::IncludeIds { ids }),
                EventGroupConditionView::ExcludeIds { ids } => Ok(EventGroupCondition::ExcludeIds { ids }),
                EventGroupConditionView::IncludeGroups { groups } => {
                    Ok(EventGroupCondition::IncludeGroups {
                        groups: to_event_tags(registry, &groups)?,
                    })
                }
                EventGroupConditionView::ExcludeGroups { groups } => {
                    Ok(EventGroupCondition::ExcludeGroups {
                        groups: to_event_tags(registry, &groups)?,
                    })
                }
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(EventGroup { conditions })
    }
}

/// 把活动组视图解析为领域模型.
fn to_event_tags(registry: &TagRegistry, groups: &[TagView]) -> Result<Vec<EventTag>> {
    TagView::to_ids(registry, groups)
        .map(|ids| ids.into_iter().map(EventTag::from_tag_id).collect())
}


/// 把领域模型中的活动组转换为 v2 表示.
/// 
/// 键使用活动标签的 `value` (如 `up`), 与 v2 前端约定一致.
pub fn event_groups_from_domain(
    groups: &HashMap<EventTag, EventGroup>,
    registry: &TagRegistry,
) -> HashMap<String, EventGroupView> {
    groups
        .iter()
        .map(|(event_tag, group)| {
            let key = registry
                .get_tag(event_tag.0)
                .map(|tag| tag.value)
                .unwrap_or_else(|| event_tag.0.to_hyphenated());
            (key, EventGroupView::from_domain(group, registry))
        })
        .collect()
}

/// 把 v2 表示的活动组解析为领域模型.
pub fn event_groups_into_domain(
    groups: HashMap<String, EventGroupView>,
    registry: &TagRegistry,
) -> Result<HashMap<EventTag, EventGroup>> {
    let mut converted = HashMap::new();

    for (key, group) in groups {
        let tag = registry
            .lookup("event", &key)
            .ok_or_else(|| anyhow!("未注册的活动组键 `{}`", key))?;
        converted.insert(EventTag::from_tag_id(tag.id), group.into_domain(registry)?);
    }

    Ok(converted)
}
