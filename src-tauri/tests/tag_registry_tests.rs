//! 内置标签表的三方一致性校验.
//! 
//! 校验对象:
//! 
//! 1. 代码常量 `BUILTIN_NAMESPACES` / `BUILTIN_TAGS`;
//! 2. `docs/tag-ids.md` 中的对照表;
//! 3. `data/official` 实际使用的标签.
//! 
//! 任意一处新增、删除或改名标签, 另外两处都必须同步, 否则本测试失败.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use wishes_lib::domain::tag_registry::{
    namespace_id, tag_id, tag_ids, NamespaceId, TagId, TagRegistry, BUILTIN_NAMESPACES, BUILTIN_TAGS,
};

/// 仓库根目录 (`src-tauri` 的上一级).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("`src-tauri` 应当位于仓库根目录下")
        .to_path_buf()
}

/// 文档中的一个命名空间行.
#[derive(Debug, PartialEq, Eq)]
struct DocNamespace {
    id: String,
    name: String,
    zh: String,
    en: String,
    ja: String,
}

/// 文档中的一个标签行.
#[derive(Debug, PartialEq, Eq)]
struct DocTag {
    id: String,
    namespace: String,
    value: String,
    zh: String,
    en: String,
    ja: String,
}

/// 拆分 Markdown 表格行, 返回单元格内容.
fn table_cells(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    if !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return None;
    }

    let cells: Vec<String> = trimmed
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect();
    if cells.len() < 3 {
        return None;
    }

    Some(cells[1..cells.len() - 1].to_vec())
}

/// 去掉单元格的反引号包裹.
fn strip_code(cell: &str) -> &str {
    cell.trim().trim_matches('`').trim()
}

/// 解析 `docs/tag-ids.md` 中的两张对照表.
fn parse_doc(text: &str) -> (Vec<DocNamespace>, Vec<DocTag>) {
    let mut namespaces = Vec::new();
    let mut tags = Vec::new();

    for line in text.lines() {
        let Some(cells) = table_cells(line) else {
            continue;
        };

        let first = strip_code(&cells[0]);
        if TagId::parse(first).is_err() {
            continue;           // 表头或分隔行
        }

        match cells.len() {
            5 => namespaces.push(DocNamespace {
                id: first.to_string(),
                name: strip_code(&cells[1]).to_string(),
                zh: cells[2].clone(),
                en: cells[3].clone(),
                ja: cells[4].clone(),
            }),
            6 => tags.push(DocTag {
                id: first.to_string(),
                namespace: strip_code(&cells[1]).to_string(),
                value: strip_code(&cells[2]).to_string(),
                zh: cells[3].clone(),
                en: cells[4].clone(),
                ja: cells[5].clone(),
            }),
            _ => {}
        }
    }

    (namespaces, tags)
}

/// 命名空间 Id -> 名称.
fn namespace_names() -> HashMap<NamespaceId, &'static str> {
    BUILTIN_NAMESPACES
        .iter()
        .map(|def| (def.id, def.name))
        .collect()
}


#[test]
fn builtin_ids_match_v5_seeds() {
    for def in BUILTIN_NAMESPACES {
        assert_eq!(
            namespace_id(def.name),
            def.id,
            "命名空间 `{}` 的常量与 v5 种子不一致",
            def.name
        );
    }

    let names = namespace_names();
    for def in BUILTIN_TAGS {
        let namespace = names
            .get(&def.namespace)
            .unwrap_or_else(|| panic!("标签 `{}` 引用了未内置的命名空间", def.value));
        assert_eq!(
            tag_id(namespace, def.value),
            def.id,
            "标签 `{}:{}` 的常量与 v5 种子不一致",
            namespace, def.value
        );
    }
}


#[test]
fn docs_namespace_table_matches_code() {
    let path = repo_root().join("docs/tag-ids.md");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("无法读取 {}: {e}", path.display()));
    let (doc_namespaces, _) = parse_doc(&text);

    assert_eq!(
        doc_namespaces.len(),
        BUILTIN_NAMESPACES.len(),
        "docs/tag-ids.md 的命名空间数量与代码常量不一致"
    );

    let by_id: HashMap<&str, &DocNamespace> = doc_namespaces
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();

    for def in BUILTIN_NAMESPACES {
        let entry = by_id
            .get(def.id.to_hyphenated().as_str())
            .unwrap_or_else(|| panic!("docs/tag-ids.md 缺少命名空间 `{}`", def.name));
        assert_eq!(entry.name, def.name);
        assert_eq!(entry.zh, def.zh_cn);
        assert_eq!(entry.en, def.en);
        assert_eq!(entry.ja, def.ja);
    }
}

#[test]
fn docs_tag_table_matches_code() {
    let path = repo_root().join("docs/tag-ids.md");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("无法读取 {}: {e}", path.display()));
    let (_, doc_tags) = parse_doc(&text);

    assert_eq!(
        doc_tags.len(),
        BUILTIN_TAGS.len(),
        "docs/tag-ids.md 的标签数量与代码常量不一致"
    );

    let names = namespace_names();
    let by_id: HashMap<&str, &DocTag> = doc_tags
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();

    for def in BUILTIN_TAGS {
        let namespace = names[&def.namespace];
        let entry = by_id.get(def.id.to_hyphenated().as_str()).unwrap_or_else(|| {
            panic!("docs/tag-ids.md 缺少标签 `{}:{}`", namespace, def.value)
        });
        assert_eq!(entry.namespace, namespace);
        assert_eq!(entry.value, def.value);
        assert_eq!(entry.zh, def.zh_cn);
        assert_eq!(entry.en, def.en);
        assert_eq!(entry.ja, def.ja);
    }
}

/// 递归收集目录下的所有 JSON 文件.
fn collect_json_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.is_dir() {
            collect_json_files(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            files.push(path);
        }
    }
}


/// 递归解析一个 JSON 节点中的标签引用.
/// 
/// 同时兼容两种数据格式:
/// - v2: `tags` 中是 `{ "namespace": ..., "value": ... }`, `event_groups` 以裸值 (如 `up`) 为键;
/// - v3: `tags` 中是 `TagId` 字符串, `event_groups` 以 `TagId` 为键.
fn collect_tag_refs(
    node: &Value,
    registry: &TagRegistry,
    used: &mut HashSet<TagId>,
    missing: &mut Vec<String>,
    file: &Path,
) {
    match node {
        Value::Object(map) => {
            if let Some(Value::Array(tags)) = map.get("tags") {
                for tag in tags {
                    match tag {
                        Value::String(raw) => match TagId::parse(raw) {
                            Ok(id) if registry.contains_tag(id) => {
                                used.insert(id);
                            }
                            _ => missing.push(format!("{}: 未注册的 TagId `{}`", file.display(), raw)),
                        },
                        Value::Object(fields) => {
                            let namespace = fields.get("namespace").and_then(Value::as_str);
                            let value = fields.get("value").and_then(Value::as_str);
                            match (namespace, value) {
                                (Some(namespace), Some(value)) => {
                                    match registry.lookup(namespace, value) {
                                        Some(entity) => {
                                            used.insert(entity.id);
                                        }
                                        None => missing.push(format!(
                                            "{}: 未注册的标签 `{}:{}`",
                                            file.display(),
                                            namespace,
                                            value
                                        )),
                                    }
                                }
                                _ => missing.push(format!(
                                    "{}: 标签对象缺少 namespace / value: {}",
                                    file.display(),
                                    tag
                                )),
                            }
                        }
                        _ => missing.push(format!("{}: 无法解析的标签: {}", file.display(), tag)),
                    }
                }
            }

            if let Some(Value::Object(groups)) = map.get("event_groups") {
                for key in groups.keys() {
                    if let Ok(id) = TagId::parse(key) {
                        if registry.contains_tag(id) {
                            used.insert(id);
                        } else {
                            missing.push(format!("{}: 未注册的活动组键 `{}`", file.display(), key));
                        }
                    } else if let Some(entity) = registry.lookup("event", key) {
                        used.insert(entity.id);
                    } else {
                        missing.push(format!("{}: 未注册的活动组键 `{}`", file.display(), key));
                    }
                }
            }

            for value in map.values() {
                collect_tag_refs(value, registry, used, missing, file);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_tag_refs(item, registry, used, missing, file);
            }
        }
        _ => {}
    }
}

#[test]
fn official_data_uses_only_builtin_tags() {
    let registry = TagRegistry::with_builtins();
    let root = repo_root().join("data/official");

    let mut files = Vec::new();
    collect_json_files(&root, &mut files);
    files.sort();
    assert!(!files.is_empty(), "未在 {} 下找到数据文件", root.display());

    let mut used = HashSet::new();
    let mut missing = Vec::new();

    for file in &files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("无法读取 {}: {e}", file.display()));
        let value: Value = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("无法解析 {}: {e}", file.display()));
        collect_tag_refs(&value, &registry, &mut used, &mut missing, file);
    }

    assert!(
        missing.is_empty(),
        "data/official 中出现了未注册的标签, 请同步 BUILTIN_TAGS 与 docs/tag-ids.md:\n{}",
        missing.join("\n")
    );

    // 33 个标签被官方数据使用; event:standard / fes / appoint 是预留项.
    // event:standard 会在 v3 数据转换后作为活动组键进入使用集合, 因此这里只约束
    // "未被使用的内置标签" 必须是预留项.
    assert!(used.len() >= 33, "官方数据使用的标签数量异常: {}", used.len());

    let reserved = [tag_ids::EVENT_STANDARD, tag_ids::EVENT_FES, tag_ids::EVENT_APPOINT];
    let unused: Vec<TagId> = BUILTIN_TAGS
        .iter()
        .map(|def| def.id)
        .filter(|id| !used.contains(id))
        .collect();
    for id in &unused {
        assert!(
            reserved.contains(id),
            "内置标签 `{}` 既未被 data/official 使用, 也不在预留名单中, \
             请同步 data/official 或调整预留名单",
            id
        );
    }
    assert!(!used.contains(&tag_ids::EVENT_FES), "event:fes 目前不应出现在官方数据中");
    assert!(
        !used.contains(&tag_ids::EVENT_APPOINT),
        "event:appoint 目前不应出现在官方数据中"
    );
}

#[test]
fn tag_id_serializes_transparently_and_works_as_map_key() {
    let json = serde_json::to_string(&tag_ids::GAME_GENSHIN).unwrap();
    assert_eq!(json, r#""caf9eec5-35d2-5464-938c-ea4a15b10705""#);

    let parsed: TagId = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, tag_ids::GAME_GENSHIN);

    // 活动组以 TagId 为 JSON 对象键, 必须序列化为字符串键
    let mut map = HashMap::new();
    map.insert(tag_ids::EVENT_UP, 1);
    let value = serde_json::to_value(&map).unwrap();
    assert_eq!(
        value["2ea0c51d-d106-5a5b-b97f-6a08499ec315"],
        serde_json::json!(1)
    );
}