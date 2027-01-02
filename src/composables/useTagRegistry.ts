/**
 * 标签注册表 (前端单例).
 *
 * 标签在数据中只以 `TagId` 存在, 所有面向用户的显示名、命名空间分组与
 * CSS 类名都通过本模块解析:
 *
 * - 显示名回退顺序: 当前界面语言 -> `zh-CN` -> 任意可用语言 -> 技术键 `value`;
 * - 用户自建标签只记录创建时语言的显示名, 其他语言回退到默认语言或 `value`;
 * - `tagClass` 生成 `tag-{命名空间}-{value}`, 与既有 CSS 样式约定一致.
 */

import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getTagRegistry, registerNamespaceWithDisplay, registerTag, registerTagWithDisplay } from "../api/tags";
import type { LocalizedString, NamespaceId, TagEntity, TagId, TagNamespace, TagRegistry } from "../types";

/** 默认语言, 与后端 `LocalizedString` 的回退语言保持一致. */
const DEFAULT_LOCALE = "zh-CN";

const registry = ref<TagRegistry>({ namespaces: [], tags: [] });
const loaded = ref(false);
const loading = ref(false);
let loadPromise: Promise<void> | null = null;

/** TagId -> 标签实例的映射 */
const tagMap = computed<Map<TagId, TagEntity>>(
  () => new Map(registry.value.tags.map(tag => [tag.id, tag]))
);
/** TagNamespaceId -> 标签命名空间实例的映射 */
const namespaceMap = computed<Map<NamespaceId, TagNamespace>>(
  () => new Map(registry.value.namespaces.map(namespace => [namespace.id, namespace]))
);

/** 按 当前语言 -> 默认语言 -> 任意语言 的顺序取显示名. */
function pickLocalized(text: LocalizedString, locale: string): string | undefined {
  return text[locale] ?? text[DEFAULT_LOCALE] ?? Object.values(text)[0];
}

/** 标签注册表分组: 同一命名空间下的标签. */
export interface TagGroup {
  /** 命名空间 Id. */
  id: NamespaceId,
  /** 命名空间技术键 (如 `attribute`). */
  name: string,
  /** 命名空间显示名. */
  label: string,
  /** 组内标签 (按 `value` 排序). */
  tags: TagEntity[],
}

export function useTagRegistry() {
  const { locale } = useI18n();

  /** 确保注册表已加载 (并发安全, 重复调用不会重复请求). */
  async function ensureLoaded(force = false): Promise<void> {
    if (loaded.value && !force) return;
    if (loadPromise && !force) return loadPromise;

    loading.value = true;
    loadPromise = getTagRegistry()
      .then(result => {
        registry.value = result;
        loaded.value = true;
      })
      .finally(() => {
        loading.value = false;
        loadPromise = null;
      });

    return loadPromise;
  }

  /** 重新拉取注册表 (注册新标签后调用). */
  async function reload(): Promise<void> {
    loaded.value = false;
    await ensureLoaded(true);
  }

  function getTag(id: TagId): TagEntity | undefined {
    return tagMap.value.get(id);
  }

  function getNamespace(id: NamespaceId): TagNamespace | undefined {
    return namespaceMap.value.get(id);
  }

  /** 命名空间技术键; 未注册时回退到 Id. */
  function namespaceName(id: NamespaceId): string {
    return getNamespace(id)?.name ?? id;
  }

  /** 命名空间显示名. */
  function namespaceLabel(id: NamespaceId): string {
    const namespace = getNamespace(id);
    if (!namespace) return id;
    return pickLocalized(namespace.display, locale.value) ?? namespace.name;
  }

  /** 标签技术键; 未注册时回退到 Id. */
  function tagValue(id: TagId): string {
    return getTag(id)?.value ?? id;
  }

  /** 标签显示名 (用于标签胶囊、筛选与详情). */
  function tagLabel(id: TagId): string {
    const tag = getTag(id);
    if (!tag) return id;
    return pickLocalized(tag.display, locale.value) ?? tag.value;
  }

  /** `命名空间 · 标签` 形式, 用于需要区分命名空间的详情展示. */
  function tagLabelWithNamespace(id: TagId): string {
    const tag = getTag(id);
    if (!tag) return id;
    return `${namespaceLabel(tag.namespace)} · ${tagLabel(id)}`;
  }

  /** 生成 CSS 类名; 未注册的 Id 回退到 `tag-unknown`. */
  function tagClass(id: TagId): string {
    const tag = getTag(id);
    if (!tag) return "tag-unknown";
    return `tag-${namespaceName(tag.namespace)}-${tag.value}`;
  }

  /** 把一组 Id 解析为实体, 并按 命名空间名称 -> value 排序. */
  function sortedTags(ids: TagId[]): TagEntity[] {
    return ids
      .map(id => getTag(id))
      .filter((tag): tag is TagEntity => tag !== undefined)
      .sort((a, b) =>
        namespaceName(a.namespace).localeCompare(namespaceName(b.namespace))
        || a.value.localeCompare(b.value)
      );
  }

  /** 把一组 Id 按命名空间分组. */
  function groupedTags(ids: TagId[]): TagGroup[] {
    const groups = new Map<NamespaceId, TagEntity[]>();

    for (const tag of sortedTags(ids)) {
      const list = groups.get(tag.namespace) ?? [];
      list.push(tag);
      groups.set(tag.namespace, list);
    }

    return Array.from(groups.entries())
      .map(([namespaceId, tags]) => ({
        id: namespaceId,
        name: namespaceName(namespaceId),
        label: namespaceLabel(namespaceId),
        tags,
      }))
      .sort((a, b) => a.name.localeCompare(b.name));
  }

  /** 某个命名空间下的全部已注册标签 (按 `value` 排序). */
  function tagsInNamespace(name: string): TagEntity[] {
    return registry.value.tags
      .filter(tag => namespaceName(tag.namespace) === name)
      .sort((a, b) => a.value.localeCompare(b.value));
  }

  /** `event` 命名空间下的全部标签, 用于活动组下拉. */
  function eventTags(): TagEntity[] {
    return tagsInNamespace("event");
  }

  /** 按 `命名空间名称 + value` 查找已注册标签. */
  function lookup(namespace: string, value: string): TagEntity | undefined {
    const namespaceEntity = registry.value.namespaces.find(item => item.name === namespace);
    if (!namespaceEntity) return undefined;
    return registry.value.tags.find(
      tag => tag.namespace === namespaceEntity.id && tag.value === value
    );
  }

  /**
   * 注册一个用户标签 (已存在时复用), 返回后端登记的实体.
   *
   * 注册后重新拉取注册表, 以便新命名空间的显示名等信息同步到前端.
   */
  async function register(namespace: string, value: string): Promise<TagEntity> {
    const tag = await registerTag(namespace, value);
    await reload();
    return tag;
  }

  /**
   * 按显示名创建用户标签 (Id 与技术键由后端生成), 并刷新注册表.
   */
  async function create(namespace: string, display: LocalizedString): Promise<TagEntity> {
    const tag = await registerTagWithDisplay(namespace, display);
    await reload();
    return tag;
  }

  /**
   * 按显示名创建用户命名空间 (Id 与技术键由后端生成), 并刷新注册表.
   */
  async function createNamespace(display: LocalizedString): Promise<TagNamespace> {
    const namespace = await registerNamespaceWithDisplay(display);
    await reload();
    return namespace;
  }

  return {
    registry,
    loaded,
    loading,
    ensureLoaded,
    reload,
    getTag,
    getNamespace,
    namespaceName,
    namespaceLabel,
    tagValue,
    tagLabel,
    tagLabelWithNamespace,
    tagClass,
    sortedTags,
    groupedTags,
    tagsInNamespace,
    eventTags,
    lookup,
    register,
    create,
    createNamespace,
  };
}
