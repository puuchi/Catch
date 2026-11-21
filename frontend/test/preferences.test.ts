import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';

const require = createRequire(import.meta.url);
const ts = require('typescript');
const source = ts.transpileModule(
  readFileSync(new URL('../src/store.ts', import.meta.url), 'utf8'),
  { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } },
).outputText;

function harness(
  save: (value: { transparency: number; pinned: boolean; uiScale: number }) => Promise<void>,
  bootPreferences: Record<string, unknown> = { transparency: 45, pinned: false },
) {
  let collapsed = 0;
  const exports: any = {};
  const host = {
    preferences: (
      _generation: number,
      value: { transparency: number; pinned: boolean; uiScale: number },
    ) => save(value),
    boot: async () => ({
      generation: 1,
      preferences: bootPreferences,
      state: {
        tracking: { activities: [], revision: 0 },
        todos: { revision: 0 },
        growth: { revision: 0 },
        recurrences: { revision: 0 },
      },
      ui: {},
      growth: {},
      now: 0,
      isolated: true,
    }),
    on: async () => () => {},
    collapse: async () => {
      collapsed++;
    },
    stash: async () => {},
  };
  new Function('require', 'exports', source)((id: string) => {
    if (id === './bridge') return { host };
    if (id === './display') return { day: () => '2026-11-20', foreground: () => undefined };
    if (id === './ui-scale') return require('../src/ui-scale.ts');
    if (id === './resource-links') return require('../src/resource-links.ts');
    if (id === './companion-state') return { flushCompanionDraft: async () => {} };
    return require(id);
  }, exports);
  return { store: exports, collapsed: () => collapsed };
}

test('window pin controls share state, persist opaque preferences, and reject duplicate toggles', async () => {
  let release!: () => void;
  const writes: unknown[] = [];
  const h = harness(async (value) => {
    writes.push(value);
    await new Promise<void>((resolve) => {
      release = resolve;
    });
  });
  assert.equal(h.store.preferences.transparency, 0);
  const pending = h.store.togglePinned();
  assert.equal(h.store.preferences.pinned, false);
  assert.equal(h.store.savingPreferences.value, true);
  await h.store.togglePinned();
  assert.deepEqual(writes, [{ transparency: 0, pinned: false, uiScale: 115 }]);
  release();
  await pending;
  assert.equal(h.store.savingPreferences.value, false);
  assert.equal(h.store.preferences.pinned, false);
});

test('scale waits for persistence, prevents concurrent pin/collapse, and keeps other preferences', async () => {
  let release!: () => void;
  const writes: unknown[] = [];
  const h = harness(async (value) => {
    writes.push(value);
    await new Promise<void>((resolve) => {
      release = resolve;
    });
  });
  const pending = h.store.setUiScale(130);
  assert.equal(h.store.preferences.uiScale, 115);
  assert.equal(h.store.savingPreferences.value, true);
  await h.store.togglePinned();
  await h.store.setUiScale(150);
  await h.store.collapse();
  assert.equal(h.collapsed(), 0);
  assert.deepEqual(writes, [{ transparency: 0, pinned: true, uiScale: 130 }]);
  release();
  await pending;
  assert.equal(h.store.preferences.uiScale, 130);
  assert.equal(h.store.preferences.pinned, true);
  assert.equal(h.store.savingPreferences.value, false);
});

test('failed and invalid scale changes retain the last saved scale', async () => {
  let writes = 0;
  const h = harness(async () => {
    writes++;
    throw Error('模拟缩放保存失败');
  });
  await h.store.setUiScale(150);
  assert.equal(h.store.preferences.uiScale, 115);
  assert.equal(h.store.savingPreferences.value, false);
  assert.match(h.store.message.value, /模拟缩放保存失败/);
  for (const value of [0, 114, 116, 200, NaN, Infinity]) await h.store.setUiScale(value);
  assert.equal(writes, 1);
  assert.equal(h.store.preferences.uiScale, 115);
});

test('boot restores saved scale, defaults missing old fields, and rejects malformed values', async () => {
  for (const uiScale of [undefined, 100, 115, 130, 150]) {
    const h = harness(async () => {}, { transparency: 45, pinned: false, uiScale });
    await h.store.initialize();
    assert.equal(h.store.preferences.uiScale, uiScale ?? 115);
    assert.equal(h.store.preferences.transparency, 0);
    assert.equal(h.store.preferences.pinned, false);
  }
  for (const uiScale of [null, '130', 114, 0]) {
    const h = harness(async () => {}, { transparency: 0, pinned: false, uiScale });
    await assert.rejects(h.store.initialize(), /界面大小/);
  }
});

test('failed preference writes restore both pin controls and prevent collapse', async () => {
  const h = harness(async () => {
    throw Error('模拟保存失败');
  });
  await h.store.togglePinned();
  assert.equal(h.store.preferences.pinned, true);
  assert.equal(h.store.savingPreferences.value, false);
  assert.match(h.store.message.value, /模拟保存失败/);
  await h.store.collapse();
  assert.equal(h.collapsed(), 0);
  assert.match(h.store.message.value, /模拟保存失败/);
});
