<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { NSelect } from 'naive-ui';
import type { SelectOption } from 'naive-ui';
import type { TagEntity, TagNamespace } from '../../types';
import { useTagRegistry } from '../../composables/useTagRegistry';
import { findSimilarTags } from '../../utils/tagSearch';

const props = defineProps<{
  show: boolean;
  /** 打开时预选的命名空间名称 (来自抽屉中的命名空间分组"+"按钮). */
  defaultNamespace?: string;
}>();

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void;
  (e: 'created', tag: TagEntity): void;
}>();

const { t, locale } = useI18n();
const {
  registry,
  ensureLoaded,
  namespaceLabel,
  tagLabelWithNamespace,
  create,
} = useTagRegistry();

const namespaceName = ref<string | null>(null);
const displayName = ref('');
const error = ref('');
const submitting = ref(false);
const inputRef = ref<HTMLInputElement | null>(null);

const currentLocale = computed(() => String(locale.value));

function namespaceOptionLabel(namespace: TagNamespace): string {
  const label = namespaceLabel(namespace.id);
  return label === namespace.name ? namespace.name : `${label} (${namespace.name})`;
}

const namespaceOptions = computed<SelectOption[]>(() =>
  [...registry.value.namespaces]
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(namespace => ({
      value: namespace.name,
      label: namespaceOptionLabel(namespace),
    }))
);

const selectedNamespace = computed(() =>
  registry.value.namespaces.find(namespace => namespace.name === namespaceName.value)
);

const similarTags = computed(() => {
  const query = displayName.value.trim();
  if (!query || !selectedNamespace.value) return [];

  return findSimilarTags(registry.value.tags, query, {
    namespaceId: selectedNamespace.value.id,
    limit: 5,
  });
});

const canSubmit = computed(() =>
  displayName.value.trim().length > 0
  && namespaceName.value !== null
  && !submitting.value
);

function originClass(tag: TagEntity): string {
  return tag.origin === 'official' ? 'origin-official' : 'origin-local';
}

function originBadge(tag: TagEntity): string {
  return tag.origin === 'official' ? t('tagEditor.badgeBuiltin') : t('tagEditor.badgeUser');
}

watch(
  () => props.show,
  async (show) => {
    if (!show) return;

    await ensureLoaded();
    displayName.value = '';
    error.value = '';
    submitting.value = false;

    const names = registry.value.namespaces.map(namespace => namespace.name);
    if (props.defaultNamespace && names.includes(props.defaultNamespace)) {
      namespaceName.value = props.defaultNamespace;
    } else {
      namespaceName.value = names[0] ?? null;
    }

    await nextTick();
    inputRef.value?.focus();
  },
  { immediate: true }
);

function close() {
  emit('update:show', false);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.show) {
    close();
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown));

function reuse(tag: TagEntity) {
  emit('created', tag);
  close();
}

async function createTag() {
  const text = displayName.value.trim();
  const namespace = namespaceName.value;
  if (!text || !namespace) {
    error.value = t('tagCreate.nameRequired');
    return;
  }

  submitting.value = true;
  error.value = '';
  try {
    const tag = await create(namespace, { [currentLocale.value]: text });
    emit('created', tag);
    close();
  } catch (e) {
    error.value = t('tagCreate.failed', { error: String(e) });
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <div v-if="show" class="modal-overlay" @click="close">
    <div class="modal-content" @click.stop>
      <div class="modal-header">
        <h3>{{ t('tagCreate.title') }}</h3>
        <button class="close-btn" @click="close">✕</button>
      </div>

      <div class="modal-body">
        <label class="field-label">{{ t('tagCreate.namespace') }}</label>
        <n-select
          v-model:value="namespaceName"
          :options="namespaceOptions"
          :placeholder="t('tagCreate.namespacePlaceholder')"
        />

        <label class="field-label">
          {{ t('tagCreate.displayName', { locale: currentLocale }) }}
        </label>
        <input
          ref="inputRef"
          v-model="displayName"
          class="display-input"
          :placeholder="t('tagCreate.displayPlaceholder')"
          @keydown.enter="canSubmit && createTag()"
        />

        <div v-if="similarTags.length > 0" class="similar-section">
          <div class="similar-title">{{ t('tagCreate.similarTitle') }}</div>
          <div class="similar-list">
            <button
              v-for="item in similarTags"
              :key="item.tag.id"
              type="button"
              class="similar-item"
              @click="reuse(item.tag)"
            >
              <span class="origin-badge" :class="originClass(item.tag)">
                {{ originBadge(item.tag) }}
              </span>
              <span class="similar-label">{{ tagLabelWithNamespace(item.tag.id) }}</span>
              <span class="reuse-label">{{ t('tagCreate.reuse') }}</span>
            </button>
          </div>
        </div>

        <p class="notice">{{ t('tagCreate.notice') }}</p>
        <span v-if="error" class="error-text">{{ error }}</span>
      </div>

      <div class="modal-footer">
        <button class="btn-cancel" @click="close">{{ t('common.cancel') }}</button>
        <button class="btn-confirm" :disabled="!canSubmit" @click="createTag">
          {{ similarTags.length > 0 ? t('tagCreate.createAnyway') : t('tagCreate.confirm') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.7);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 500;
}
.modal-content {
  background: #1a212b;
  border-radius: 16px;
  padding: 20px;
  width: 90%;
  max-width: 460px;
  border: 1px solid #2a3340;
  display: flex;
  flex-direction: column;
}
.modal-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}
.modal-header h3 {
  font-size: 2rem;
  margin: 0;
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

.modal-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.field-label {
  font-size: 1.3rem;
  font-weight: 500;
  color: #b0c0d0;
  margin-top: 6px;
}
.display-input {
  background: #0b0e14;
  border: 1px solid #2a3340;
  border-radius: 8px;
  padding: 6px 10px;
  color: #e4e8ef;
  font-size: 1.3rem;
  font-family: inherit;
}
.display-input:focus {
  outline: none;
  border-color: #007bff;
}

.similar-section {
  margin-top: 8px;
  padding: 8px;
  border-radius: 8px;
  background: #0b0e14;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.similar-title {
  font-size: 1.2rem;
  color: #b0c0d0;
}
.similar-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.similar-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid #2a3340;
  border-radius: 6px;
  padding: 4px 8px;
  color: #e4e8ef;
  font-size: 1.2rem;
  cursor: pointer;
  text-align: left;
}
.similar-item:hover {
  border-color: #007bff;
  background: rgba(79, 110, 247, 0.15);
}
.similar-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.reuse-label {
  color: #6bb8ff;
  font-size: 1.1rem;
  flex-shrink: 0;
}

.origin-badge {
  padding: 0 7px;
  border-radius: 10px;
  font-size: 0.95rem;
  line-height: 1.7;
  font-weight: 600;
  flex-shrink: 0;
  white-space: nowrap;
}
.origin-official {
  background: #3f5efb;
  color: #fff;
}
.origin-local {
  background: #2f9e5f;
  color: #fff;
}

.notice {
  font-size: 1.1rem;
  color: #6a7a90;
  margin: 4px 0 0;
}
.error-text {
  color: #e74c3c;
  font-size: 1.1rem;
}

.modal-footer {
  display: flex;
  gap: 12px;
  justify-content: flex-end;
  padding-top: 16px;
}
.btn-confirm {
  background: #007bff;
  border: none;
  border-radius: 8px;
  padding: 8px 24px;
  color: #fff;
  font-weight: 600;
  cursor: pointer;
}
.btn-confirm:hover:not(:disabled) {
  background: #3d9bff;
}
.btn-confirm:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.btn-cancel {
  background: transparent;
  border: 1px solid #2d3642;
  border-radius: 8px;
  padding: 8px 24px;
  color: #b0c0d0;
  cursor: pointer;
}
.btn-cancel:hover {
  background: #2d3642;
}
</style>
