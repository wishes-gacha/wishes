import { beforeEach, describe, expect, it, vi } from "vitest";
import { getTagRegistry, registerNamespaceWithDisplay, registerTag, registerTagWithDisplay } from "../../api/tags";
import type { TagRegistry } from "../../types";

vi.mock("../../api/tags", () => ({
  getTagRegistry: vi.fn(),
  registerTag: vi.fn(),
  registerTagWithDisplay: vi.fn(),
  registerNamespaceWithDisplay: vi.fn(),
}));

// 单测不处于组件 setup 上下文, mock 掉 i18n 并固定为简体中文
vi.mock("vue-i18n", () => ({
  useI18n: () => ({ locale: { value: "zh-CN" } }),
}));

const baseRegistry: TagRegistry = {
  namespaces: [
    { id: "ns-game", name: "game", display: { "zh-CN": "游戏", en: "Game" }, origin: "official" },
    { id: "ns-element", name: "element", display: {}, origin: "official"},
  ],
  tags: [
    {
      id: "tag-genshin",
      namespace: "ns-game",
      value: "genshin",
      display: { "zh-CN": "原神", en: "Genshin Impact" },
      origin: "official"
    },
    { 
      id: "tag-fire",
      namespace: "ns-element",
      value: "fire",
      display: {},
      origin: "official"
    },
  ],
};

/** 每个用例都重新加载模块, 避免单例状态串场. */
async function loadComposable() {
  const { useTagRegistry } = await import("../useTagRegistry");
  return useTagRegistry();
}

describe("useTagRegistry", () => {
  beforeEach(() => {
    vi.resetModules();
    vi.clearAllMocks();
    (getTagRegistry as ReturnType<typeof vi.fn>).mockResolvedValue(baseRegistry);
  });

  it("只请求一次注册表并解析显示名", async () => {
    const registry = await loadComposable();
    await registry.ensureLoaded();
    await registry.ensureLoaded();

    expect(getTagRegistry).toHaveBeenCalledTimes(1);
    expect(registry.tagLabel("tag-genshin")).toBe("原神");
    expect(registry.namespaceLabel("ns-game")).toBe("游戏");
  });

  it("没有翻译时回退到技术键", async () => {
    const registry = await loadComposable();
    await registry.ensureLoaded();

    expect(registry.tagLabel("tag-fire")).toBe("fire");
    expect(registry.tagLabelWithNamespace("tag-fire")).toBe("element · fire");
  });

  it("生成与 CSS 约定一致的类名", async () => {
    const registry = await loadComposable();
    await registry.ensureLoaded();

    expect(registry.tagClass("tag-genshin")).toBe("tag-game-genshin");
    expect(registry.tagClass("missing")).toBe("tag-unknown");
  });

  it("按命名空间分组并排序", async () => {
    const registry = await loadComposable();
    await registry.ensureLoaded();

    const groups = registry.groupedTags(["tag-fire", "tag-genshin"]);

    expect(groups.map(group => group.name)).toEqual(["element", "game"]);
    expect(groups[1].label).toBe("游戏");
    expect(groups[1].tags.map(tag => tag.id)).toEqual(["tag-genshin"]);
  });

  it("注册新标签后重新拉取注册表", async () => {
    const created = { id: "tag-ice", namespace: "ns-element", value: "ice", display: {} };
    (registerTag as ReturnType<typeof vi.fn>).mockResolvedValue(created);
    (getTagRegistry as ReturnType<typeof vi.fn>)
      .mockResolvedValueOnce(baseRegistry)
      .mockResolvedValueOnce({
        ...baseRegistry,
        tags: [...baseRegistry.tags, created],
      });

    const registry = await loadComposable();
    await registry.ensureLoaded();
    const tag = await registry.register("element", "ice");

    expect(registerTag).toHaveBeenCalledWith("element", "ice");
    expect(tag.id).toBe("tag-ice");
    expect(getTagRegistry).toHaveBeenCalledTimes(2);
    expect(registry.tagValue("tag-ice")).toBe("ice");
  });

  it("按显示名创建用户标签后重新拉取注册表", async () => {
    const created = {
      id: "tag-ice",
      namespace: "ns-element",
      value: "tag_1a2b3c4d",
      display: { "zh-CN": "冰" },
      origin: "local",
    };
    (registerTagWithDisplay as ReturnType<typeof vi.fn>).mockResolvedValue(created);
    (getTagRegistry as ReturnType<typeof vi.fn>)
      .mockResolvedValueOnce(baseRegistry)
      .mockResolvedValueOnce({
        ...baseRegistry,
        tags: [...baseRegistry.tags, created],
      });

    const registry = await loadComposable();
    await registry.ensureLoaded();
    const tag = await registry.create("element", { "zh-CN": "冰" });

    expect(registerTagWithDisplay).toHaveBeenCalledWith("element", { "zh-CN": "冰" });
    expect(tag.id).toBe("tag-ice");
    expect(getTagRegistry).toHaveBeenCalledTimes(2);
    expect(registry.tagLabel("tag-ice")).toBe("冰");
  });

  it("按显示名创建用户命名空间后重新拉取注册表", async () => {
    const created = {
      id: "ns-new",
      name: "element",
      display: { "zh-CN": "元素" },
      origin: "local",
    };
    (registerNamespaceWithDisplay as ReturnType<typeof vi.fn>).mockResolvedValue(created);
    (getTagRegistry as ReturnType<typeof vi.fn>)
      .mockResolvedValueOnce(baseRegistry)
      .mockResolvedValueOnce({
        ...baseRegistry,
        namespaces: [...baseRegistry.namespaces, created],
      });

    const registry = await loadComposable();
    await registry.ensureLoaded();
    const namespace = await registry.createNamespace({ "zh-CN": "元素" });

    expect(registerNamespaceWithDisplay).toHaveBeenCalledWith({ "zh-CN": "元素" });
    expect(namespace.name).toBe("element");
    expect(getTagRegistry).toHaveBeenCalledTimes(2);
    expect(registry.namespaceLabel("ns-new")).toBe("元素");
  });

  it("查询 event 命名空间下的活动标签", async () => {
    const withEvent: TagRegistry = {
      namespaces: [{ id: "ns-event", name: "event", display: {}, origin: "official" }],
      tags: [
        { id: "tag-up", namespace: "ns-event", value: "up", display: { "zh-CN": "概率提升" }, origin: "official" },
        { id: "tag-std", namespace: "ns-event", value: "standard", display: {}, origin: "official" },
      ],
    };
    (getTagRegistry as ReturnType<typeof vi.fn>).mockResolvedValue(withEvent);

    const registry = await loadComposable();
    await registry.ensureLoaded();

    expect(registry.eventTags().map(tag => tag.id)).toEqual(["tag-std", "tag-up"]);
    expect(registry.tagLabel("tag-up")).toBe("概率提升");
  });
});
