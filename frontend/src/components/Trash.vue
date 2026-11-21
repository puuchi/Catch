<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import Icon from './Icon.vue';
import Modal from './Modal.vue';
import HistoryFilters from './HistoryFilters.vue';
import HistoryEntry from './HistoryEntry.vue';
import BatchToolbar from './BatchToolbar.vue';
import { runBatch, toggleSelection } from '../batch';
import { escapeRouter } from '../keyboard';
import { busy, dispatch, inform, now, state, ui } from '../store';
import { human, duration } from '../display';
import { inDateRange } from '../history';
import { useScroll } from '../scroll';
const scroll = ref<HTMLElement>();
const from = computed({
  get: () => ui.trashFrom || '',
  set: (value) => {
    ui.trashFrom = value;
  },
});
const to = computed({
  get: () => ui.trashTo || '',
  set: (value) => {
    ui.trashTo = value;
  },
});
const saving = ref(false);
const locked = computed(() => saving.value || !!busy.value);
const saveScroll = useScroll(scroll, () => `trash:${ui.trashFilter}:${from.value}:${to.value}`);
const pending = ref<{ group: 'todos' | 'tracking'; id: string; name: string } | null>(null);
const rows = computed(() =>
  [
    ...(state.value?.todos.todos.filter((t) => t.deletedAt) || []).map((todo) => ({
      id: todo.id,
      group: 'todos' as const,
      kind: 'todo' as const,
      title: todo.text,
      deletedAt: todo.deletedAt!,
      note: todo.notes,
      detail: '',
    })),
    ...(state.value?.tracking.trash || []).map((entry) => ({
      id: entry.id,
      group: 'tracking' as const,
      kind: entry.kind,
      title: entry.activity.name,
      deletedAt: entry.deletedAt,
      note: entry.session?.progress || '',
      detail:
        entry.kind === 'matter'
          ? `${entry.activity.sessions.length} 次投入 · ${human(duration(entry.activity, now.value))}`
          : human(duration(entry.session || entry.activity, now.value)),
    })),
  ]
    .filter(
      (row) =>
        (ui.trashFilter === 'all' || ui.trashFilter === row.kind) &&
        inDateRange(row.deletedAt, from.value, to.value),
    )
    .sort((a, b) => b.deletedAt.localeCompare(a.deletedAt)),
);
type Row = (typeof rows.value)[number];
const selecting = ref(false);
const selected = ref(new Set<string>());
const anchor = ref<string | null>(null);
const batchPending = ref<Row[] | null>(null);
const permanentPending = ref(false);
const batchWorking = ref(false);
const rowKey = (row: Row) => `${row.group}:${row.id}`;
const chosen = computed(() => rows.value.filter((row) => selected.value.has(rowKey(row))));
function pruneSelection() {
  const visible = new Set(rows.value.map(rowKey));
  const removed = [...selected.value].filter((id) => !visible.has(id));
  if (!removed.length) return;
  selected.value = new Set([...selected.value].filter((id) => visible.has(id)));
  if (anchor.value && !visible.has(anchor.value)) anchor.value = null;
  inform(`${removed.length} 条已选记录已变化或不在当前范围，已移出选择，请核对。`, 0);
}
watch(
  () => [JSON.stringify([ui.trashFilter, from.value, to.value]), rows.value.map(rowKey).join('\n')],
  (current, previous) => {
    if (current[0] === previous[0] && !batchWorking.value) pruneSelection();
  },
  { flush: 'sync' },
);
const counts = (items: Row[]) =>
  [
    ['todo', '待办'],
    ['matter', '事项'],
    ['session', '单次记录'],
  ]
    .map(([kind, label]) => `${label} ${items.filter((row) => row.kind === kind).length} 条`)
    .join('、');
function clearSelection(exit = false) {
  selected.value = new Set();
  anchor.value = null;
  if (exit) selecting.value = false;
}
function select(row: Row, event: MouseEvent) {
  if (locked.value) return;
  const next = toggleSelection(
    rows.value.map(rowKey),
    selected.value,
    rowKey(row),
    anchor.value,
    event.shiftKey,
  );
  selected.value = next.selected;
  anchor.value = next.anchor;
  const checkbox = event.currentTarget as HTMLInputElement | null;
  if (checkbox) checkbox.checked = selected.value.has(rowKey(row));
}
watch(
  () => [ui.trashFilter, from.value, to.value],
  () => clearSelection(true),
);
onBeforeUnmount(
  escapeRouter.register({
    active: () => selecting.value && !locked.value,
    close: () => clearSelection(true),
    priority: 15,
  }),
);
async function batchAction(permanent: boolean) {
  if (locked.value) return;
  const items = batchPending.value || [];
  if (!items.length) return;
  saving.value = true;
  batchWorking.value = true;
  try {
    const result = await runBatch(items, async (row) => {
      if (!rows.value.some((current) => rowKey(current) === rowKey(row)))
        throw Error('记录已变化或不在当前范围，请核对');
      await dispatch(
        row.group,
        row.group === 'todos'
          ? permanent
            ? 'delete'
            : 'restore'
          : permanent
            ? 'delete-trash'
            : 'restore-trash',
        { id: row.id },
      );
    });
    batchPending.value = null;
    const visible = new Set(rows.value.map(rowKey));
    selected.value = new Set(
      result.failed.map(({ item }) => rowKey(item)).filter((id) => visible.has(id)),
    );
    inform(
      `已${permanent ? '永久删除' : '恢复'} ${result.succeeded.length} 条，${result.failed.length} 条失败` +
        (result.failed.length
          ? `：${result.failed.map(({ item, error }) => `${item.title}：${error}`).join('；')}`
          : ''),
      result.failed.length ? 0 : 3000,
    );
  } finally {
    batchWorking.value = false;
    saving.value = false;
  }
}
async function action(group: 'todos' | 'tracking', type: string, id: string) {
  if (locked.value) return;
  saving.value = true;
  try {
    await dispatch(group, type, { id });
    pending.value = null;
  } catch (error) {
    inform(error, type === 'restore' || type === 'restore-trash' ? 2000 : 0);
  } finally {
    saving.value = false;
  }
}
</script>
<template>
  <section class="module-page recycle-page" aria-label="回收站">
    <header class="archive-heading">
      <button
        class="icon-button"
        aria-label="返回"
        v-tooltip="'返回'"
        @click="ui.page = ui.previousPage"
      >
        <Icon name="back" /></button
      ><strong>回收站</strong>
      <span id="trash-filter-tools" class="history-heading-tools" />
    </header>
    <HistoryFilters
      v-model:from="from"
      v-model:to="to"
      v-model:kind="ui.trashFilter"
      types
      :count="rows.length"
      target="#trash-filter-tools"
      date-label="删除日期"
    />
    <BatchToolbar
      :active="selecting"
      :total="rows.length"
      :selected="selected.size"
      scope="当前筛选"
      :locked="locked"
      @start="selecting = true"
      @cancel="clearSelection(true)"
      @clear="clearSelection()"
      @all="selected = new Set(rows.map(rowKey))"
    >
      <button
        :disabled="locked || !chosen.length"
        @click="
          permanentPending = false;
          batchPending = [...chosen];
        "
      >
        恢复所选
      </button>
      <button
        :disabled="locked || !chosen.length"
        @click="
          permanentPending = true;
          batchPending = [...chosen];
        "
      >
        永久删除所选
      </button>
    </BatchToolbar>
    <div ref="scroll" class="recycle-list" @scroll="saveScroll">
      <div
        v-for="row in rows"
        :key="`${row.group}:${row.id}`"
        class="batch-trash-row"
        :data-search-trash-id="row.id"
        :class="{ selecting }"
      >
        <input
          v-if="selecting"
          type="checkbox"
          :checked="selected.has(rowKey(row))"
          :aria-label="`选择：${row.title}`"
          :disabled="locked"
          @click="select(row, $event)"
        />
        <HistoryEntry
          :kind="row.kind"
          :title="row.title"
          :date="row.deletedAt"
          date-label="删除日期"
          :note="row.note"
          :detail="row.detail"
          :locked="locked"
          removable
          @restore="action(row.group, row.group === 'todos' ? 'restore' : 'restore-trash', row.id)"
          @remove="pending = { group: row.group, id: row.id, name: row.title }"
        />
      </div>
      <p v-if="!rows.length" class="empty-state">
        {{ from || to || ui.trashFilter !== 'all' ? '没有符合筛选的记录。' : '回收站是空的。' }}
      </p>
    </div>
    <Modal v-if="pending" title="永久删除？" @close="!locked && (pending = null)">
      <div class="editor-body">
        <p class="confirm-name">{{ pending.name }}</p>
        <p class="muted small">删除后无法恢复。</p>
      </div>
      <footer class="editor-buttons">
        <button :disabled="locked" @click="pending = null">取消</button>
        <button
          class="danger-button"
          :disabled="locked"
          @click="
            action(pending.group, pending.group === 'todos' ? 'delete' : 'delete-trash', pending.id)
          "
        >
          永久删除
        </button>
      </footer>
    </Modal>
    <Modal
      v-if="batchPending"
      :title="permanentPending ? '永久删除所选记录？' : '恢复所选记录？'"
      @close="!locked && (batchPending = null)"
    >
      <div class="editor-body">
        <p>共 {{ batchPending.length }} 条：{{ counts(batchPending) }}。</p>
        <p v-if="permanentPending" class="muted small">永久删除后无法恢复，也无法撤销。</p>
      </div>
      <footer class="editor-buttons">
        <button :disabled="locked" @click="batchPending = null">取消</button>
        <button
          :class="{ 'danger-button': permanentPending }"
          :disabled="locked"
          @click="batchAction(permanentPending)"
        >
          {{ permanentPending ? '永久删除' : '恢复' }} {{ batchPending.length }} 条
        </button>
      </footer>
    </Modal>
  </section>
</template>
<style scoped>
.batch-trash-row.selecting {
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  align-items: start;
}
.batch-trash-row > input {
  margin: 12px 2px 0 0;
  accent-color: var(--accent);
}
</style>
