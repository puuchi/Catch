import { test } from 'node:test';
import assert from 'node:assert/strict';
import { runBatch, toggleSelection } from '../src/batch.ts';
test('selection uses unique visible identities, shift range and drops hidden selections', () => {
  const selected = toggleSelection(
    ['a', 'b', 'b', 'c', 'd'],
    new Set(['hidden']),
    'b',
    null,
    false,
  );
  assert.deepEqual([...selected.selected], ['b']);
  const range = toggleSelection(
    ['a', 'b', 'b', 'c', 'd'],
    selected.selected,
    'd',
    selected.anchor,
    true,
  );
  assert.deepEqual([...range.selected], ['b', 'c', 'd']);
  const toggled = toggleSelection(['a', 'b', 'c', 'd'], range.selected, 'c', 'd', false);
  assert.deepEqual([...toggled.selected], ['b', 'd']);
});
test('batch reports each failed item and waits for each authoritative operation', async () => {
  const observed: string[] = [];
  const result = await runBatch(['a', 'b', 'c'], async (item) => {
    observed.push(`start ${item}`);
    await Promise.resolve();
    if (item === 'b') throw Error('保存失败');
    observed.push(`saved ${item}`);
  });
  assert.deepEqual(result.succeeded, ['a', 'c']);
  assert.deepEqual(result.failed, [{ item: 'b', error: '保存失败' }]);
  assert.deepEqual(observed, ['start a', 'saved a', 'start b', 'start c', 'saved c']);
});
