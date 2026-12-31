//! 用户标签创建与持久化测试.

use std::fs;
use std::path::PathBuf;

use serde_json::json;
use uuid::Uuid;
use wishes_lib::domain::{
    localized_string::LocalizedString,
    origin::Origin,
    tag_registry::{
        namespace_id, namespace_ids, TagId, TagRegistry, TAG_REGISTRY_FILE_NAME,
    },
};

fn temp_local_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "wishes-tag-registry-{}-{}",
        tag,
        Uuid::now_v7()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn creates_user_tag_with_display_and_persists_it() {
    let dir = temp_local_dir("display");
    let registry = TagRegistry::with_builtins();

    let display = LocalizedString::from_pairs([("zh-CN", "  火元素  ")]);
    let tag = registry
        .register_tag_with_display("attribute", display)
        .unwrap();

    assert_eq!(tag.origin, Origin::Local);
    assert_eq!(tag.namespace, namespace_ids::ATTRIBUTE);
    assert_eq!(tag.display.get("zh-CN"), Some("火元素"));
    assert!(
        tag.value.starts_with("tag_"),
        "纯中文显示名应回退到短 Id, 实际为 {}",
        tag.value
    );
    assert!(
        tag.value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "技术键应为 ASCII 安全字符, 实际为 {}",
        tag.value
    );
    assert_eq!(registry.lookup("attribute", &tag.value).unwrap().id, tag.id);

    registry.save(&dir).unwrap();
    let raw = fs::read_to_string(dir.join(TAG_REGISTRY_FILE_NAME)).unwrap();
    assert!(raw.contains("火元素"), "用户注册表文件应保存 display: {}", raw);

    let reloaded = TagRegistry::load(&dir).unwrap();
    let restored = reloaded.get_tag(tag.id).expect("重新加载后应存在该标签");
    assert_eq!(restored.display, tag.display);
    assert_eq!(restored.value, tag.value);
    assert_eq!(restored.origin, Origin::Local);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn rejects_unknown_namespace_and_invalid_display() {
    let registry = TagRegistry::with_builtins();

    let err = registry
        .register_tag_with_display("not_exists", LocalizedString::single("en", "X"))
        .unwrap_err();
    assert!(err.to_string().contains("命名空间不存在"));
    assert!(registry.namespace_by_name("not_exists").is_none());

    let err = registry
        .register_tag_with_display("attribute", LocalizedString::new())
        .unwrap_err();
    assert!(err.to_string().contains("显示名不能为空"));

    let too_long = "a".repeat(65);
    let err = registry
        .register_tag_with_display("attribute", LocalizedString::single("en", too_long))
        .unwrap_err();
    assert!(err.to_string().contains("过长"));
}

#[test]
fn generates_ascii_slug_and_unique_values() {
    let registry = TagRegistry::with_builtins();

    let first = registry
        .register_tag_with_display("type", LocalizedString::single("en", "Boss Enemy"))
        .unwrap();
    let second = registry
        .register_tag_with_display("type", LocalizedString::single("en", "Boss Enemy"))
        .unwrap();

    assert_eq!(first.value, "boss_enemy");
    assert_eq!(second.value, "boss_enemy_2");
    assert_ne!(first.id, second.id);
    assert_eq!(first.id.as_uuid().get_version_num(), 7);
}

#[test]
fn loads_legacy_registry_file_without_display() {
    let dir = temp_local_dir("legacy");
    let tag_id = TagId::new_v7();
    let file = json!({
        "format_version": 1,
        "namespaces": [],
        "tags": [{
            "id": tag_id,
            "namespace_id": namespace_id("attribute"),
            "value": "legacy",
        }]
    });
    fs::write(
        dir.join(TAG_REGISTRY_FILE_NAME),
        serde_json::to_string_pretty(&file).unwrap(),
    )
    .unwrap();

    let registry = TagRegistry::load(&dir).unwrap();
    let tag = registry
        .lookup("attribute", "legacy")
        .expect("旧版用户标签应能加载");
    assert_eq!(tag.id, tag_id);
    assert!(tag.display.is_empty());
    assert_eq!(tag.origin, Origin::Local);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn legacy_register_tag_behavior_is_unchanged() {
    let registry = TagRegistry::with_builtins();

    let first = registry.register_tag("custom_ns", "custom_val").unwrap();
    let second = registry.register_tag("custom_ns", "custom_val").unwrap();

    assert_eq!(first.id, second.id);
    assert!(first.display.is_empty());
    assert_eq!(
        registry.namespace_by_name("custom_ns").unwrap().origin,
        Origin::Local
    );
}

#[test]
fn creates_user_namespace_with_display_and_persists_it() {
    let dir = temp_local_dir("namespace");
    let registry = TagRegistry::with_builtins();

    let display = LocalizedString::from_pairs([("zh-CN", "元素"), ("en", "Element")]);
    let namespace = registry
        .register_namespace_with_display(display.clone())
        .unwrap();

    assert_eq!(namespace.origin, Origin::Local);
    assert_eq!(namespace.display, display);
    assert_eq!(namespace.id.as_uuid().get_version_num(), 7);
    assert_eq!(namespace.name, "element");
    assert_eq!(
        registry.namespace_by_name("element").unwrap().id,
        namespace.id
    );

    let second = registry
        .register_namespace_with_display(LocalizedString::single("en", "Element"))
        .unwrap();
    assert_eq!(second.name, "element_2");
    assert_ne!(second.id, namespace.id);

    let chinese = registry
        .register_namespace_with_display(LocalizedString::single("zh-CN", "属性"))
        .unwrap();
    assert!(chinese.name.starts_with("ns_"), "实际为 {}", chinese.name);

    registry.save(&dir).unwrap();
    let reloaded = TagRegistry::load(&dir).unwrap();
    let restored = reloaded
        .get_namespace(namespace.id)
        .expect("重新加载后应存在该命名空间");
    assert_eq!(restored.display, display);
    assert_eq!(restored.name, "element");
    assert_eq!(restored.origin, Origin::Local);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn rejects_empty_namespace_display() {
    let registry = TagRegistry::with_builtins();
    let err = registry
        .register_namespace_with_display(LocalizedString::new())
        .unwrap_err();
    assert!(err.to_string().contains("显示名不能为空"));
}
