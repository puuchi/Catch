import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import * as display from '../src/display.ts';
import * as timeline from '../src/timeline.ts';
import * as batch from '../src/batch.ts';
import * as history from '../src/history.ts';
const require = createRequire(import.meta.url);
const { reactive, ref, shallowRef, nextTick } = require('vue');
const { parse, compileScript } = require('vue/compiler-sfc');
const ts = require('typescript');
const sample = JSON.parse(
  readFileSync(
    new URL(
      '../../crates/catch-app/tests/fixtures/v3-profile/profile/activity-log.json',
      import.meta.url,
    ),
    'utf8',
  ),
);

function harness(name: string, selectedMatterId: string | null = null) {
  const descriptor = parse(
    readFileSync(new URL(`../src/components/${name}.vue`, import.meta.url), 'utf8'),
  ).descriptor;
  const compiled = compileScript(descriptor, { id: 'batch-test' }).content;
  const code = ts.transpileModule(compiled, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
  }).outputText;
  const ui = reactive({
    selectedMatterId,
    timelineDate: '2026-11-20',
    scroll: {},
    trashFilter: 'all',
    trashFrom: '',
    trashTo: '',
  });
  const calls: { group: string; type: string; payload: any }[] = [];
  const offered: any[] = [],
    notices: string[] = [];
  const failures = new Set<string>();
  const state = shallowRef({
    tracking: structuredClone(sample),
    todos: {
      todos: [
        { id: 'todo-a', text: 'Synthetic todo', deletedAt: '2026-11-20T01:00:00Z', notes: '' },
      ],
    },
  });
  const store = {
    ui,
    state,
    now: ref(Date.parse('2026-11-20T01:05:00Z')),
    busy: ref(0),
    inform: (message: string) => notices.push(message),
    editMatter: () => {},
    editor: () => ({}),
    async dispatch(group: string, type: string, payload: any) {
      calls.push({ group, type, payload });
      if (failures.has(payload.id || payload.sessionId)) throw Error('Synthetic failure');
    },
  };
  const undo = {
    async captureDeletion(group: string, type: string, payload: any) {
      await store.dispatch(group, type, payload);
      return [{ group, id: `deleted-${payload.sessionId}` }];
    },
    offerUndo: (items: any[]) => offered.push(items),
    removeWithUndo: async (group: string, type: string, payload: any) => {
      await store.dispatch(group, type, payload);
    },
  };
  const exports: any = {};
  new Function('require', 'exports', code)((id: string) => {
    if (id === 'vue') return { ...require('vue'), onBeforeUnmount: () => {} };
    const dependencies: Record<string, any> = {
      '../store': store,
      '../display': display,
      '../timeline': timeline,
      '../batch': batch,
      '../history': history,
      '../undo': undo,
      '../scroll': { useScroll: () => () => {} },
      '../keyboard': { escapeRouter: { register: () => () => {} } },
      '../session-editor': { openSessionEditor: async () => {} },
    };
    return dependencies[id] || (id.endsWith('.vue') ? {} : require(id));
  }, exports);
  const component = exports.default.setup({}, { expose: () => {} });
  return { component, store, failures, calls, offered, notices };
}

test('timeline detail selects a cross-midnight session once and clears selection when its scope changes', async () => {
  const h = harness('Timeline', 'matter-d');
  const c = h.component;
  assert.equal(c.groups.value.length, 2);
  assert.equal(c.selectable.value.length, 1);
  c.selecting.value = true;
  c.select(c.selectable.value[0], { shiftKey: false });
  assert.equal(c.selected.value.size, 1);
  await c.deleteSelected();
  assert.equal(h.calls.length, 1);
  assert.equal(h.offered.length, 1);
  assert.equal(h.offered[0].length, 1);
  h.store.ui.timelineDate = '2026-11-19';
  await nextTick();
  assert.equal(c.selected.value.size, 0);
  assert.equal(c.selecting.value, false);
});

test('timeline batch keeps failed records selected and offers one undo containing successes only', async () => {
  const h = harness('Timeline', 'matter-a');
  const c = h.component;
  const entries = c.selectable.value;
  assert.equal(entries.length, 3);
  c.select(entries[0], { shiftKey: false });
  c.select(entries[2], { shiftKey: true });
  assert.equal(c.selected.value.size, 3);
  h.failures.add(entries[1].session.id);
  await c.deleteSelected();
  assert.equal(h.calls.length, 3);
  assert.equal(h.offered.length, 1);
  assert.equal(h.offered[0].length, 2);
  assert.deepEqual([...c.selected.value], [c.selectionKey(entries[1])]);
  assert.match(h.notices[0], /已删除 2 次投入，1 次失败/);
});

test('trash restores mixed types separately, reports partial failure, and clears selection on filter changes', async () => {
  const h = harness('Trash');
  const c = h.component;
  const mixed = c.rows.value;
  assert.equal(mixed.length, 2);
  assert.match(c.counts(mixed), /待办 1 条、事项 1 条、单次记录 0 条/);
  c.batchPending.value = [...mixed];
  h.failures.add('todo-a');
  await c.batchAction(false);
  assert.deepEqual(
    new Set(h.calls.map((call) => call.type)),
    new Set(['restore', 'restore-trash']),
  );
  assert.deepEqual([...c.selected.value], ['todos:todo-a']);
  assert.match(h.notices[0], /已恢复 1 条，1 条失败/);
  c.selecting.value = true;
  h.store.ui.trashFilter = 'matter';
  await nextTick();
  assert.equal(c.selected.value.size, 0);
  assert.equal(c.selecting.value, false);
});

test('trash permanent deletion runs only its reviewed snapshot and uses correct commands for each type', async () => {
  const h = harness('Trash');
  const c = h.component;
  await c.batchAction(true);
  assert.equal(h.calls.length, 0);
  c.batchPending.value = [...c.rows.value];
  await c.batchAction(true);
  assert.deepEqual(new Set(h.calls.map((call) => call.type)), new Set(['delete', 'delete-trash']));
  assert.match(h.notices[0], /已永久删除 2 条，0 条失败/);
  assert.equal(c.batchPending.value, null);
});

test('external removal clears invisible timeline selection without reporting a successful empty batch', async () => {
  const h = harness('Timeline', 'matter-a');
  const c = h.component;
  const entry = c.selectable.value[0];
  c.select(entry, { shiftKey: false });
  const next = structuredClone(h.store.state.value);
  const matter = next.tracking.activities.find((item: any) => item.id === 'matter-a');
  matter.sessions = matter.sessions.filter((item: any) => item.id !== entry.session.id);
  h.store.state.value = next;
  assert.equal(c.selected.value.size, 0);
  assert.match(h.notices[0], /1 条已选投入已变化/);
  await c.deleteSelected();
  assert.equal(h.calls.length, 0);
  assert.equal(h.notices.length, 1);
});

test('external trash removal clears selection and a previously reviewed batch reports stale targets as failures', async () => {
  const h = harness('Trash');
  const c = h.component;
  const todo = c.rows.value.find((row: any) => row.group === 'todos');
  c.select(todo, { shiftKey: false });
  c.batchPending.value = [todo];
  h.store.state.value = { ...h.store.state.value, todos: { todos: [] } };
  assert.equal(c.selected.value.size, 0);
  assert.match(h.notices[0], /1 条已选记录已变化/);
  await c.batchAction(true);
  assert.equal(h.calls.length, 0);
  assert.match(h.notices[1], /已永久删除 0 条，1 条失败.*记录已变化/);
  assert.equal(c.selected.value.size, 0);
});
