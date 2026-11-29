//! # 卡组接口响应与请求
//! 
//! 数据格式 v3 起, 标签在领域层以 `TagId` 表示; 本层以 v2 的
//! `{ namespace, value }` 形式收发标签, 活动组键仍使用活动标签的 `value`
//! (如 `up`), 以保持前端无需改动 (见 `interface::wire_v2`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        deck::{DeckAssets, TaggedDeck},
        ids::GlobalId,
        localized_string::LocalizedString,
        origin::Origin,
        tag_registry::TagRegistry,
    },
    infrastructure::registry::DeckRegistry,
    interface::wire_v2::{
        event_groups_from_domain, EventGroupView, MembershipView, TagView,
    },
};


/// 卡组摘要, 用于列表和编辑.
#[derive(Debug, Serialize)]
pub struct DeckSummary {
    /// 卡组 `global_id`.
    pub global_id: GlobalId,

    /// 对象来源 (`official` / `local` / `pack:<name>`).
    pub origin: Origin,

    /// 派生自哪个对象的 `global_id`.
    pub forked_from: Option<GlobalId>,

    /// 所派生的原对象的名称, 用于显示 (多语言).
    pub forked_from_name: Option<LocalizedString>,

    /// 卡组名称 (多语言).
    pub name: LocalizedString,

    /// 资产引用.
    pub assets: Option<DeckAssets>,

    /// 成员规则.
    pub members: MembershipView,

    /// 活动标签分组.
    pub event_groups: HashMap<String, EventGroupView>,

    /// 标签 (按命名空间排序).
    pub tags: Vec<TagView>,
    
}


impl DeckSummary {
    /// 由带标签的卡组构造摘要.
    pub fn from_with_registry(
        deck: &TaggedDeck,
        deck_registry: &DeckRegistry,
        tag_registry: &TagRegistry,
    ) -> Self {
        let forked_from_name = deck.forked_from
            .and_then(|id| deck_registry.get_including_shadowed(id))
            .map(|d| d.name.clone());

        Self {
            global_id: deck.global_id,
            origin: deck.origin.clone(),
            forked_from: deck.forked_from,
            forked_from_name,
            name: deck.name.clone(),
            assets: deck.assets.clone(),
            members: MembershipView::from_domain(&deck.members, tag_registry),
            event_groups: event_groups_from_domain(&deck.event_groups, tag_registry),
            tags: TagView::list(tag_registry, deck.tags.iter().copied()),
        }
    }
}


/// 创建卡组的请求.
#[derive(Debug, Deserialize)]
pub struct CreateDeckRequest {
    /// 卡组名称 (多语言).
    pub name: LocalizedString,

    /// 成员规则.
    pub members: MembershipView,
    
    /// 活动标签分组.
    #[serde(default)]
    pub event_groups: HashMap<String, EventGroupView>,

    /// 标签.
    #[serde(default)]
    pub tags: Vec<TagView>,
}


/// 更新卡组的请求.
/// 
/// 若目标卡组来自只读来源 (官方 / 拓展包), 该操作会**分叉**出一个本地副本.
/// 注意: 引用该卡组的卡池**不会**被自动切换, 需要 UI 提示用户.
#[derive(Debug, Deserialize)]
pub struct UpdateDeckRequest {
    /// 目标卡组的 `global_id`.
    pub global_id: GlobalId,

    /// 新名称 (多语言).
    #[serde(default)]
    pub name: Option<LocalizedString>,

    /// 新成员规则.
    #[serde(default)]
    pub members: Option<MembershipView>,
    
    /// 新活动标签分组.
    #[serde(default)]
    pub event_groups: Option<HashMap<String, EventGroupView>>,
    
    /// 新标签.
    #[serde(default)]
    pub tags: Option<Vec<TagView>>,
}
