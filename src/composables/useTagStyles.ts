/**
 * 根据标签 Id 生成 CSS 类名.
 *
 * 类名规则为 `tag-{命名空间技术键}-{标签值}`, 例如 `tag-rarity-5`、
 * `tag-attribute-pyro`, 与 `src/styles/tag-style.css` 中的样式约定一致.
 */

import type { TagId } from "../types";
import { useTagRegistry } from "./useTagRegistry";


/**
 * 为多个标签生成类名数组.
 * @param tags 当前标签 Id 数组
 * @returns 与每个标签对应的类名
 */
export function useTagStyles(tags: TagId[]): string[] {
  const { tagClass } = useTagRegistry();
  return tags.map(tagClass);
}
