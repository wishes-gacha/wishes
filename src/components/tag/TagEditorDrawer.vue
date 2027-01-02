<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { TagEntity, TagId } from '../../types';
import { useTagRegistry } from '../../composables/useTagRegistry';
import { filterTagsByQuery, removeTagId } from '../../utils/tagSearch';
import TagCreateDialog from './TagCreateDialog.vue';

type DragSource = 'selected' | 'available';
type DropTarget = 'selected' | 'available' | null;

interface DragState {
  id: TagId;
  source: DragSource;
  pointerId: number;
  startX: number;
  startY: number;
  x: number;
  y: number;
  active: boolean;
}

const DRAG_THRESHOLD = 4;

const props = defineProps<{
  show: boolean;
  modelValue: TagId[];
  title?: string;
  /** 是否显示“卡片上的活动标签不影响抽卡分组”的提示. */
  showEventHint?: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void;
  (e: 'update:modelValue', value: TagId[]): void;
}>();

const { t } = useI18n();
const {
  registry,
  ensureLoaded,
  getTag,
  getNamespace,
  namespaceLabel,
  tagLabel,
  tagLabelWithNamespace,
} = useTagRegistry();

const query = ref('');
const searchInput = ref<HTMLInputElement | null>(null);
const selectedZone = ref<HTMLElement | null>(null);
const availableZone = ref<HTMLElement | null>(null);
const dragState = ref<DragState | null>(null);
const dropTarget = ref<DropTarget>(null);
const showCreateDialog = ref(false);
const createNamespace = ref<string | undefined>(undefined);

let skipClick = false;
let skipClickTimer: ReturnType<typeof setTimeout> | null = null;

interface TagGroupView {
  id: string;
  name: string;
  label: string;
  tags: TagEntity[];
}

const availableTags = computed(() => {
  const selected = new Set(props.modelValue);
  const candidates = registry.value.tags.filter(tag => !selected.has(tag.id));
  return filterTagsByQuery(candidates, query.value, tag => {
    const namespace = getNamespace(tag.namespace);
    return namespace ? [namespace.name, namespaceLabel(namespace.id)] : [];
  });
});

const availableGroups = computed<TagGroupView[]>(() => {
  const groups = new Map<string, TagGroupView>();

  for (const tag of availableTags.value) {
    let group = groups.get(tag.namespace);
    if (!group) {
      const namespace = getNamespace(tag.namespace);
      group = {
        id: tag.namespace,
        name: namespace?.name ?? tag.namespace,
        label: namespace ? namespaceLabel(namespace.id) : tag.namespace,
        tags: [],
      };
      groups.set(tag.namespace, group);
    }
    group.tags.push(tag);
  }

  return Array.from(groups.values()).sort((a, b) => a.name.localeCompare(b.name));
});

const canDropOnSelected = computed(() =>
  dragState.value?.active === true
  && dragState.value.source === 'available'
  && dropTarget.value === 'selected'
);

const canDropOnAvailable = computed(() =>
  dragState.value?.active === true
  && dragState.value.source === 'selected'
  && dropTarget.value === 'available'
);

function originClass(origin: string): string {
  return origin === 'official' ? 'origin-official' : 'origin-local';
}

function originBadge(origin: string): string {
  return origin === 'official' ? t('tagEditor.badgeBuiltin') : t('tagEditor.badgeUser');
}

function tagOrigin(id: TagId): string {
  return getTag(id)?.origin ?? 'local';
}

function add(id: TagId) {
  if (!props.modelValue.includes(id)) {
    emit('update:modelValue', [...props.modelValue, id]);
  }
}

function remove(id: TagId) {
  if (props.modelValue.includes(id)) {
    emit('update:modelValue', removeTagId(props.modelValue, id));
  }
}

function onAvailableClick(id: TagId) {
  if (skipClick) return;
  add(id);
}

function close() {
  emit('update:show', false);
}

function openCreate(namespace?: string) {
  createNamespace.value = namespace;
  showCreateDialog.value = true;
}

function onTagCreated(tag: TagEntity) {
  add(tag.id);
  showCreateDialog.value = false;
}

function insideRect(rect: DOMRect, x: number, y: number): boolean {
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
}

function hitTest(x: number, y: number): DropTarget {
  if (selectedZone.value && insideRect(selectedZone.value.getBoundingClientRect(), x, y)) {
    return 'selected';
  }
  if (availableZone.value && insideRect(availableZone.value.getBoundingClientRect(), x, y)) {
    return 'available';
  }
  return null;
}

function suppressNextClick() {
  skipClick = true;
  if (skipClickTimer) clearTimeout(skipClickTimer);
  skipClickTimer = setTimeout(() => {
    skipClick = false;
    skipClickTimer = null;
  }, 0);
}

function startDrag(event: PointerEvent, id: TagId, source: DragSource) {
  if (event.button !== 0) return;
  if ((event.target as HTMLElement | null)?.closest('.pill-remove')) return;

  skipClick = false;
  dragState.value = {
    id,
    source,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    x: event.clientX,
    y: event.clientY,
    active: false,
  };
  dropTarget.value = null;
}

function onPointerMove(event: PointerEvent) {
  const drag = dragState.value;
  if (!drag || event.pointerId !== drag.pointerId) return;

  if (!drag.active) {
    const distance = Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY);
    if (distance < DRAG_THRESHOLD) return;
    drag.active = true;
    document.body.style.userSelect = 'none';
  }

  event.preventDefault();
  drag.x = event.clientX;
  drag.y = event.clientY;
  dropTarget.value = hitTest(event.clientX, event.clientY);
}

function resetDrag() {
  if (dragState.value?.active) {
    document.body.style.userSelect = '';
  }
  dragState.value = null;
  dropTarget.value = null;
}

function onPointerUp(event: PointerEvent) {
  const drag = dragState.value;
  if (!drag || event.pointerId !== drag.pointerId) return;

  if (drag.active) {
    const target = dropTarget.value;
    if (target === 'selected' && drag.source === 'available') {
      add(drag.id);
    } else if (target === 'available' && drag.source === 'selected') {
      remove(drag.id);
    }
    suppressNextClick();
  }
  resetDrag();
}

function onPointerCancel(event: PointerEvent) {
  if (dragState.value?.pointerId === event.pointerId) {
    resetDrag();
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || !props.show) return;
  if (dragState.value) {
    resetDrag();
    return;
  }
  if (!showCreateDialog.value) close();
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown);
  window.addEventListener('pointermove', onPointerMove, { passive: false });
  window.addEventListener('pointerup', onPointerUp);
  window.addEventListener('pointercancel', onPointerCancel);
});

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown);
  window.removeEventListener('pointermove', onPointerMove);
  window.removeEventListener('pointerup', onPointerUp);
  window.removeEventListener('pointercancel', onPointerCancel);
  if (skipClickTimer) clearTimeout(skipClickTimer);
  resetDrag();
});

watch(
  () => props.show,
  async (show) => {
    if (!show) {
      resetDrag();
      return;
    }
    query.value = '';
    await ensureLoaded();
    await nextTick();
    searchInput.value?.focus();
  }
);
</script>

<template>
  <div v-if="show" class="drawer-mask" @click.self="close">
    <aside
      class="tag-drawer"
      :class="{ dragging: dragState?.active }"
      role="dialog"
      aria-modal="true"
    >
      <header class="drawer-header">
        <h3>{{ title ?? t('tagEditor.title') }}</h3>
        <div class="header-actions">
          <button type="button" class="btn-new-tag" @click="openCreate()">
            {{ t('tagEditor.newTag') }}
          </button>
          <button type="button" class="close-btn" @click="close">✕</button>
        </div>
      </header>

      <div class="drawer-search">
        <input
          ref="searchInput"
          v-model="query"
          class="search-input"
          :placeholder="t('tagEditor.searchPlaceholder')"
        />
      </div>

      <p v-if="showEventHint" class="event-hint">{{ t('tagEditor.eventHint') }}</p>

      <h4 class="selected-header">{{ t('tagEditor.selected', { count: modelValue.length }) }}</h4>

      <section
        ref="selectedZone"
        class="selected-zone"
        :class="{ 'drop-active': canDropOnSelected }"
      >
        <div class="selected-list">
          <span
            v-for="id in modelValue"
            :key="id"
            class="tag-pill selected-pill"
            :class="originClass(tagOrigin(id))"
            :title="tagLabelWithNamespace(id)"
            @pointerdown="startDrag($event, id, 'selected')"
          >
            <span class="origin-badge" :class="originClass(tagOrigin(id))">
              {{ originBadge(tagOrigin(id)) }}
            </span>
            <span class="pill-text">{{ tagLabelWithNamespace(id) }}</span>
            <button
              type="button"
              class="pill-remove"
              :aria-label="t('tagEditor.remove')"
              @pointerdown.stop
              @click="remove(id)"
            >✕</button>
          </span>
          <span v-if="modelValue.length === 0" class="empty-text">
            {{ t('tagEditor.selectedEmpty') }}
          </span>
        </div>
      </section>

      <div class="available-header">
        <h4>{{ t('tagEditor.available') }}</h4>
        <span class="drag-hint">{{ t('tagEditor.dragHint') }}</span>
        <span class="origin-legend">
          <span class="origin-badge origin-official">{{ t('tagEditor.badgeBuiltin') }}</span>
          <span class="origin-badge origin-local">{{ t('tagEditor.badgeUser') }}</span>
        </span>
      </div>

      <section
        ref="availableZone"
        class="available-zone"
        :class="{ 'drop-active': canDropOnAvailable }"
      >
        <p v-if="availableGroups.length === 0" class="empty-text">
          {{ t('tagEditor.noMatches') }}
        </p>

        <div v-for="group in availableGroups" :key="group.id" class="ns-group">
          <div class="ns-header">
            <span class="ns-label">{{ group.label }}</span>
            <button
              type="button"
              class="ns-add"
              :title="t('tagEditor.addToNamespace')"
              @click="openCreate(group.name)"
            >＋</button>
          </div>
          <div class="ns-tags">
            <span
              v-for="tag in group.tags"
              :key="tag.id"
              class="tag-pill available-pill"
              :class="originClass(tag.origin)"
              :title="tagLabelWithNamespace(tag.id)"
              @pointerdown="startDrag($event, tag.id, 'available')"
              @click="onAvailableClick(tag.id)"
            >
              <!-- 列表中不展示标签来源徽章, 只用颜色区分 -->
              <span class="pill-text">{{ tagLabel(tag.id) }}</span>
            </span>
          </div>
        </div>
      </section>

      <footer class="drawer-footer">
        <button type="button" class="btn-done" @click="close">{{ t('tagEditor.done') }}</button>
      </footer>
    </aside>

    <Teleport to="body">
      <div
        v-if="dragState?.active"
        class="drag-ghost"
        :class="originClass(tagOrigin(dragState.id))"
        :style="{ left: `${dragState.x}px`, top: `${dragState.y}px` }"
      >
        <!-- 拖动时需要明显区分内置/用户标签, 故这个标签来源徽章保留 -->
        <span class="origin-badge" :class="originClass(tagOrigin(dragState.id))">
          {{ originBadge(tagOrigin(dragState.id)) }}
        </span>
        <span>{{ tagLabelWithNamespace(dragState.id) }}</span>
      </div>
    </Teleport>

    <TagCreateDialog
      :show="showCreateDialog"
      :default-namespace="createNamespace"
      @update:show="showCreateDialog = $event"
      @created="onTagCreated"
    />
  </div>
</template>

<style scoped>
.drawer-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  backdrop-filter: blur(2px);
  display: flex;
  justify-content: flex-end;
  z-index: 400;
}

.tag-drawer {
  width: min(460px, 92vw);
  height: 100%;
  background: #1a212b;
  border-left: 1px solid #2a3340;
  display: flex;
  flex-direction: column;
  box-shadow: -8px 0 24px rgba(0, 0, 0, 0.35);
}
.tag-drawer.dragging,
.tag-drawer.dragging .tag-pill {
  cursor: grabbing;
}

.drawer-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 20px;
  border-bottom: 1px solid #2a3340;
}
.drawer-header h3 {
  font-size: 2rem;
  margin: 0;
}
.header-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.btn-new-tag {
  background: #007bff;
  border: none;
  border-radius: 6px;
  padding: 4px 12px;
  color: #fff;
  font-size: 1.15rem;
  cursor: pointer;
  white-space: nowrap;
}
.btn-new-tag:hover {
  background: #3d9bff;
}
.close-btn {
  background: none;
  border: none;
  color: #6a7a90;
  font-size: 1.8rem;
  cursor: pointer;
}
.close-btn:hover {
  color: #fff;
}

.drawer-search {
  padding: 12px 20px 0;
}
.search-input {
  width: 100%;
  background: #0b0e14;
  border: 1px solid #2a3340;
  border-radius: 8px;
  padding: 6px 10px;
  color: #e4e8ef;
  font-size: 1.3rem;
  font-family: inherit;
}
.search-input:focus {
  outline: none;
  border-color: #007bff;
}

.selected-header {
  padding: 12px 20px 0;
}
.selected-zone {
  margin: 8px 20px 0;
  padding: 10px;
  border-radius: 8px;
  background: #0b0e14;
  border: 1px dashed #2a3340;
  transition: border-color 0.2s, background 0.2s;
  flex-shrink: 0;
  max-height: 30vh;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
  scrollbar-color: #2a3340 transparent;
}
.selected-zone::-webkit-scrollbar {
  width: 4px;
}
.selected-zone::-webkit-scrollbar-thumb {
  background: #2a3340;
  border-radius: 4px;
}
.selected-zone.drop-active {
  border-color: #007bff;
  background: rgba(79, 110, 247, 0.12);
}
.selected-zone h4,
.available-zone h4 {
  margin: 0 0 6px;
  font-size: 1.25rem;
  color: #b0c0d0;
}
.selected-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  min-height: 26px;
}

.available-header {
  display: flex;
  padding: 12px 20px 6px;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.available-zone {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 6px 20px 16px;
  border-radius: 8px;
  scrollbar-width: thin;
  scrollbar-color: #2a3340 transparent;
  transition: box-shadow 0.2s, background 0.2s;
}
.available-zone::-webkit-scrollbar {
  width: 4px;
}
.available-zone::-webkit-scrollbar-thumb {
  background: #2a3340;
  border-radius: 4px;
}
.available-zone.drop-active {
  box-shadow: inset 0 0 0 2px #3fbf78;
  background: rgba(80, 200, 120, 0.06);
}
.available-header h4 {
  margin: 0;
}
.drag-hint {
  font-size: 1rem;
  color: #4a5a70;
}
.origin-legend {
  display: inline-flex;
  gap: 4px;
  margin-left: auto;
}
.ns-group + .ns-group {
  margin-top: 10px;
}
.ns-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 4px;
}
.ns-label {
  font-size: 1.2rem;
  font-weight: bold;
  color: #6a7a90;
}
.ns-add {
  background: none;
  border: 1px solid #2a3340;
  border-radius: 4px;
  color: #6a7a90;
  font-size: 1.1rem;
  line-height: 1.2;
  padding: 0 6px;
  cursor: pointer;
}
.ns-add:hover {
  border-color: #007bff;
  color: #9db2ff;
}
.ns-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.tag-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 12px;
  border: 1px solid transparent;
  font-size: 1.15rem;
  color: #dfe6ff;
  background: rgba(255, 255, 255, 0.06);
  user-select: none;
  touch-action: none;
  cursor: grab;
  transition: background 0.2s, border-color 0.2s, filter 0.2s;
}
.tag-pill.origin-official {
  background: rgba(79, 110, 247, 0.14);
  border-color: rgba(79, 110, 247, 0.75);
  color: #dfe6ff;
}
.tag-pill.origin-local {
  background: rgba(80, 200, 120, 0.11);
  border-color: rgba(63, 191, 120, 0.7);
  color: #d8f5e2;
}
.selected-pill {
  cursor: grab;
}
.available-pill:hover {
  filter: brightness(1.18);
}
.pill-remove {
  background: none;
  border: none;
  color: #9db2ff;
  cursor: pointer;
  font-size: 0.95rem;
  padding: 0 2px;
}
.pill-remove:hover {
  color: #ff6b6b;
}

.origin-badge {
  display: inline-flex;
  align-items: center;
  padding: 0 6px;
  border-radius: 9px;
  border: 1px solid transparent;
  font-size: 0.95rem;
  line-height: 1.55;
  font-weight: 600;
  white-space: nowrap;
  flex-shrink: 0;
}
.origin-badge.origin-official {
  background: rgba(79, 110, 247, 0.12);
  color: #9db2ff;
  border-color: #4f6ef7;
}
.origin-badge.origin-local {
  background: rgba(80, 200, 120, 0.12);
  color: #7fd8a0;
  border-color: #3fbf78;
}

.event-hint {
  margin: 10px 20px 0;
  padding: 6px 10px;
  border-radius: 6px;
  background: rgba(247, 183, 49, 0.08);
  border: 1px solid rgba(247, 183, 49, 0.35);
  color: #e8c36a;
  font-size: 1.05rem;
  line-height: 1.5;
}

.empty-text {
  color: #4a5a70;
  font-size: 1.1rem;
  margin: 0;
}

.drawer-footer {
  padding: 12px 20px;
  border-top: 1px solid #2a3340;
  display: flex;
  justify-content: flex-end;
}
.btn-done {
  background: #3b4b5e;
  border: none;
  border-radius: 6px;
  padding: 6px 22px;
  color: #fff;
  font-size: 1.25rem;
  cursor: pointer;
}
.btn-done:hover {
  background: #475a70;
}

.drag-ghost {
  position: fixed;
  z-index: 600;
  transform: translate(-50%, -50%);
  pointer-events: none;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 12px;
  border: 1px solid #007bff;
  background: #1a212b;
  color: #fff;
  font-size: 1.15rem;
  white-space: nowrap;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.5);
}
.drag-ghost.origin-local {
  border-color: #3fbf78;
}
</style>
