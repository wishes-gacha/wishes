import { nextTick } from "vue";
import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  create: vi.fn(),
}));

vi.mock("../../../composables/useTagRegistry", async () => {
  const { ref } = await import("vue");
  const registry = ref({
    namespaces: [
      { id: "ns-attr", name: "attribute", display: { "zh-CN": "属性" }, origin: "official" },
      { id: "ns-custom", name: "custom", display: {}, origin: "local" },
    ],
    tags: [
      { id: "tag-pyro", namespace: "ns-attr", value: "pyro", display: { "zh-CN": "火" }, origin: "official" },
      { id: "tag-hydro", namespace: "ns-attr", value: "hydro", display: { "zh-CN": "水" }, origin: "official" },
      { id: "tag-custom", namespace: "ns-custom", value: "tag_12345678", display: { "zh-CN": "自定义" }, origin: "local" },
    ],
  });

  const findTag = (id: string) => registry.value.tags.find(tag => tag.id === id);
  const findNamespace = (id: string) => registry.value.namespaces.find(ns => ns.id === id);
  const namespaceLabel = (id: string) => {
    const namespace = findNamespace(id);
    return namespace?.display?.["zh-CN"] ?? namespace?.name ?? id;
  };
  const tagLabel = (id: string) => {
    const tag = findTag(id);
    return tag?.display?.["zh-CN"] ?? tag?.value ?? id;
  };

  return {
    useTagRegistry: () => ({
      registry,
      ensureLoaded: vi.fn(async () => {}),
      getTag: findTag,
      getNamespace: findNamespace,
      namespaceLabel,
      tagLabel,
      tagLabelWithNamespace: (id: string) => {
        const tag = findTag(id);
        return tag ? `${namespaceLabel(tag.namespace)} · ${tagLabel(id)}` : id;
      },
      create: mocks.create,
    }),
  };
});

vi.mock("../../../composables/useLocaleText", () => ({
  originLabel: (_t: unknown, origin: string) => origin,
}));

vi.mock("vue-i18n", () => ({
  useI18n: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key}:${Object.values(params).join(",")}` : key,
    locale: { value: "zh-CN" },
  }),
}));

import TagEditorDrawer from "../TagEditorDrawer.vue";
import TagCreateDialog from "../TagCreateDialog.vue";

describe("TagEditorDrawer", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("点击可用标签添加, 点击已选标签移除", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: ["tag-pyro"] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    const hydro = wrapper.findAll(".available-pill").find(node => node.text() === "水");
    expect(hydro).toBeTruthy();
    await hydro!.trigger("click");

    expect(wrapper.emitted("update:modelValue")?.[0]).toEqual([["tag-pyro", "tag-hydro"]]);

    const removeButton = wrapper.find(".selected-pill .pill-remove");
    await removeButton.trigger("click");
    expect(wrapper.emitted("update:modelValue")?.[1]).toEqual([[]]);
  });

  it("按搜索词过滤可用标签", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    await wrapper.find(".search-input").setValue("水");
    await nextTick();

    const labels = wrapper.findAll(".available-pill").map(node => node.text());
    expect(labels).toEqual(["水"]);
  });

  it("用样式区分内置与用户标签", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    const pills = wrapper.findAll(".available-pill");
    const official = pills.find(node => node.text() === "火");
    const local = pills.find(node => node.text() === "自定义");
    expect(official!.classes()).toContain("origin-official");
    expect(local!.classes()).toContain("origin-local");
  });
});

describe("TagCreateDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("输入相似显示名时提示复用已有标签", async () => {
    const wrapper = mount(TagCreateDialog, {
      props: { show: true, defaultNamespace: "attribute" },
      global: { stubs: { NSelect: { template: "<div />" } } },
    });
    await flushPromises();

    await wrapper.find(".display-input").setValue("火");
    await nextTick();

    const similar = wrapper.findAll(".similar-item");
    expect(similar).toHaveLength(1);
    await similar[0].trigger("click");

    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-pyro" });
  });

  it("按当前语言调用创建接口", async () => {
    mocks.create.mockResolvedValue({
      id: "tag-new",
      namespace: "ns-attr",
      value: "ice",
      display: { "zh-CN": "冰" },
      origin: "local",
    });

    const wrapper = mount(TagCreateDialog, {
      props: { show: true, defaultNamespace: "attribute" },
      global: { stubs: { NSelect: { template: "<div />" } } },
    });
    await flushPromises();

    await wrapper.find(".display-input").setValue("冰");
    await wrapper.find(".btn-confirm").trigger("click");
    await flushPromises();

    expect(mocks.create).toHaveBeenCalledWith("attribute", { "zh-CN": "冰" });
    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-new" });
  });
});
