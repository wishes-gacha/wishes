<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { LocalizedString, TagId } from '../types';
import LocalizedInput from './common/LocalizedInput.vue';
import TagSelector from './common/TagSelector.vue';

const props = defineProps<{
  initialContent?: LocalizedString,
  initialTitle?: LocalizedString,
  initialTags?: TagId[],
}>();

const emit = defineEmits<{
  (e: 'change', data: {
    content: LocalizedString,
    title: LocalizedString,
    tags: TagId[],
    valid: boolean
  }): void;
}>();

const { t } = useI18n();

// 表单数据
const localContent = ref<LocalizedString>({ ...(props.initialContent ?? {}) });
const localTitle = ref<LocalizedString>({ ...(props.initialTitle ?? {}) });
const localTags = ref<TagId[]>([...(props.initialTags || [])]);

// 监听变化通知父组件
watch([localContent, localTitle, localTags], () => {
  emit('change', {
    content: { ...localContent.value },
    title: Object.keys(localTitle.value).length ? { ...localTitle.value } : {},
    tags: [...localTags.value],
    valid: Object.values(localContent.value).some(v => v.trim().length > 0),
  });
}, { deep: true, immediate: true });

const nameValid = computed(() => 
  Object.values(localContent.value).some(v => v.trim().length > 0)
)
</script>

<template>
  <div class="card-form">
    <!-- 各语言名称 -->
    <div class="form-group">
      <label>
        {{ t('card.name') }}
        <span v-if="!nameValid" class="required-hint">{{ t('card.nameRequired') }}</span>
      </label>
      <LocalizedInput v-model="localContent" :placeholder="t('card.namePlaceholder')" />
    </div>

    <!-- 各语言称号 (可选) -->
    <div class="form-group">
      <label>{{ t('card.title') }}</label>
      <LocalizedInput v-model="localTitle" :placeholder="t('card.titlePlaceholder')" />
    </div>

    <!-- 标签 -->
    <div class="form-group">
      <label>{{ t('card.tags') }}</label>
      <TagSelector v-model="localTags" show-event-hint />
    </div>
  </div>
</template>

<style scoped>
.card-form {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.form-group label {
  font-size: 1.4rem;
  font-weight: 500;
  color: #b0c0d0;
}

.required-hint {
  margin-left: 5px;
  font-size: 1.2rem;
  color: #e74c3c;
}

/* 多语言输入行 */
.locale-rows {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.locale-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.locale-label {
  flex: 0 0 68px;
  font-size: 1.1rem;
  color: #6a7a90;
  text-align: right;
  user-select: none;
}

.form-input {
  flex: 1;
  background: #0b0e14;
  border: none;
  border-bottom: 3px solid #2a3340;
  /* border: 1px solid #2a3340; */
  /* border-radius: 8px; */
  padding: 6px 8px;
  color: #e4e8ef;
  font-size: 1.3rem;
  font-family: inherit;
}
.form-input:focus {
  outline: none;
  border-color: #007bff;
}

</style>
