<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { TagId } from '../../types';
import { useTagRegistry } from '../../composables/useTagRegistry';
import TagEditorDrawer from '../tag/TagEditorDrawer.vue';

const props = defineProps<{
  modelValue: TagId[];
}>();

const emit = defineEmits<{
  (e: 'update:modelValue', value: TagId[]): void;
}>();

const { t } = useI18n();
const { tagLabelWithNamespace, getTag } = useTagRegistry();
const showDrawer = ref(false);

function onUpdate(value: TagId[]) {
  emit('update:modelValue', value);
}

function removeTag(tag: TagId) {
  onUpdate(props.modelValue.filter(id => id !== tag));
}

function originClass(tag: TagId): string {
  return getTag(tag)?.origin === 'official' ? 'origin-official' : 'origin-local';
}
</script>

<template>
  <div class="tag-selector">
    <div class="selected-tags">
      <span
        v-for="tag in modelValue"
        :key="tag"
        class="tag-item"
        :class="originClass(tag)"
      >
        {{ tagLabelWithNamespace(tag) }}
        <button type="button" class="tag-remove" @click="removeTag(tag)">✕</button>
      </span>
      <span v-if="modelValue.length === 0" class="no-tags">{{ t('card.noTags') }}</span>
    </div>

    <button type="button" class="edit-tags-btn" @click="showDrawer = true">
      {{ t('tagEditor.title') }}
    </button>

    <TagEditorDrawer
      v-model:show="showDrawer"
      :model-value="modelValue"
      @update:model-value="onUpdate"
    />
  </div>
</template>

<style scoped>
.tag-selector {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.selected-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  padding: 4px 0;
  min-height: 24px;
}
.tag-item {
  background: rgba(79, 110, 247, 0.15);
  border: 1px solid transparent;
  padding: 2px 8px 2px 14px;
  border-radius: 16px;
  font-size: 1.1rem;
  color: #b0c0d0;
  display: flex;
  align-items: center;
  gap: 4px;
}
.tag-item.origin-official {
  border-color: rgba(79, 110, 247, 0.65);
}
.tag-item.origin-local {
  border-color: #4a5a70;
}
.tag-remove {
  background: none;
  border: none;
  color: #6a7a90;
  cursor: pointer;
  font-size: 0.9rem;
  padding: 0 2px;
}
.tag-remove:hover {
  color: #ff6b6b;
}
.no-tags {
  color: #4a5a70;
  font-size: 1.1rem;
}
.edit-tags-btn {
  align-self: flex-start;
  background: #3b4b5e;
  border: 1px solid #2a3340;
  border-radius: 6px;
  padding: 4px 16px;
  color: #e4e8ef;
  font-size: 1.2rem;
  cursor: pointer;
}
.edit-tags-btn:hover {
  background: #475a70;
  border-color: #007bff;
}
</style>
