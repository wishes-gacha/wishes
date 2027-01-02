import { nextTick } from "vue";
import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  create: vi.fn(),
  createNamespace: vi.fn(),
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
      createNamespace: mocks.createNamespace,
    }),
  };
});

vi.mock("vue-i18n", () => ({
  useI18n: () => ({
    t: (key: string, params?: Record<string, unknown>) =>
      params ? `${key}:${Object.values(params).join(",")}` : key,
    locale: { value: "zh-CN" },
  }),
}));

import TagEditorDrawer from "../TagEditorDrawer.vue";
import TagCreateDialog from "../TagCreateDialog.vue";

const NSelectStub = {
  name: "NSelect",
  props: {
    value: { type: String, default: null },
    options: { type: Array, default: () => [] },
    placeholder: { type: String, default: "" },
  },
  emits: ["update:value"],
  template: `
    <select class="n-select-stub" :value="value ?? ''" @change="$emit('update:value', $event.target.value)">
      <option v-for="option in options" :key="option.value" :value="option.value">{{ option.label }}</option>
    </select>
  `,
};

const LocalizedInputStub = {
  name: "LocalizedInput",
  props: {
    modelValue: { type: Object, default: () => ({}) },
    placeholder: { type: String, default: "" },
  },
  emits: ["update:modelValue"],
  template: `
    <div class="localized-stub">
      <input
        class="localized-main"
        :placeholder="placeholder"
        :value="modelValue['zh-CN'] ?? ''"
        @input="$emit('update:modelValue', { ...modelValue, 'zh-CN': $event.target.value })"
      />
      <input
        class="localized-extra"
        :placeholder="placeholder"
        :value="modelValue.en ?? ''"
        @input="$emit('update:modelValue', { ...modelValue, en: $event.target.value })"
      />
    </div>
  `,
};

function pointerEvent(type: string, props: Record<string, unknown>): Event {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.assign(event, props);
  return event;
}

function mockRect(
  element: Element,
  rect: { left: number; top: number; right: number; bottom: number }
) {
  (element as HTMLElement).getBoundingClientRect = () => ({
    ...rect,
    width: rect.right - rect.left,
    height: rect.bottom - rect.top,
    x: rect.left,
    y: rect.top,
    toJSON: () => ({}),
  }) as DOMRect;
}

function findPill(wrapper: ReturnType<typeof mount>, text: string) {
  return wrapper.findAll(".available-pill").find(node => node.text().includes(text));
}

function mountDialog(props: { show: boolean; defaultNamespace?: string }) {
  return mount(TagCreateDialog, {
    props,
    global: {
      stubs: {
        Select: NSelectStub,
        LocalizedInput: LocalizedInputStub,
      },
    },
  });
}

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

    const hydro = findPill(wrapper, "水");
    expect(hydro).toBeTruthy();
    await hydro!.trigger("click");

    expect(wrapper.emitted("update:modelValue")?.[0]).toEqual([["tag-pyro", "tag-hydro"]]);

    const removeButton = wrapper.find(".selected-pill .pill-remove");
    await removeButton.trigger("click");
    expect(wrapper.emitted("update:modelValue")?.[1]).toEqual([[]]);

    wrapper.unmount();
  });

  it("按搜索词过滤可用标签", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    await wrapper.find(".search-input").setValue("水");
    await nextTick();

    expect(wrapper.findAll(".available-pill")).toHaveLength(1);
    expect(wrapper.find(".available-pill").text()).toContain("水");

    wrapper.unmount();
  });

  it("在可选区域中用配色区分内置与用户标签", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    const official = findPill(wrapper, "火");
    const local = findPill(wrapper, "自定义");
    expect(official!.classes()).toContain("origin-official");
    expect(local!.classes()).toContain("origin-local");

    wrapper.unmount();
  });

  it("卡片编辑时显示活动标签提示", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [], showEventHint: true },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    const hint = wrapper.find(".event-hint");
    expect(hint.exists()).toBe(true);
    expect(hint.text()).toBe("tagEditor.eventHint");
    wrapper.unmount();

    const without = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();
    expect(without.find(".event-hint").exists()).toBe(false);
    without.unmount();
  });

  it("拖拽可用标签到已选区可添加", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: [] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    mockRect(wrapper.find(".selected-zone").element, { left: 0, top: 0, right: 500, bottom: 120 });
    mockRect(wrapper.find(".available-zone").element, { left: 0, top: 120, right: 500, bottom: 600 });

    const hydro = findPill(wrapper, "水")!;
    hydro.element.dispatchEvent(pointerEvent("pointerdown", {
      button: 0, pointerId: 7, clientX: 50, clientY: 300,
    }));
    window.dispatchEvent(pointerEvent("pointermove", {
      pointerId: 7, clientX: 50, clientY: 50,
    }));
    await nextTick();
    expect(document.body.querySelector(".drag-ghost")).not.toBeNull();
    window.dispatchEvent(pointerEvent("pointerup", {
      pointerId: 7, clientX: 50, clientY: 50,
    }));
    await nextTick();

    expect(wrapper.emitted("update:modelValue")?.[0]).toEqual([["tag-hydro"]]);
    expect(document.body.querySelector(".drag-ghost")).toBeNull();

    wrapper.unmount();
  });

  it("拖拽已选标签到可选区可移除", async () => {
    const wrapper = mount(TagEditorDrawer, {
      props: { show: true, modelValue: ["tag-pyro"] },
      global: { stubs: { TagCreateDialog: true } },
    });
    await flushPromises();

    mockRect(wrapper.find(".selected-zone").element, { left: 0, top: 0, right: 500, bottom: 120 });
    mockRect(wrapper.find(".available-zone").element, { left: 0, top: 120, right: 500, bottom: 600 });

    const selected = wrapper.find(".selected-pill");
    selected.element.dispatchEvent(pointerEvent("pointerdown", {
      button: 0, pointerId: 9, clientX: 50, clientY: 50,
    }));
    window.dispatchEvent(pointerEvent("pointermove", {
      pointerId: 9, clientX: 50, clientY: 300,
    }));
    window.dispatchEvent(pointerEvent("pointerup", {
      pointerId: 9, clientX: 50, clientY: 300,
    }));

    expect(wrapper.emitted("update:modelValue")?.[0]).toEqual([[]]);

    wrapper.unmount();
  });
});

describe("TagCreateDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("输入相似显示名时提示复用已有标签", async () => {
    const wrapper = mountDialog({ show: true, defaultNamespace: "attribute" });
    await flushPromises();

    await wrapper.find('input[placeholder="tagCreate.displayPlaceholder"]').setValue("火");
    await nextTick();

    const similar = wrapper.findAll(".similar-item");
    expect(similar).toHaveLength(1);
    await similar[0].trigger("click");

    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-pyro" });

    wrapper.unmount();
  });

  it("按多语言显示名调用创建接口", async () => {
    mocks.create.mockResolvedValue({
      id: "tag-new",
      namespace: "ns-attr",
      value: "ice",
      display: { "zh-CN": "冰", en: "Ice" },
      origin: "local",
    });

    const wrapper = mountDialog({ show: true, defaultNamespace: "attribute" });
    await flushPromises();

    const inputs = wrapper.findAll('input[placeholder="tagCreate.displayPlaceholder"]');
    await inputs[0].setValue("冰");
    await nextTick();
    await inputs[1].setValue("Ice");
    await nextTick();
    await wrapper.find(".btn-confirm").trigger("click");
    await flushPromises();

    expect(mocks.create).toHaveBeenCalledWith("attribute", { "zh-CN": "冰", en: "Ice" });
    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-new" });

    wrapper.unmount();
  });

  it("创建新命名空间时可复用相似已有命名空间", async () => {
    mocks.create.mockResolvedValue({
      id: "tag-new",
      namespace: "ns-attr",
      value: "pyro",
      display: { "zh-CN": "火" },
      origin: "local",
    });

    const wrapper = mountDialog({ show: true, defaultNamespace: "attribute" });
    await flushPromises();

    await wrapper.find("select.n-select-stub").setValue("__new_namespace__");
    await nextTick();
    await wrapper
      .find('input[placeholder="tagCreate.namespaceDisplayPlaceholder"]')
      .setValue("属性");
    await nextTick();

    const similar = wrapper.findAll(".similar-item");
    expect(similar).toHaveLength(1);
    expect(similar[0].text()).toContain("属性");
    await similar[0].trigger("click");
    await nextTick();

    expect(wrapper.find("select.n-select-stub").element).toHaveProperty("value", "attribute");
    expect(wrapper.find('input[placeholder="tagCreate.namespaceDisplayPlaceholder"]').exists()).toBe(false);

    await wrapper.find('input[placeholder="tagCreate.displayPlaceholder"]').setValue("火");
    await nextTick();
    await wrapper.find(".btn-confirm").trigger("click");
    await flushPromises();

    expect(mocks.createNamespace).not.toHaveBeenCalled();
    expect(mocks.create).toHaveBeenCalledWith("attribute", { "zh-CN": "火" });
    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-new" });

    wrapper.unmount();
  });

  it("创建新命名空间并创建标签", async () => {
    mocks.createNamespace.mockResolvedValue({
      id: "ns-new",
      name: "element",
      display: { "zh-CN": "元素" },
      origin: "local",
    });
    mocks.create.mockResolvedValue({
      id: "tag-new",
      namespace: "ns-new",
      value: "ice",
      display: { "zh-CN": "冰" },
      origin: "local",
    });

    const wrapper = mountDialog({ show: true, defaultNamespace: "attribute" });
    await flushPromises();

    await wrapper.find("select.n-select-stub").setValue("__new_namespace__");
    await nextTick();

    await wrapper
      .find('input[placeholder="tagCreate.namespaceDisplayPlaceholder"]')
      .setValue("元素");
    await nextTick();
    await wrapper.find('input[placeholder="tagCreate.displayPlaceholder"]').setValue("冰");
    await nextTick();
    await wrapper.find(".btn-confirm").trigger("click");
    await flushPromises();

    expect(mocks.createNamespace).toHaveBeenCalledWith({ "zh-CN": "元素" });
    expect(mocks.create).toHaveBeenCalledWith("element", { "zh-CN": "冰" });
    expect(wrapper.emitted("created")?.[0]?.[0]).toMatchObject({ id: "tag-new" });

    wrapper.unmount();
  });
});
