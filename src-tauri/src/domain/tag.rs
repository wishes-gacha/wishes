//! # 标签 Tag 模块
//! 
//! 数据格式 v3 起, 标签在内存与数据文件中都以 `TagId` (`Uuid`) 表示;
//! 命名空间归属、技术键 (`value`) 与多语言显示名统一由
//! [`crate::domain::tag_registry::TagRegistry`] 提供.
//! 
//! 主要功能:
//! - 通过 `EventTag` 表示仅含标签实体的活动标签 (主要用于抽卡流程).
//! - 通过 `Tagged<T>` 为任意数据结构附加 `HashSet<TagId>`, 并提供常用的标签增删查操作.


use std::collections::HashSet;
use std::ops::{Deref, DerefMut};

use serde::{Serialize, Deserialize};
use crate::domain::tag_registry::{tag_ids, TagId};


/// 活动标签, 用于在抽卡流程中动态标记卡片归属的活动分组.
/// 
/// 卡片的活动分组是临时的. 例如, 同一张卡片, 在卡池 A 中可能只是一张
/// 普通卡片 (`standard`), 但在卡池 B 中可能成为概率提升卡片 (`up`).
/// 活动标签本质上就是 `event` 命名空间下的普通标签实体, 因此复用同一套
/// 注册、翻译与加载机制; `EventTag` 只是为了让"活动语义"在类型上更清晰.
/// 卡组内部也基于 `EventTag` 对卡片进行临时的分组.
/// 
/// 构造函数返回内置常量, 硬编码执行器因此不需要在运行时查表.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventTag(pub TagId);

impl EventTag {
    /// 由标签 Id 构造.
    /// 
    /// 调用方需自行保证该标签属于 `event` 命名空间 (加载器会校验).
    pub const fn from_tag_id(id: TagId) -> Self {
        Self(id)
    }

    /// 内部的 `TagId`.
    pub const fn tag_id(&self) -> TagId {
        self.0
    }

    /// 快速创建代表 "up(概率提升)" 活动标签.
    pub const fn up() -> Self {
        Self(tag_ids::EVENT_UP)
    }

    /// 快速创建代表 "fes(节日限定)" 活动标签.
    pub const fn fes() -> Self {
        Self(tag_ids::EVENT_FES)
    }

    /// 快速创建代表 "appoint(指定)" 活动标签.
    pub const fn appoint() -> Self {
        Self(tag_ids::EVENT_APPOINT)
    }

    /// 快速创建代表 "standard(常规)" 活动标签.
    pub const fn standard() -> Self {
        Self(tag_ids::EVENT_STANDARD)
    }
}

impl From<TagId> for EventTag {
    fn from(value: TagId) -> Self {
        Self(value)
    }
}

impl std::fmt::Display for EventTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}


/// 标签化包装器, 为任意类型 `T` 附加 `HashSet<TagId>`.
/// 
/// # 序列化行为
/// `inner` 通过 `#[serde(flatten)]` 展平, `tags` 作为额外的独立字段.
/// 若标签集合为空, JSON 中不会出现 `tags` 字段.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tagged<T> {
    #[serde(flatten)]
    pub inner: T,
    #[serde(default, skip_serializing_if = "HashSet::is_empty")]
    pub tags: HashSet<TagId>
}

impl<T> Tagged<T> {
    /// 创建一个不带初始标签的包装器.
    pub fn new(inner: T) -> Self {
        Self {inner, tags: HashSet::new()}
    }

    /// 创建一个带初始标签的包装器.
    pub fn with_tags(inner: T, tags: HashSet<TagId>) -> Self {
        Self {inner, tags}
    }

    /// 添加标签.
    pub fn add_tag(&mut self, tag: TagId) {
        self.tags.insert(tag);
    }

    /// 移除指定标签.
    pub fn remove_tag(&mut self, tag: TagId) {
        self.tags.remove(&tag);
    }

    /// 检查是否包含指定标签.
    pub fn has_tag(&self, tag: TagId) -> bool {
        self.tags.contains(&tag)
    }

    /// 检查是否包含所有给定的标签.
    pub fn contains_all(&self, tags: &[TagId]) -> bool {
        tags.iter().all(|tag| self.tags.contains(tag))
    }

    /// 获取标签迭代器.
    pub fn iter_tags(&self) -> impl Iterator<Item = &TagId> {
        self.tags.iter()
    }

    /// 传入迭代器替换整个标签集合
    pub fn set_tags(&mut self, tags: impl Iterator<Item = TagId>) {
        self.tags = tags.collect()
    }
}

impl<T> Deref for Tagged<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for Tagged<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
