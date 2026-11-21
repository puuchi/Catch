import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import * as display from '../src/display.ts';
import type { Matter } from '../src/models.ts';
const require = createRequire(import.meta.url);
const { reactive, ref, shallowRef } = require('vue');
const { parse, compileScript } = require('vue/compiler-sfc');
const ts = require('typescript');
const source = ts.transpileModule(
  compileScript(
    parse(readFileSync(new URL('../src/components/Current.vue', import.meta.url), 'utf8'))
      .descriptor,
    { id: 'context-test' },
  ).content,
  {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  },
).outputText;
const fixture = JSON.parse(
  readFileSync(
    new URL(
      '../../crates/catch-app/tests/fixtures/v3-profile/profile/activity-log.json',
      import.meta.url,
    ),
    'utf8',
  ),
);

function harness() {
  const tracking = structuredClone(fixture);
  tracking.version = 3;
  for (const matter of tracking.activities)
    matter.currentWork = matter.sessions.at(-1)?.progress || '';
  const current = tracking.activities.find((matter: Matter) => matter.id === 'matter-running');
  const ui = reactive({
    foregroundId: current.id,
    foregroundClosed: false,
    scroll: {},
    progressDrafts: { [current.sessions[0].id]: 'Stale legacy context' },
    currentWorkDrafts: { [current.id]: 'Unsaved context A' } as Record<string, string>,
    activityName: '',
  });
  const calls: { group: string; type: string; payload: Record<string, any> }[] = [];
  const errors: unknown[] = [];
  let failing = '';
  let waiting: Promise<void> | undefined;
  const state = shallowRef({ tracking, todos: { todos: [] } });
  const store = {
    ui,
    state,
    busy: ref(0),
    now: ref(Date.parse('2026-11-20T01:05:00Z')),
    inform: (error: unknown) => errors.push(error),
    flushUi: async () => {},
    async dispatch(group: string, type: string, payload: Record<string, any>) {
      calls.push({ group, type, payload });
      if (waiting) await waiting;
      if (type === failing) throw Error('Synthetic context save failure');
      const next = structuredClone(state.value);
      const target = next.tracking.activities.find(
        (matter: Matter) => matter.id === (payload.activityId || payload.id),
      );
      if (type === 'set-current-work') target.currentWork = payload.content;
      if (type === 'set-progress')
        target.sessions.find((session: any) => session.id === payload.sessionId).progress =
          payload.progress;
      if (type === 'next-session') {
        target.sessions.at(-1).progress = payload.progress;
        target.sessions.push({ ...target.sessions.at(-1), id: 'new-session', progress: '' });
        target.currentWork = '';
      }
      if (type === 'pause')
        next.tracking.activities.find((matter: Matter) => matter.status === 'running').status =
          'paused';
      if (type === 'resume' || type === 'update-matter') {
        for (const matter of next.tracking.activities)
          if (matter.status === 'running') matter.status = 'paused';
        target.status = 'running';
        target.sessions.push({ ...target.sessions.at(-1), id: 'resumed-session', progress: '' });
      }
      if (type === 'finish') target.status = 'completed';
      state.value = next;
      return next;
    },
  };
  const exports: any = {};
  new Function('require', 'exports', source)((id: string) => {
    if (id === '../store') return store;
    if (id === '../display') return display;
    if (id === '../scroll') return { useScroll: () => () => {} };
    return id.endsWith('.vue') ? {} : require(id);
  }, exports);
  return {
    component: exports.default.setup({}, { expose: () => {} }),
    store,
    calls,
    errors,
    fail: (type: string) => {
      failing = type;
    },
    wait: (promise: Promise<void>) => {
      waiting = promise;
    },
  };
}

test('starting preserves a newer activity name typed while the start request is in flight', async () => {
  const h = harness(),
    c = h.component;
  await c.persistProgress();
  let release!: () => void;
  h.wait(
    new Promise<void>((resolve) => {
      release = resolve;
    }),
  );
  h.store.ui.activityName = 'A sent to the host';
  const starting = c.start();
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(h.calls.at(-1)?.payload.name, 'A sent to the host');
  h.store.ui.activityName = 'B typed during save';
  release();
  await starting;
  assert.equal(h.store.ui.activityName, 'B typed during save');
});

test('pausing saves only context; resumed work shows the same scoped text and a fresh empty outcome', async () => {
  const h = harness(),
    c = h.component;
  assert.equal(c.progress.value, 'Unsaved context A');
  await c.action('pause');
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work', 'pause'],
  );
  const paused = h.store.state.value.tracking.activities.find(
    (matter: Matter) => matter.id === 'matter-running',
  );
  assert.equal(paused.currentWork, 'Unsaved context A');
  assert.equal(paused.sessions[0].progress, 'Synthetic saved progress before checkpoint');
  await c.action('resume', { id: paused.id });
  assert.equal(c.progress.value, 'Unsaved context A');
  assert.equal(c.lastSession.value.progress, '');
  assert.equal(
    h.calls.some((call) => call.type === 'set-progress'),
    false,
  );
});

test('explicit empty survives save; a failed save blocks switching and retains the draft', async () => {
  const h = harness(),
    c = h.component;
  c.progress.value = '';
  h.fail('set-current-work');
  await c.activateMatter('matter-a');
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work'],
  );
  assert.equal(h.store.ui.currentWorkDrafts['matter-running'], '');
  assert.equal(c.progress.value, '');
  h.fail('');
  await c.saveProgress();
  assert.equal(c.progress.value, '');
  assert.equal(
    h.store.state.value.tracking.activities.find((matter: Matter) => matter.id === 'matter-running')
      .currentWork,
    '',
  );
});

test('switching A and B saves the source and displays only the target context', async () => {
  const h = harness(),
    c = h.component;
  h.store.ui.currentWorkDrafts['matter-b'] = 'Unsaved context B';
  await c.activateMatter('matter-b');
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work', 'update-matter'],
  );
  assert.equal(c.progress.value, 'Unsaved context B');
  await c.activateMatter('matter-running');
  assert.equal(c.progress.value, 'Unsaved context A');
  assert.equal(
    h.store.state.value.tracking.activities.find((matter: Matter) => matter.id === 'matter-b')
      .currentWork,
    'Unsaved context B',
  );
});

test('next step records one explicit outcome and clears context; double-click detail cannot create a second step', async () => {
  const h = harness(),
    c = h.component;
  await c.saveProgress(true, 1);
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work', 'next-session'],
  );
  assert.equal(h.calls[1].payload.progress, 'Unsaved context A');
  assert.equal(c.progress.value, '');
  assert.equal(c.lastSession.value.progress, '');
  await c.saveProgress(true, 2);
  assert.equal(h.calls.length, 2);
});

test('ending a matter does not submit inherited context or stale legacy drafts as outcomes', async () => {
  const h = harness(),
    c = h.component;
  await c.finish(c.current.value, false);
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work', 'finish'],
  );
  assert.equal(Object.hasOwn(h.calls[1].payload, 'progress'), false);
  assert.equal(Object.hasOwn(h.calls[1].payload, 'sessionId'), false);
  assert.equal(c.lastSession.value.progress, 'Synthetic saved progress before checkpoint');
});

test('only the explicit record action writes the current text into its session outcome', async () => {
  const h = harness(),
    c = h.component;
  await c.recordProgress();
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-current-work', 'set-progress'],
  );
  assert.equal(c.lastSession.value.progress, 'Unsaved context A');
  assert.equal(c.current.value.currentWork, 'Unsaved context A');
});

test('next-step failure keeps saved context available and context persistence never removes a newer draft', async () => {
  const h = harness(),
    c = h.component;
  h.fail('next-session');
  await c.saveProgress(true, 1);
  assert.equal(c.progress.value, 'Unsaved context A');
  assert.equal(c.lastSession.value.progress, 'Synthetic saved progress before checkpoint');
  assert.equal(h.errors.length, 1);
  h.fail('');
  c.progress.value = 'Earlier draft';
  let release!: () => void;
  h.wait(
    new Promise<void>((resolve) => {
      release = resolve;
    }),
  );
  const saving = c.saveProgress();
  c.progress.value = 'Newer draft';
  release();
  await saving;
  assert.equal(h.store.ui.currentWorkDrafts['matter-running'], 'Newer draft');
  assert.equal(c.progress.value, 'Newer draft');
});
