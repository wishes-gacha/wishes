/**
 * 标签注册表相关的 Tauri 命令.
 */

import { invoke } from "@tauri-apps/api/core";
import type { TagEntity, TagRegistry } from "../types";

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
