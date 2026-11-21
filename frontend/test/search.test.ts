import assert from 'node:assert/strict';
import test from 'node:test';
import { searchLocal, searchRecords } from '../src/search.ts';
import type { Snapshot, Todo, Matter } from '../src/models.ts';
const todo = (id: string, extra = {}) =>
  ({ id, text: 'Same name', notes: 'Hidden NOTE', done: false, ...extra }) as Todo;
const matter = (id: string) =>
  ({
    id,
    name: 'Same name',
    sessions: [{ id: `s-${id}`, startTime: '2020-01-01T10:00:00Z', progress: 'Historical NOTE' }],
  }) as Matter;
const snapshot = {
  todos: {
    todos: [todo('a'), todo('done', { done: true }), todo('deleted', { deletedAt: '2026-01-01' })],
    archive: [todo('archived'), todo('done', { done: true })],
  },
  tracking: {
    activities: [matter('m1'), matter('m2')],
    trash: [{ id: 'trash-m', kind: 'matter', activity: matter('deleted-m') }],
  },
} as Snapshot;
test('list scopes search notes, completed and archived rows without leaking trash or other entities', () => {
  assert.deepEqual(
    searchLocal(snapshot, ' note ', 'todos').map((x) => x.id),
    ['a', 'done'],
  );
  assert.deepEqual(
    searchLocal(snapshot, 'note', 'archive').map((x) => x.id),
    ['archived', 'done'],
  );
  assert.deepEqual(searchLocal(snapshot, '', 'todos'), []);
  assert.equal(searchLocal(snapshot, 'missing', 'matters').length, 0);
});
test('history search is cross-date, has exact session targets and preserves duplicate-name identities', () => {
  const results = searchLocal(snapshot, 'NOTE', 'matters');
  assert.deepEqual(
    results.map((x) => [x.matterId, x.sessionId, x.date]),
    [
      ['m1', 's-m1', '2020-01-01'],
      ['m2', 's-m2', '2020-01-01'],
    ],
  );
  assert.equal(new Set(results.map((x) => x.key)).size, 2);
  assert.equal(searchLocal(snapshot, 'NOTE', 'matterNames').length, 0);
  assert.equal(searchLocal(snapshot, 'Same', 'matterNames').length, 2);
});
test('deleted data requires an explicit trash scope or inclusion choice', () => {
  assert.deepEqual(
    searchLocal(snapshot, 'note', 'todos', true).map((x) => x.source),
    ['todo', 'todo', 'trash', 'trash'],
  );
  assert.deepEqual(
    searchLocal(snapshot, 'note', 'trash').map((x) => x.id),
    ['deleted', 'trash-m'],
  );
});
test('history result dates use the same local day as the timeline', () => {
  const local = structuredClone(snapshot);
  local.tracking.activities[0].sessions[0].startTime = new Date(2020, 0, 1, 0, 15).toISOString();
  assert.equal(searchLocal(local, 'Historical', 'matters')[0].date, '2020-01-01');
});
test('collected record search preserves identity, source and local date through edit, delete and restore', () => {
  const records = [
    {
      id: 'a',
      text: 'Same title\nNeedle in body',
      createdAt: 10,
      updatedAt: 10,
      deletedAt: null,
      todoId: null,
    },
    {
      id: 'b',
      text: 'Same title\nNeedle in body',
      createdAt: 20,
      updatedAt: 20,
      deletedAt: 0 as number | null,
      todoId: null,
    },
  ];
  assert.deepEqual(
    searchRecords(records, 'needle').map((row) => [row.id, row.source]),
    [['a', 'records']],
  );
  assert.deepEqual(
    searchRecords(records, 'needle', true).map((row) => row.id),
    ['b'],
  );
  records[1].deletedAt = null;
  assert.deepEqual(
    searchRecords(records, 'needle').map((row) => row.id),
    ['b', 'a'],
  );
  records[0].text = 'Changed';
  assert.equal(searchRecords(records, 'needle').length, 1);
  assert.equal(searchRecords(records, 'missing').length, 0);
});
