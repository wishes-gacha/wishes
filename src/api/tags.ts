/**
 * 标签注册表相关的 Tauri 命令.
 */

import { invoke } from "@tauri-apps/api/core";
import type { LocalizedString, TagEntity, TagNamespace, TagRegistry } from "../types";

/** 获取标签注册表的完整快照. */
export async function getTagRegistry(): Promise<TagRegistry> {
  return await invoke<TagRegistry>("get_tag_registry");
}

/**
 * 注册一个用户标签; 已存在时后端直接返回已有的标签.
 *
 * 命名空间不存在时会一并创建.
 */
export async function registerTag(namespace: string, value: string): Promise<TagEntity> {
  return await invoke<TagEntity>("register_tag", { namespace, value });
}

/**
 * 按显示名注册一个用户标签.
 *
 * Id 与技术键由系统生成; 命名空间必须已存在.
 */
export async function registerTagWithDisplay(
  namespace: string,
  display: LocalizedString
): Promise<TagEntity> {
  return await invoke<TagEntity>("register_tag_with_display", { namespace, display });
}

/**
 * 按显示名注册一个用户命名空间.
 *
 * Id 与技术键由系统生成.
 */
export async function registerNamespaceWithDisplay(
  display: LocalizedString
): Promise<TagNamespace> {
  return await invoke<TagNamespace>("register_namespace_with_display", { display });
}
