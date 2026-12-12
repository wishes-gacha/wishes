/**
 * 全局共享的接口类型, 与后端 `domain` / `interface` 层对应.
 *
 * 数据格式 v3 起:
 * - 对象的标识字段为 `global_id` (Uuid 字符串);
 * - 面向用户的文本为 `LocalizedString` (语言标签 -> 文本), 由前端按当前语言回退解析;
 * - 标签以 `TagId` (Uuid 字符串) 表示, 命名空间/技术键/显示名由标签注册表提供.
 */


/**
 * 标签 Id (Uuid 字符串).
 */
export type TagId = string;


/**
 * 活动标签 Id; 与 `TagId` 同构, 仅用于表达"该标签属于 event 命名空间"的语义.
 */
export type EventTag = TagId;


/**
 * 命名空间 Id (Uuid 字符串).
 */
export type NamespaceId = string;


/**
 * 多语言字符串: BCP 47 语言标签 -> 文本.
 * 
 * 后端保证不存储空字符串; 用户自建标签的显示名映射可能为空.
 */
export type LocalizedString = Record<string, string>;


/**
 * 标签实体: Id + 所属命名空间 + 技术键 + 多语言显示名.
 *
 * `value` 是与语言无关的稳定键 (如 `pyro`), 用于 CSS 类名与搜索;
 * `display` 为空时前端回退到 `value`.
 */
export interface TagEntity {
  id: TagId,
  namespace: NamespaceId,
  value: string,
  display: LocalizedString,
  origin: Origin,
}

/**
 * 命名空间实体.
 */
export interface TagNamespace {
  id: NamespaceId,
  name: string,
  display: LocalizedString,
  origin: Origin,
}

/**
 * 标签注册表快照 (`get_tag_registry` 的响应).
 */
export interface TagRegistry {
  namespaces: TagNamespace[],
  tags: TagEntity[],
}


/**
 * 对象来源
 * 
 * - `official`: 官方数据 (只读)
 * - `local`: 用户本地数据
 * - `pack:<name>`: 拓展包数据 (只读)
 */
export type Origin = string;


/**
 * 卡片资产引用 (相对于所属来源的 `assets/` 目录)
 */
export interface CardAssets {
  portrait?: string,
  thumbnail?: string,
  animation?: string,
}


/**
 * 卡组资产引用
 */
export interface DeckAssets {
  cover?: string,
}


/**
 * 卡池资产引用
 * 
 * `carousel_cards` 为卡片轮播列表, 存储卡片 `Uuid`
 */
export interface BannerAssets {
  background?: string,
  icon?: string,
  carousel_cards?: string[],
}

/**
 * 单次抽卡响应, 包含卡片内容和标签信息
 */
export interface WishResponse {
  global_id: string
  content: LocalizedString,
  title?: LocalizedString,
  tags: TagId[],
  event_tags: EventTag[],
}


// TODO[2026-10-05]: 此处的卡池接口类型在 Banner CRUD 实现时需要移动至 api/banners.ts

/**
 * 卡池摘要信息, 用于列表展示
 */
export interface BannerSummary {
  global_id: string,
  origin: Origin,
  forked_from?: string,
  name: LocalizedString,
  tags: TagId[],
}

/**
 * 卡池详细信息, 包含关联资源和抽卡统计
 */
export interface BannerInfo {
  global_id: string,
  name: LocalizedString,
  tags: TagId[],
  deck_id: string,
  logic_id: string,
  deck_name: LocalizedString,
  logic_name: LocalizedString,
  /** 运行时状态作用域: `"banner"` 或 `"group:<name>"` */
  state_scope: string,
  total_counter: number,
}
