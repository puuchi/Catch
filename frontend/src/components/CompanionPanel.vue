<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import Icon from './Icon.vue';
import Modal from './Modal.vue';
import { host } from '../bridge';
import { flushUi, generation, state, ui } from '../store';
import {
  acceptCompanion,
  changeCompanion,
  collectCompanionDraft,
  companionData,
  companionDraft,
  companionError,
  editCompanionDraft,
  flushCompanionDraft,
  loadCompanion,
} from '../companion-state';
import type { CompanionDocument } from '../companion-state';
import { submitsNote } from '../companion';
import { searchRecords } from '../search';
import { editingElement, escapeRouter } from '../keyboard';
const emit = defineEmits<{ todo: [id: string] }>();
const opened = computed({
  get: () => !!ui.companionPanel,
  set: (value) => {
    ui.companionPanel = value ? 'inbox' : null;
  },
});
const enabled = computed(() => (state.value?.tracking.version || 0) >= 3);
const pending = ref(false);
const deleted = ref(ui.collection?.deleted || false);
const query = ref(ui.collection?.query || '');
const editingId = ref<string | undefined>(ui.collection?.editingId);
const recordText = ref(ui.collection?.recordText || '');
const quoteId = ref<string | undefined>(ui.collection?.quoteId);
const quoteText = ref(ui.collection?.quoteText || '');
const quoteEnabled = ref(ui.collection?.quoteEnabled ?? true);
watch([deleted, query, editingId, recordText, quoteId, quoteText, quoteEnabled], () => {
  ui.collection = {
    deleted: deleted.value,
    query: query.value,
    editingId: editingId.value,
    recordText: recordText.value,
    quoteId: quoteId.value,
    quoteText: quoteText.value,
    quoteEnabled: quoteEnabled.value,
  };
});
const composing = ref(false);
let composedAt = -Infinity;
let stop = () => {};
let disposed = false;
const noteInput = ref<HTMLTextAreaElement>();
const searchInput = ref<HTMLInputElement>();
onBeforeUnmount(
  escapeRouter.registerFind({
    active: () =>
      opened.value &&
      ui.companionPanel === 'inbox' &&
      (!editingElement(document.activeElement) || document.activeElement === searchInput.value),
    focus: () => {
      searchInput.value?.focus();
      searchInput.value?.select();
    },
  }),
);
onBeforeUnmount(
  escapeRouter.register({
    active: () => opened.value && !!query.value && document.activeElement === searchInput.value,
    priority: 110,
    close: () => {
      query.value = '';
    },
  }),
);
watch(opened, async (value) => {
  if (value && ui.companionPanel === 'inbox') {
    await nextTick();
    noteInput.value?.focus();
  }
});
function compositionEnd() {
  composing.value = false;
  composedAt = performance.now();
}
const rows = computed(() => {
  const records = companionData.value?.records || [];
  const matches = searchRecords(records, query.value, deleted.value);
  const byId = new Map(records.map((row) => [row.id, row]));
  return matches.map((match) => byId.get(match.id)!);
});
async function run(operation: () => Promise<unknown>) {
  if (pending.value) return;
  pending.value = true;
  companionError.value = '';
  try {
    await operation();
  } catch (error) {
    companionError.value = String(error);
  } finally {
    pending.value = false;
  }
}
async function close() {
  await run(async () => {
    await flushCompanionDraft();
    opened.value = false;
  });
}
function noteKey(event: KeyboardEvent) {
  if (submitsNote(event, composing.value || performance.now() - composedAt < 80)) {
    event.preventDefault();
    void run(collectCompanionDraft);
  }
}
function editRecord(id: string, text: string) {
  editingId.value = id;
  recordText.value = text;
}
async function saveRecord() {
  await run(async () => {
    const id = editingId.value,
      text = recordText.value;
    await changeCompanion({ type: 'edit-record', id, text });
    if (editingId.value === id && recordText.value === text) editingId.value = undefined;
  });
}
async function convert(id: string) {
  await run(async () => {
    await flushCompanionDraft();
    if (!companionData.value) return;
    const value = await host.companionConvert(generation.value, companionData.value.revision, id);
    acceptCompanion(value);
    const todoId = value.records.find((row) => row.id === id)?.todoId;
    if (todoId) {
      opened.value = false;
      emit('todo', todoId);
    }
  });
}
async function settings(patch: Partial<CompanionDocument>) {
  await run(async () => {
    const value = companionData.value;
    if (!value) return;
    await changeCompanion({
      type: 'settings',
      variant: patch.variant ?? value.variant,
      quotesEnabled: patch.quotesEnabled ?? value.quotesEnabled,
      breakSettings: patch.breakSettings ?? value.breakSettings,
    });
  });
}
function breakSetting(field: 'afterMinutes' | 'durationMinutes', event: Event) {
  const value = (event.target as HTMLInputElement).valueAsNumber;
  const max = field === 'afterMinutes' ? 480 : 120;
  if (!Number.isInteger(value) || value < 1 || value > max) {
    companionError.value = `请输入1–${max}分钟`;
    return;
  }
  if (companionData.value)
    void settings({ breakSettings: { ...companionData.value.breakSettings, [field]: value } });
}
async function saveQuote() {
  await run(async () => {
    const id = quoteId.value || crypto.randomUUID(),
      text = quoteText.value,
      enabled = quoteEnabled.value;
    // Keep the identity in the UI draft before sending so a lost reply retries the same quote.
    quoteId.value = id;
    await changeCompanion({ type: 'put-quote', id, text, enabled });
    if (quoteId.value === id && quoteText.value === text && quoteEnabled.value === enabled) {
      quoteId.value = undefined;
      quoteText.value = '';
      quoteEnabled.value = true;
    }
  });
}
async function startBreak() {
  await run(async () => {
    const current = state.value?.tracking.activities.find((row) => row.status === 'running');
    if (!current) return;
    await flushCompanionDraft();
    await flushUi();
    await host.companionAction(generation.value, 'break', current.id);
    opened.value = false;
  });
}
watch(
  enabled,
  async (active) => {
    if (!active) return;
    try {
      const unlisten = await host.on<CompanionDocument>('catch:companion-data', ({ payload }) =>
        acceptCompanion(payload),
      );
      if (disposed) {
        unlisten();
        return;
      }
      stop = unlisten;
      await loadCompanion(generation.value);
    } catch (error) {
      companionError.value = String(error);
    }
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  disposed = true;
  stop();
});
</script>
<template>
  <button
    v-if="enabled"
    class="icon-button"
    type="button"
    aria-label="收集与陪伴"
    v-tooltip="'收集与陪伴'"
    @click="opened = true"
  >
    <Icon name="list" />
  </button>
  <Modal v-if="opened && enabled" title="收集与陪伴" @close="close">
    <div class="companion-manager editor-body">
      <nav class="manager-tabs" aria-label="收集与陪伴分类">
        <button
          v-for="tab in [
            { id: 'inbox', text: '收集' },
            { id: 'quotes', text: '语录' },
            { id: 'settings', text: '陪伴' },
          ]"
          :key="tab.id"
          type="button"
          :aria-pressed="ui.companionPanel === tab.id"
          @click="ui.companionPanel = tab.id as 'inbox' | 'quotes' | 'settings'"
        >
          {{ tab.text }}
        </button>
      </nav>
      <p v-if="companionError" role="alert" class="editor-error">{{ companionError }}</p>
      <template v-if="!companionData"
        ><p>资料暂未加载，请保留草稿。</p>
        <button type="button" @click="run(() => loadCompanion(generation))">重试</button></template
      >
      <template v-else-if="ui.companionPanel === 'inbox'">
        <textarea
          ref="noteInput"
          :value="companionDraft"
          aria-label="收集内容"
          placeholder="先记下来…"
          maxlength="8000"
          rows="3"
          @input="editCompanionDraft(($event.target as HTMLTextAreaElement).value)"
          @keydown="noteKey"
          @compositionstart="composing = true"
          @compositionend="compositionEnd"
        />
        <div class="manager-actions">
          <button
            type="button"
            :disabled="pending || !companionDraft.trim()"
            v-tooltip="'收集 · Enter；换行 Shift+Enter'"
            @click="run(collectCompanionDraft)"
          >
            <Icon name="check" />收集</button
          ><input
            v-model="query"
            ref="searchInput"
            type="search"
            aria-label="搜索收集记录"
            placeholder="搜索记录"
          /><label><input v-model="deleted" type="checkbox" />已删除</label>
        </div>
        <p v-if="!rows.length" class="muted">暂无记录</p>
        <article
          v-for="record in rows"
          :key="record.id"
          :data-record-id="record.id"
          class="collected-record"
        >
          <time>收集 · {{ new Date(record.createdAt).toLocaleString() }}</time>
          <template v-if="editingId === record.id">
            <textarea v-model="recordText" aria-label="编辑收集记录" maxlength="8000" rows="3" />
            <div class="manager-actions">
              <button type="button" :disabled="pending" @click="saveRecord">保存</button
              ><button type="button" @click="editingId = undefined">取消</button>
            </div></template
          >
          <template v-else
            ><p>{{ record.text }}</p>
            <div class="manager-actions">
              <template v-if="record.deletedAt === null"
                ><button
                  type="button"
                  :disabled="pending"
                  @click="editRecord(record.id, record.text)"
                >
                  编辑</button
                ><button type="button" :disabled="pending" @click="convert(record.id)">
                  {{ record.todoId ? '查看待办' : '转为待办' }}</button
                ><button
                  type="button"
                  :disabled="pending"
                  @click="run(() => changeCompanion({ type: 'delete-record', id: record.id }))"
                >
                  删除
                </button></template
              >
              <button
                v-else
                type="button"
                :disabled="pending"
                @click="run(() => changeCompanion({ type: 'restore-record', id: record.id }))"
              >
                恢复
              </button>
            </div></template
          >
        </article>
      </template>
      <template v-else-if="ui.companionPanel === 'quotes'">
        <label
          ><input
            type="checkbox"
            :checked="companionData.quotesEnabled"
            :disabled="pending"
            @change="settings({ quotesEnabled: ($event.target as HTMLInputElement).checked })"
          />显示语录</label
        >
        <form @submit.prevent="saveQuote">
          <textarea v-model="quoteText" aria-label="语录内容" rows="2" maxlength="2000" />
          <div class="manager-actions">
            <label><input v-model="quoteEnabled" type="checkbox" />启用</label
            ><button :disabled="pending || !quoteText.trim()">
              {{ quoteId ? '保存' : '添加' }}</button
            ><button
              v-if="quoteId"
              type="button"
              @click="
                quoteId = undefined;
                quoteText = '';
              "
            >
              取消
            </button>
          </div>
        </form>
        <article v-for="quote in companionData.quotes" :key="quote.id" class="collected-record">
          <p>{{ quote.text }}</p>
          <div class="manager-actions">
            <span>{{ quote.enabled ? '启用' : '停用' }}</span><button
              type="button"
              @click="
                quoteId = quote.id;
                quoteText = quote.text;
                quoteEnabled = quote.enabled;
              "
            >
              编辑</button
            ><button
              type="button"
              :disabled="pending"
              @click="run(() => changeCompanion({ type: 'delete-quote', id: quote.id }))"
            >
              删除
            </button>
          </div>
        </article>
      </template>
      <template v-else>
        <label
          ><input
            type="checkbox"
            :checked="companionData.variant === 'plant'"
            :disabled="pending"
            @change="
              settings({ variant: ($event.target as HTMLInputElement).checked ? 'plant' : 'timer' })
            "
          />显示植物</label
        >
        <label
          ><input
            type="checkbox"
            :checked="companionData.breakSettings.enabled"
            :disabled="pending"
            @change="
              settings({
                breakSettings: {
                  ...companionData.breakSettings,
                  enabled: ($event.target as HTMLInputElement).checked,
                },
              })
            "
          />定时休息</label
        >
        <label
          >连续投入
          <input
            :value="companionData.breakSettings.afterMinutes"
            type="number"
            min="1"
            max="480"
            aria-label="连续投入分钟"
            :disabled="pending"
            @change="breakSetting('afterMinutes', $event)"
          />
          分钟</label
        >
        <label
          >休息
          <input
            :value="companionData.breakSettings.durationMinutes"
            type="number"
            min="1"
            max="120"
            aria-label="休息分钟"
            :disabled="pending"
            @change="breakSetting('durationMinutes', $event)"
          />
          分钟</label
        >
        <p class="muted">休息结束后由你选择继续，不自动开始计时。</p>
        <button
          type="button"
          :disabled="pending || !state?.tracking.activities.some((row) => row.status === 'running')"
          @click="startBreak"
        >
          现在休息
        </button>
      </template>
    </div>
  </Modal>
</template>
<style scoped>
.companion-manager {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 68vh;
  overflow: auto;
}
.manager-tabs,
.manager-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.manager-tabs [aria-pressed='true'] {
  color: var(--accent);
  border-bottom: 1px solid currentColor;
}
textarea,
input[type='search'] {
  min-width: 0;
  width: 100%;
  box-sizing: border-box;
}
.manager-actions input[type='search'] {
  flex: 1;
  width: 100px;
}
.companion-manager input[type='number'] {
  width: 55px;
}
.collected-record {
  border-top: 1px solid var(--border);
  padding-top: 8px;
}
.collected-record p {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  margin: 4px 0;
}
.collected-record time {
  color: var(--text-muted);
  font-size: 9px;
}
</style>
