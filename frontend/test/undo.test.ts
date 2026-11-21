import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { runBatch } from '../src/batch.ts';
const require = createRequire(import.meta.url);
const { ref } = require('vue'),
  ts = require('typescript');
const source = ts.transpileModule(
  readFileSync(new URL('../src/undo.ts', import.meta.url), 'utf8'),
  {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  },
).outputText;
function harness() {
  const state = ref({ tracking: { trash: [{ id: 'old' }] }, todos: { todos: [] } });
  const calls: string[] = [],
    failures = new Set<string>();
  const timers: (() => void)[] = [];
  const exports: Record<string, any> = {};
  const store = {
    state,
    async dispatch(group: string, type: string, payload: { id: string }) {
      calls.push(`${group}:${type}:${payload.id}`);
      if (failures.has(payload.id)) throw Error('磁盘写入失败');
      if (type === 'remove') state.value.tracking.trash.push({ id: payload.id });
      if (type === 'restore-trash')
        state.value.tracking.trash = state.value.tracking.trash.filter(
          (item: { id: string }) => item.id !== payload.id,
        );
      return state.value;
    },
  };
  new Function('require', 'exports', 'setTimeout', source)(
    (id: string) => {
      if (id === 'vue') return { ref };
      if (id === './store') return store;
      if (id === './batch') return { runBatch };
      throw Error(id);
    },
    exports,
    (callback: () => void) => {
      timers.push(callback);
    },
  );
  return { ...exports, state, calls, failures, timers };
}
test('consecutive deletions undo their own exact records and retain unrelated trash', async () => {
  const h = harness();
  await h.removeWithUndo('tracking', 'remove', { id: 'a' });
  await h.removeWithUndo('tracking', 'remove', { id: 'b' });
  assert.deepEqual(
    h.undoBatches.value.map((batch: any) => batch.items),
    [[{ group: 'tracking', id: 'a' }], [{ group: 'tracking', id: 'b' }]],
  );
  await h.undoDeletion(1);
  assert.deepEqual(
    h.state.value.tracking.trash.map((item: any) => item.id),
    ['old', 'b'],
  );
  const count = h.calls.length;
  await h.undoDeletion(1);
  assert.equal(h.calls.length, count);
  await h.undoDeletion(2);
  assert.deepEqual(
    h.state.value.tracking.trash.map((item: any) => item.id),
    ['old'],
  );
});
test('failed deletion offers no undo; partial restore retains exact failures for retry', async () => {
  const h = harness();
  h.failures.add('a');
  await assert.rejects(h.removeWithUndo('tracking', 'remove', { id: 'a' }));
  assert.equal(h.undoBatches.value.length, 0);
  h.state.value.tracking.trash.push({ id: 'a' }, { id: 'b' });
  h.offerUndo([
    { group: 'tracking', id: 'a' },
    { group: 'tracking', id: 'b' },
  ]);
  await h.undoDeletion(1);
  assert.deepEqual(h.undoBatches.value[0].items, [{ group: 'tracking', id: 'a' }]);
  assert.match(h.undoBatches.value[0].error, /1 条未恢复/);
  h.failures.clear();
  await h.undoDeletion(1);
  assert.equal(h.undoBatches.value.length, 0);
});
test('stale restore target reports a conflict rather than restoring other deleted data', async () => {
  const h = harness();
  h.offerUndo([{ group: 'tracking', id: 'gone' }]);
  await h.undoDeletion(1);
  assert.equal(h.calls.length, 0);
  assert.match(h.undoBatches.value[0].error, /已恢复或移除/);
  assert.deepEqual(
    h.state.value.tracking.trash.map((item: any) => item.id),
    ['old'],
  );
});
