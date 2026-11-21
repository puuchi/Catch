<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
import { host } from '../bridge';
import { attachComposerResources, busy, dispatch, generation, ui } from '../store';
import { validateResourceInput } from '../resource-validation';
const error = ref('');
const errorField = ref<'target' | 'title' | null>(null);
const modifying = computed(() => ui.resourceDraft?.mode === 'relocate');
const targetLabel = computed(() =>
  ui.resourceDraft?.kind === 'web'
    ? '网页地址'
    : ui.resourceDraft?.kind === 'folder'
      ? '文件夹路径'
      : '文件路径',
);
watch(
  () => ui.resourceDraft,
  () => (error.value = ''),
);
async function browse() {
  const draft = ui.resourceDraft;
  if (!draft || draft.kind === 'web') return;
  try {
    const paths = await host.pick(generation.value, draft.kind);
    if (ui.resourceDraft === draft && paths[0]) draft.target = paths[0];
  } catch (cause) {
    errorField.value = null;
    error.value = (cause as Error).message;
  }
}
async function save() {
  const draft = ui.resourceDraft;
  if (!draft || busy.value) return;
  const result = validateResourceInput(draft.kind, draft.target, draft.title);
  if (!result.ok) {
    error.value = result.message;
    errorField.value = result.field;
    return;
  }
  errorField.value = null;
  try {
    if (draft.owner.kind === 'composer') {
      attachComposerResources([
        {
          id: crypto.randomUUID(),
          kind: 'web',
          target: result.target,
          title: result.title,
        },
      ]);
      ui.resourceDraft = null;
      return;
    }
    await dispatch(
      'resources',
      draft.mode === 'attach' ? 'attach' : 'relocate',
      draft.mode === 'attach'
        ? { owner: draft.owner, kind: draft.kind, target: result.target, title: result.title }
        : { owner: draft.owner, resourceId: draft.id, target: result.target, title: result.title },
    );
    ui.resourceDraft = null;
  } catch (cause) {
    error.value = String((cause as Error).message);
  }
}
</script>
<template>
  <Modal
    v-if="ui.resourceDraft"
    :title="modifying ? '资料' : '关联网页'"
    @close="ui.resourceDraft = null"
    ><form novalidate @submit.prevent="save">
      <div class="editor-body">
        <label class="stack-field"
          >{{ targetLabel }}
          <span class="resource-target-field">
            <input
              v-model="ui.resourceDraft.target"
              :aria-label="targetLabel"
              :aria-invalid="!!error && errorField === 'target'"
              :aria-describedby="
                error && errorField === 'target' ? 'resource-target-error' : undefined
              "
              :placeholder="ui.resourceDraft.kind === 'web' ? 'https://…' : undefined"
              autofocus
              @input="error = ''"
            />
            <button
              v-if="ui.resourceDraft.kind !== 'web'"
              class="icon-button"
              type="button"
              v-tooltip="ui.resourceDraft.kind === 'folder' ? '选择文件夹' : '选择文件'"
              :aria-label="ui.resourceDraft.kind === 'folder' ? '选择文件夹' : '选择文件'"
              :disabled="!!busy"
              @click="browse"
            >
              <Icon name="folder" />
            </button>
          </span>
        </label>
        <p
          v-if="error && errorField === 'target'"
          id="resource-target-error"
          role="alert"
          class="editor-error"
        >
          {{ error }}
        </p>
        <label class="stack-field"
          >名称（可选）
          <input
            v-model="ui.resourceDraft.title"
            aria-label="资料名称"
            :aria-invalid="!!error && errorField === 'title'"
            :aria-describedby="error && errorField === 'title' ? 'resource-title-error' : undefined"
            placeholder="名称（可选）"
            maxlength="200"
            @input="error = ''"
          />
        </label>
        <p
          v-if="error && errorField === 'title'"
          id="resource-title-error"
          role="alert"
          class="editor-error"
        >
          {{ error }}
        </p>
        <p v-if="error && !errorField" role="alert" class="editor-error">{{ error }}</p>
      </div>
      <footer class="editor-buttons" :class="{ 'resource-editor-buttons': modifying }">
        <button v-if="!modifying" type="button" @click="ui.resourceDraft = null">取消</button
        ><button class="primary" :disabled="!!busy">保存</button>
      </footer>
    </form></Modal
  >
</template>
