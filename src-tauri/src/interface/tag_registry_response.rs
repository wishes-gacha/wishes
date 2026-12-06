//! # 标签注册表响应
//! 
//! 前端启动时拉取一次, 用于把 `TagId` 解析为命名空间、技术键与多语言显示名.

use serde::Serialize;

use crate::domain::tag_registry::{TagEntity, TagNamespace, TagRegistry};

/// 标签注册表的完整快照.
#[derive(Debug, Clone, Serialize)]
pub struct TagRegistryResponse {
    /// 全部命名空间 (按名称排序).
    pub namespaces: Vec<TagNamespace>,

    /// 全部标签 (按命名空间名称与值排序).
    pub tags: Vec<TagEntity>,
}

impl TagRegistryResponse {
    /// 由注册表构造响应.
    pub fn from_registry(registry: &TagRegistry) -> Self {
        Self {
            namespaces: registry.all_namespaces_sorted(),
            tags: registry.all_tags_sorted(),
        }
    }
}
