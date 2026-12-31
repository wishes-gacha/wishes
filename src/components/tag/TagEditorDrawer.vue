<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { TagEntity, TagId } from '../../types';
import { useTagRegistry } from '../../composables/useTagRegistry';
import { filterTagsByQuery, removeTagId } from '../../utils/tagSearch';
import TagCreateDialog from './TagCreateDialog.vue';

const props = defineProps<{
  show: boolean;
  modelValue: TagId[];
  title?: string;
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
const draggingId = ref<TagId | null>(null);
const showCreateDialog = ref(false);
const createNamespace = ref<string | undefined>(undefined);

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

function originClass(origin: string): string {
  return origin === 'official' ? 'origin-official' : 'origin-local';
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
  emit('update:modelValue', removeTagId(props.modelValue, id));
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

const DRAG_MIME = 'application/x-wishes-tag';

function onDragStart(event: DragEvent, id: TagId) {
  draggingId.value = id;
  if (!event.dataTransfer) return;
  event.dataTransfer.setData(DRAG_MIME, id);
  event.dataTransfer.setData('text/plain', id);
  event.dataTransfer.effectAllowed = 'copyMove';
}

function onDragEnd() {
  draggingId.value = null;
}

function draggedId(event: DragEvent): TagId | null {
  return event.dataTransfer?.getData(DRAG_MIME)
    || event.dataTransfer?.getData('text/plain')
    || draggingId.value;
}

function onDragOver(event: DragEvent) {
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
}

function onDropSelected(event: DragEvent) {
  event.preventDefault();
  const id = draggedId(event);
  if (id) add(id);
  draggingId.value = null;
}

function onDropAvailable(event: DragEvent) {
  event.preventDefault();
  const id = draggedId(event);
  if (id && props.modelValue.includes(id)) remove(id);
  draggingId.value = null;
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.show && !showCreateDialog.value) {
    close();
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown));

watch(
  () => props.show,
  async (show) => {
    if (!show) return;
    query.value = '';
    await ensureLoaded();
    await nextTick();
    searchInput.value?.focus();
  }
);
</script>

<template>
  <div v-if="show" class="drawer-mask" @click.self="close">
    <aside class="tag-drawer" role="dialog" aria-modal="true">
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

      <section
        class="selected-zone"
        :class="{ 'drop-active': draggingId !== null }"
        @dragover="onDragOver"
        @drop="onDropSelected"
      >
        <h4>{{ t('tagEditor.selected', { count: modelValue.length }) }}</h4>
        <div class="selected-list">
          <span
            v-for="id in modelValue"
            :key="id"
            class="tag-pill selected-pill"
            :class="originClass(tagOrigin(id))"
            draggable="true"
            :title="tagLabelWithNamespace(id)"
            @dragstart="onDragStart($event, id)"
            @dragend="onDragEnd"
          >
            <span class="pill-text">{{ tagLabelWithNamespace(id) }}</span>
            <button
              type="button"
              class="pill-remove"
              :aria-label="t('tagEditor.remove')"
              @click="remove(id)"
            >✕</button>
          </span>
          <span v-if="modelValue.length === 0" class="empty-text">
            {{ t('tagEditor.selectedEmpty') }}
          </span>
        </div>
      </section>

      <section class="available-zone" @dragover="onDragOver" @drop="onDropAvailable">
        <div class="available-header">
          <h4>{{ t('tagEditor.available') }}</h4>
          <span class="drag-hint">{{ t('tagEditor.dragHint') }}</span>
        </div>

        <p v-if="availableGroups.length === 0" class="empty-text">
          {{ t('tagEditor.noMatches') }}
        </p>

        <div v-for="group in availableGroups" :key="group.id" class="ns-group">
          <div class="ns-header">
            <span class="ns-label">
              {{ group.label }}
              <span v-if="group.label !== group.name" class="ns-name">{{ group.name }}</span>
            </span>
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
              draggable="true"
              :title="tagLabelWithNamespace(tag.id)"
              @dragstart="onDragStart($event, tag.id)"
              @dragend="onDragEnd"
              @click="add(tag.id)"
            >
              {{ tagLabel(tag.id) }}
            </span>
          </div>
        </div>
      </section>

      <footer class="drawer-footer">
        <button type="button" class="btn-done" @click="close">{{ t('tagEditor.done') }}</button>
      </footer>
    </aside>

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

.selected-zone {
  margin: 12px 20px 0;
  padding: 10px;
  border-radius: 8px;
  background: #0b0e14;
  border: 1px dashed #2a3340;
  transition: border-color 0.2s, background 0.2s;
  flex-shrink: 0;
}
.selected-zone.drop-active {
  border-color: #007bff;
  background: rgba(79, 110, 247, 0.08);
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

.available-zone {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 12px 20px 16px;
  scrollbar-width: thin;
  scrollbar-color: #2a3340 transparent;
}
.available-zone::-webkit-scrollbar {
  width: 4px;
}
.available-zone::-webkit-scrollbar-thumb {
  background: #2a3340;
  border-radius: 4px;
}
.available-header {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
  margin-bottom: 4px;
}
.drag-hint {
  font-size: 1rem;
  color: #4a5a70;
}
.ns-group {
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
.ns-name {
  font-size: 1rem;
  font-weight: normal;
  color: #4a5a70;
  margin-left: 4px;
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
  gap: 4px;
  padding: 2px 10px;
  border-radius: 12px;
  border: 1px solid transparent;
  font-size: 1.15rem;
  color: #b0c0d0;
  background: rgba(255, 255, 255, 0.06);
  user-select: none;
  cursor: pointer;
  transition: background 0.2s, border-color 0.2s;
}
.tag-pill.origin-official {
  border-color: rgba(79, 110, 247, 0.65);
}
.tag-pill.origin-local {
  border-color: #4a5a70;
}
.selected-pill {
  background: rgba(79, 110, 247, 0.15);
  cursor: grab;
}
.available-pill:hover {
  background: rgba(79, 110, 247, 0.25);
  color: #fff;
}
.pill-remove {
  background: none;
  border: none;
  color: #6a7a90;
  cursor: pointer;
  font-size: 0.95rem;
  padding: 0 2px;
}
.pill-remove:hover {
  color: #ff6b6b;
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
</style>
