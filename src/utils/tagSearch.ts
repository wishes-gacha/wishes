/**
 * 标签搜索与相似标签匹配的纯函数.
 *
 * 搜索匹配标签在各语言的显示名、技术键 `value`, 以及调用方提供的额外文本
 * (如命名空间显示名). 相似度用于创建标签时的“是否复用”建议:
 * 完全匹配 -> 前缀 -> 子串 -> 编辑距离不超过 2.
 */

import type { TagEntity, TagId, TagNamespace } from "../types";

/** 搜索用的文本归一化 (去首尾空白并转小写). */
export function normalizeSearchText(text: string): string {
  return text.trim().toLocaleLowerCase();
}

/** 计算两个字符串之间的 Levenshtein 编辑距离 (按 Unicode 码点). */
export function editDistance(a: string, b: string): number {
  const left = Array.from(a);
  const right = Array.from(b);
  if (left.length === 0) return right.length;
  if (right.length === 0) return left.length;

  let previous = Array.from({ length: right.length + 1 }, (_, index) => index);
  for (let i = 1; i <= left.length; i++) {
    const current = [i];
    for (let j = 1; j <= right.length; j++) {
      const substitution = left[i - 1] === right[j - 1] ? 0 : 1;
      current[j] = Math.min(
        previous[j] + 1,
        current[j - 1] + 1,
        previous[j - 1] + substitution
      );
    }
    previous = current;
  }
  return previous[right.length];
}

/** 标签自身可被搜索的文本: 技术键与所有语言的显示名. */
export function searchableTagTexts(tag: TagEntity): string[] {
  return [tag.value, ...Object.values(tag.display)];
}

/** 判断标签是否匹配查询文本. */
export function tagMatchesQuery(
  tag: TagEntity,
  query: string,
  extraTexts: (tag: TagEntity) => string[] = () => []
): boolean {
  const normalized = normalizeSearchText(query);
  if (!normalized) return true;

  return [...searchableTagTexts(tag), ...extraTexts(tag)]
    .some(text => normalizeSearchText(text).includes(normalized));
}

/** 按查询文本过滤标签; 查询为空时返回原数组. */
export function filterTagsByQuery(
  tags: TagEntity[],
  query: string,
  extraTexts: (tag: TagEntity) => string[] = () => []
): TagEntity[] {
  if (!normalizeSearchText(query)) return tags;
  return tags.filter(tag => tagMatchesQuery(tag, query, extraTexts));
}

/** 相似标签候选与得分; 分值越小越相似. */
export interface SimilarTag {
  tag: TagEntity;
  score: number;
}

export interface FindSimilarOptions {
  /** 只在指定命名空间 Id 内查找. */
  namespaceId?: string;
  /** 最多返回的候选数, 默认 5. */
  limit?: number;
}

/** 对一组候选文本计算与查询的相似度得分; 不相似返回 null. */
function scoreCandidate(query: string, texts: string[]): number | null {
  // 短词 (尤其是单字中文) 不做模糊匹配, 避免把“火”和“水”判为相似.
  const maxDistance = Math.min(2, Math.floor(query.length / 2));
  let best: number | null = null;

  for (const text of texts) {
    const candidate = normalizeSearchText(text);
    if (!candidate) continue;

    let score: number | null = null;
    if (candidate === query) {
      score = 0;
    } else if (candidate.startsWith(query)) {
      score = 1;
    } else if (candidate.includes(query)) {
      score = 2;
    } else if (maxDistance > 0) {
      const distance = editDistance(query, candidate);
      if (distance <= maxDistance) score = 3 + distance;
    }

    if (score !== null && (best === null || score < best)) {
      best = score;
    }
  }

  return best;
}

/** 查找与查询文本相似的已有标签, 用于创建标签时的重复提醒与复用建议. */
export function findSimilarTags(
  tags: TagEntity[],
  query: string,
  options: FindSimilarOptions = {}
): SimilarTag[] {
  const normalized = normalizeSearchText(query);
  if (!normalized) return [];

  const limit = options.limit ?? 5;
  const results: SimilarTag[] = [];

  for (const tag of tags) {
    if (options.namespaceId && tag.namespace !== options.namespaceId) continue;

    const score = scoreCandidate(normalized, searchableTagTexts(tag));
    if (score !== null) results.push({ tag, score });
  }

  results.sort(
    (a, b) => a.score - b.score || a.tag.value.localeCompare(b.tag.value)
  );
  return results.slice(0, limit);
}

/** 相似命名空间候选与得分; 分值越小越相似. */
export interface SimilarNamespace {
  namespace: TagNamespace;
  score: number;
}

/** 查找与查询文本相似的已有命名空间, 用于创建命名空间时的复用建议. */
export function findSimilarNamespaces(
  namespaces: TagNamespace[],
  query: string,
  limit = 5
): SimilarNamespace[] {
  const normalized = normalizeSearchText(query);
  if (!normalized) return [];

  const results: SimilarNamespace[] = [];
  for (const namespace of namespaces) {
    const score = scoreCandidate(normalized, [
      namespace.name,
      ...Object.values(namespace.display),
    ]);
    if (score !== null) results.push({ namespace, score });
  }

  results.sort(
    (a, b) => a.score - b.score || a.namespace.name.localeCompare(b.namespace.name)
  );
  return results.slice(0, limit);
}

/** 从标签 Id 列表中移除指定 Id (返回新数组). */
export function removeTagId(ids: TagId[], id: TagId): TagId[] {
  return ids.filter(item => item !== id);
}
