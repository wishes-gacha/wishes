use std::collections::HashSet;

use wishes_lib::{domain::tag_registry::tag_id, infrastructure::tag_index::TagIndex};

/// 测试用标签: 按官方 v5 种子由 `命名空间 + 值` 派生 Id.
fn tag(namespace: &str, value: &str) -> wishes_lib::domain::tag_registry::TagId {
    tag_id(namespace, value)
}


// TagIndex::query 包含所有标签查询测试
#[test]
fn test_tag_index_query() {
    let index = TagIndex::<u64>::new();

    // 1: character + 5
    let tags_card1 = vec![
        tag("type", "character"),
        tag("rarity", "5"),
    ];
    index.insert(1, &tags_card1);

    // 2: weapon + 4
    let tags_card2 = vec![
        tag("type", "weapon"),
        tag("rarity", "4"),
    ];
    index.insert(2, &tags_card2);

    // 3: character + 4
    let tags_card3 = vec![
        tag("type", "character"),
        tag("rarity", "4"),
    ];
    index.insert(3, &tags_card3);

    // 查询: character + 4
    let query_card = vec![
        tag("type", "character"),
        tag("rarity", "4"),
    ];

    // 应该只有 3 号卡片
    let result = index.query_all(&query_card);
    assert_eq!(HashSet::from([3]), result);
}


// TagIndex::query_any 包含任意标签查询测试
#[test]
fn test_tag_index_query_any() {
    let index = TagIndex::<i64>::new();

    // 1: character + 5
    let tags_card1 = vec![
        tag("type", "character"),
        tag("rarity", "5"),
    ];
    index.insert(1, &tags_card1);

    // 2: weapon + 4
    let tags_card2 = vec![
        tag("type", "weapon"),
        tag("rarity", "4"),
    ];
    index.insert(2, &tags_card2);

    // 3: character + 4
    let tags_card3 = vec![
        tag("type", "character"),
        tag("rarity", "4"),
    ];
    index.insert(3, &tags_card3);

    let query_tags = vec![
        tag("type", "character"),
        tag("rarity", "4")
    ];
    let result = index.query_any(&query_tags);
    assert_eq!(HashSet::from([1, 2, 3]), result);
}

// 测试在空查询时返回空集
#[test]
fn test_tag_index_empty_query_returns_empty() {
    let index = TagIndex::<u64>::new();

    let tags_card1 = vec![
        tag("type", "character"),
        tag("rarity", "5"),
    ];
    index.insert(1, &tags_card1);

    let query_card = Vec::new();
    let result = index.query_all(&query_card);
    assert!(result.is_empty());
}

// 测试全量查询
#[test]
fn test_tag_index_query_all_ids() {
    let index = TagIndex::<i64>::new();

    // 1: character + 5
    let tags_card1 = vec![
        tag("type", "character"),
        tag("rarity", "5"),
    ];
    index.insert(1, &tags_card1);

    // 2: weapon + 4
    let tags_card2 = vec![
        tag("type", "weapon"),
        tag("rarity", "4"),
    ];
    index.insert(2, &tags_card2);

    // 3: character + 4
    let tags_card3 = vec![
        tag("type", "character"),
        tag("rarity", "4"),
    ];
    index.insert(3, &tags_card3);

    let result = index.all_ids();
    assert_eq!(HashSet::from([1, 2, 3]), result);
}