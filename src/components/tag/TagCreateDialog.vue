<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { NSelect } from 'naive-ui';
import type { SelectOption } from 'naive-ui';
import type { LocalizedString, TagEntity, TagNamespace } from '../../types';
import { useTagRegistry } from '../../composables/useTagRegistry';
import { findSimilarNamespaces, findSimilarTags } from '../../utils/tagSearch';
import LocalizedInput from '../common/LocalizedInput.vue';

/** 下拉框中代表“新建命名空间”的哨兵值 (不是合法命名空间技术键). */
const NEW_NAMESPACE = '__new_namespace__';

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
  createNamespace,
} = useTagRegistry();

const namespaceName = ref<string | null>(null);
const displayName = ref<LocalizedString>({});
const namespaceDisplay = ref<LocalizedString>({});
const error = ref('');
const submitting = ref(false);

const currentLocale = computed(() => String(locale.value));
const creatingNamespace = computed(() => namespaceName.value === NEW_NAMESPACE);

function cleanedLocalized(value: LocalizedString): LocalizedString {
  const result: LocalizedString = {};
  for (const [lang, text] of Object.entries(value)) {
    const trimmed = text.trim();
    if (trimmed) result[lang] = trimmed;
  }
  return result;
}

const cleanedDisplay = computed(() => cleanedLocalized(displayName.value));
const cleanedNamespaceDisplay = computed(() => cleanedLocalized(namespaceDisplay.value));

function primaryDisplayText(value: LocalizedString): string {
  return value[currentLocale.value]?.trim()
    || Object.values(value).map(text => text.trim()).find(Boolean)
    || '';
}

function namespaceOptionLabel(namespace: TagNamespace): string {
  return namespaceLabel(namespace.id);
}

const namespaceOptions = computed<SelectOption[]>(() => [
  ...[...registry.value.namespaces]
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(namespace => ({
      value: namespace.name,
      label: namespaceOptionLabel(namespace),
    })),
  { value: NEW_NAMESPACE, label: t('tagCreate.newNamespaceOption') },
]);

const selectedNamespace = computed(() =>
  creatingNamespace.value
    ? undefined
    : registry.value.namespaces.find(namespace => namespace.name === namespaceName.value)
);

const similarTags = computed(() => {
  const query = primaryDisplayText(displayName.value);
  if (!query || !selectedNamespace.value) return [];

  return findSimilarTags(registry.value.tags, query, {
    namespaceId: selectedNamespace.value.id,
    limit: 5,
  });
});

const similarNamespaces = computed(() => {
  if (!creatingNamespace.value) return [];
  const query = primaryDisplayText(namespaceDisplay.value);
  if (!query) return [];

  return findSimilarNamespaces(registry.value.namespaces, query, 5);
});

const canSubmit = computed(() =>
  Object.keys(cleanedDisplay.value).length > 0
  && namespaceName.value !== null
  && (!creatingNamespace.value || Object.keys(cleanedNamespaceDisplay.value).length > 0)
  && !submitting.value
);

function originClass(origin: string): string {
  return origin === 'official' ? 'origin-official' : 'origin-local';
}

function originBadge(origin: string): string {
  return origin === 'official' ? t('tagEditor.badgeBuiltin') : t('tagEditor.badgeUser');
}

function reuseNamespace(namespace: TagNamespace) {
  namespaceName.value = namespace.name;
  namespaceDisplay.value = {};
  error.value = '';
}

watch(
  () => props.show,
  async (show) => {
    if (!show) return;

    await ensureLoaded();
    displayName.value = {};
    namespaceDisplay.value = {};
    error.value = '';
    submitting.value = false;

    const names = registry.value.namespaces.map(namespace => namespace.name);
    if (props.defaultNamespace && names.includes(props.defaultNamespace)) {
      namespaceName.value = props.defaultNamespace;
    } else {
      namespaceName.value = names[0] ?? NEW_NAMESPACE;
    }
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
  const display = cleanedDisplay.value;
  if (!namespaceName.value || Object.keys(display).length === 0) {
    error.value = t('tagCreate.nameRequired');
    return;
  }
  if (creatingNamespace.value && Object.keys(cleanedNamespaceDisplay.value).length === 0) {
    error.value = t('tagCreate.namespaceNameRequired');
    return;
  }

  submitting.value = true;
  error.value = '';
  try {
    let namespace = namespaceName.value;
    if (creatingNamespace.value) {
      const createdNamespace = await createNamespace(cleanedNamespaceDisplay.value);
      namespace = createdNamespace.name;
    }
    const tag = await create(namespace, display);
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

        <template v-if="creatingNamespace">
          <label class="field-label">{{ t('tagCreate.namespaceDisplay') }}</label>
          <LocalizedInput
            v-model="namespaceDisplay"
            :placeholder="t('tagCreate.namespaceDisplayPlaceholder')"
          />

          <div v-if="similarNamespaces.length > 0" class="similar-section">
            <div class="similar-title">{{ t('tagCreate.similarNamespaceTitle') }}</div>
            <div class="similar-list">
              <button
                v-for="item in similarNamespaces"
                :key="item.namespace.id"
                type="button"
                class="similar-item"
                @click="reuseNamespace(item.namespace)"
              >
                <span class="origin-badge" :class="originClass(item.namespace.origin)">
                  {{ originBadge(item.namespace.origin) }}
                </span>
                <span class="similar-label">{{ namespaceLabel(item.namespace.id) }}</span>
                <span class="reuse-label">{{ t('tagCreate.reuse') }}</span>
              </button>
            </div>
          </div>
        </template>

        <label class="field-label">{{ t('tagCreate.displayName') }}</label>
        <LocalizedInput
          v-model="displayName"
          :placeholder="t('tagCreate.displayPlaceholder')"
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
              <span class="origin-badge" :class="originClass(item.tag.origin)">
                {{ originBadge(item.tag.origin) }}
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
  display: inline-flex;
  align-items: center;
  padding: 0 7px;
  border-radius: 10px;
  border: 1px solid transparent;
  font-size: 0.95rem;
  line-height: 1.65;
  font-weight: 600;
  flex-shrink: 0;
  white-space: nowrap;
}
.origin-official {
  background: rgba(79, 110, 247, 0.12);
  color: #9db2ff;
  border-color: #4f6ef7;
}
.origin-local {
  background: rgba(80, 200, 120, 0.12);
  color: #7fd8a0;
  border-color: #3fbf78;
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
