import { describe, expect, it } from "vitest";
import {
  editDistance,
  filterTagsByQuery,
  findSimilarNamespaces,
  findSimilarTags,
  normalizeSearchText,
} from "../tagSearch";
import type { TagEntity, TagNamespace } from "../../types";

function makeTag(
  id: string,
  value: string,
  display: Record<string, string> = {},
  namespace = "ns-game"
): TagEntity {
  return { id, namespace, value, display, origin: "official" };
}

const tags: TagEntity[] = [
  makeTag("tag-pyro", "pyro", { "zh-CN": "火", en: "Pyro", ja: "炎" }),
  makeTag("tag-hydro", "hydro", { "zh-CN": "水", en: "Hydro", ja: "水" }),
  makeTag("tag-fire", "fire", { "zh-CN": "火焰" }, "ns-element"),
];

describe("normalizeSearchText", () => {
  it("去首尾空白并转小写", () => {
    expect(normalizeSearchText("  PyRo  ")).toBe("pyro");
  });
});

describe("editDistance", () => {
  it("计算 ASCII 编辑距离", () => {
    expect(editDistance("kitten", "sitting")).toBe(3);
    expect(editDistance("pyro", "pyro")).toBe(0);
  });

  it("按 Unicode 码点计算中文编辑距离", () => {
    expect(editDistance("火", "火元素")).toBe(2);
  });
});

describe("filterTagsByQuery", () => {
  it("匹配任何语言的显示名与技术键", () => {
    expect(filterTagsByQuery(tags, "pyro").map(tag => tag.id)).toEqual(["tag-pyro"]);
    expect(filterTagsByQuery(tags, "炎").map(tag => tag.id)).toEqual(["tag-pyro"]);
    expect(filterTagsByQuery(tags, "FIRE").map(tag => tag.id)).toEqual(["tag-fire"]);
  });

  it("空查询返回全部标签", () => {
    expect(filterTagsByQuery(tags, "  ")).toHaveLength(tags.length);
  });

  it("支持额外文本 (如命名空间显示名)", () => {
    const matches = filterTagsByQuery(tags, "元素", tag =>
      tag.namespace === "ns-element" ? ["元素"] : []
    );
    expect(matches.map(tag => tag.id)).toEqual(["tag-fire"]);
  });
});

describe("findSimilarTags", () => {
  it("按 完全匹配 -> 前缀 -> 子串 -> 编辑距离 排序", () => {
    const results = findSimilarTags(tags, "火");
    expect(results[0].tag.id).toBe("tag-pyro");
    expect(results.some(result => result.tag.id === "tag-fire")).toBe(true);
  });

  it("单字中文不做模糊匹配", () => {
    const results = findSimilarTags(tags, "火");
    expect(results.map(result => result.tag.id)).not.toContain("tag-hydro");
  });

  it("可限定命名空间", () => {
    const results = findSimilarTags(tags, "fire", { namespaceId: "ns-element" });
    expect(results.map(result => result.tag.id)).toEqual(["tag-fire"]);
  });

  it("空查询不返回候选", () => {
    expect(findSimilarTags(tags, "   ")).toEqual([]);
  });
});

describe("findSimilarNamespaces", () => {
  const namespaces: TagNamespace[] = [
    { id: "ns-attr", name: "attribute", display: { "zh-CN": "属性", en: "Attribute" }, origin: "official" },
    { id: "ns-custom", name: "custom", display: { "zh-CN": "自定义" }, origin: "local" },
  ];

  it("按显示名匹配已有命名空间", () => {
    const results = findSimilarNamespaces(namespaces, "属性");
    expect(results[0].namespace.id).toBe("ns-attr");
    expect(results.map(result => result.namespace.id)).not.toContain("ns-custom");
  });

  it("支持英文显示名与技术键匹配", () => {
    expect(findSimilarNamespaces(namespaces, "custom")[0].namespace.id).toBe("ns-custom");
    expect(findSimilarNamespaces(namespaces, "Attribute")[0].namespace.id).toBe("ns-attr");
  });

  it("空查询不返回候选", () => {
    expect(findSimilarNamespaces(namespaces, "  ")).toEqual([]);
  });
});
