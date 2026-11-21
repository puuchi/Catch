import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import * as display from '../src/display.ts';
import type { Matter } from '../src/models.ts';
const require = createRequire(import.meta.url);
const { reactive, ref, shallowRef } = require('vue');
const ts = require('typescript');
const { parse, compileScript } = require('vue/compiler-sfc');
const sample = JSON.parse(
  readFileSync(
    new URL(
      '../../crates/catch-app/tests/fixtures/v3-profile/profile/activity-log.json',
      import.meta.url,
    ),
    'utf8',
  ),
).activities as Matter[];
const now = Date.parse('2026-11-20T01:05:00Z');

test('all matters remain available across dates, use IDs for same names, and sort by actual investment rather than edits', () => {
  const original = JSON.stringify(sample);
  const rows = display.allMatters(sample, now);
  assert.deepEqual(
    rows.map((row) => row.matter.id),
    ['matter-running', 'matter-a', 'matter-b', 'matter-d'],
  );
  assert.equal(
    rows.reduce((sum, row) => sum + row.duration, 0),
    59 * 60_000,
  );
  assert.equal(
    rows.find((row) => row.matter.id === 'matter-a')?.progress,
    'Completed synthetic review',
  );
  assert.deepEqual(
    display.allMatters(sample, now, 'all', '  SYNTHETIC INDEPENDENT  ').map((row) => row.matter.id),
    ['matter-b', 'matter-d'],
  );
  assert.equal(display.allMatters(sample, now, 'completed').length, 3);
  assert.equal(display.allMatters(sample, now, 'unfinished').length, 1);
  assert.deepEqual(display.allMatters(sample, now, 'all', 'not present'), []);
  const edited = sample.map((m) =>
    m.id === 'matter-d' ? { ...m, updatedAt: '2026-12-20T01:00:00Z' } : m,
  );
  assert.deepEqual(
    display.allMatters(edited, now).map((row) => row.matter.id),
    rows.map((row) => row.matter.id),
  );
  assert.equal(JSON.stringify(sample), original);
});

test('continue commands preserve original identity and do not modify a completed todo', () => {
  const completed = sample.find((m) => m.id === 'matter-a')!;
  assert.deepEqual(display.continueMatter(completed), {
    type: 'update-matter',
    payload: { id: 'matter-a', name: completed.name, status: 'running' },
  });
  assert.deepEqual(display.continueMatter({ ...completed, status: 'paused' }), {
    type: 'resume',
    payload: { id: 'matter-a' },
  });
  assert.equal(display.continueMatter({ ...completed, status: 'running' }), null);
});

function harness() {
  const descriptor = parse(
    readFileSync(new URL('../src/components/Current.vue', import.meta.url), 'utf8'),
  ).descriptor;
  const compiled = compileScript(descriptor, { id: 'current-test' }).content;
  const code = ts.transpileModule(compiled, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const activities = structuredClone(sample);
  const current = activities.find((m) => m.id === 'matter-running')!;
  const ui = reactive({
    foregroundId: current.id,
    foregroundClosed: false,
    progressDrafts: { [current.sessions[0].id]: 'Unsaved current draft' },
  });
  const calls: { type: string; payload: Record<string, unknown> }[] = [];
  const errors: unknown[] = [];
  let fail = false;
  let wait: Promise<void> | undefined;
  const store = {
    ui,
    busy: ref(0),
    now: ref(now),
    state: shallowRef({ tracking: { activities } }),
    flushUi: async () => {},
    inform: (error: unknown) => errors.push(error),
    async dispatch(_group: string, type: string, payload: Record<string, unknown>) {
      calls.push({ type, payload });
      if (wait) await wait;
      if (fail) throw Error('模拟保存失败');
      if (type === 'set-progress') current.sessions[0].progress = String(payload.progress);
    },
  };
  const exports: any = {};
  new Function('require', 'exports', code)((id: string) => {
    if (id === '../store') return store;
    if (id === '../display') return display;
    if (id === '../scroll') return { useScroll: () => () => {} };
    if (id.endsWith('.vue')) return {};
    return require(id);
  }, exports);
  return {
    component: exports.default.setup({}, { expose: () => {} }),
    store,
    calls,
    errors,
    fail: () => {
      fail = true;
    },
    wait: (value: Promise<void>) => {
      wait = value;
    },
  };
}

test('reopening saves the current draft first, uses original target ID and rejects concurrent actions', async () => {
  const h = harness();
  let release!: () => void;
  h.wait(
    new Promise<void>((resolve) => {
      release = resolve;
    }),
  );
  h.component.allOpen.value = true;
  const first = h.component.activateMatter('matter-a');
  await h.component.activateMatter('matter-a');
  assert.equal(h.calls.length, 1);
  assert.equal(h.calls[0].type, 'set-progress');
  release();
  await first;
  assert.deepEqual(
    h.calls.map((c) => c.type),
    ['set-progress', 'update-matter'],
  );
  assert.equal(h.calls[1].payload.id, 'matter-a');
  assert.equal(h.component.allOpen.value, false);
});

test('draft save failure keeps the list and draft and prevents switching or reopening', async () => {
  const h = harness();
  h.component.allOpen.value = true;
  h.fail();
  await h.component.activateMatter('matter-a');
  assert.deepEqual(
    h.calls.map((c) => c.type),
    ['set-progress'],
  );
  assert.equal(h.component.allOpen.value, true);
  assert.equal(h.store.ui.progressDrafts['matter-running:0'], 'Unsaved current draft');
  assert.equal(h.errors.length, 1);
});
