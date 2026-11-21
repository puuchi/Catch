import assert from 'node:assert/strict';
import test from 'node:test';
import { effectiveResources, resourceWriteOwner } from '../src/resource-links.ts';
import type { Resource, Snapshot } from '../src/models.ts';

const file: Resource = { id: 'local', kind: 'file', title: 'Local edit', target: 'C:/sample/a' };
function fixture(version = 3): Snapshot {
  return {
    tracking: { version, activities: [{ id: 'a', todoId: 'source' }] },
    todos: {
      todos: [],
      archive: [
        {
          id: 'source',
          resources: [
            { ...file, id: 'shared-copy', title: 'Shared', target: 'c:\\sample\\a\\' },
            { id: 'web', kind: 'web', title: 'Site', target: 'https://example.com/' },
          ],
        },
      ],
    },
  } as unknown as Snapshot;
}
const owner = { kind: 'matter' as const, id: 'a' };
test('shared archive resources use actual owners; local differences win canonical collisions', () => {
  const state = fixture();
  const rows = effectiveResources(state, owner, [file]);
  assert.deepEqual(
    rows.map((row) => [row.resource.id, row.owner]),
    [
      ['local', owner],
      ['web', { kind: 'todo', id: 'source' }],
    ],
  );
  state.todos.archive[0].resources![1].title = 'Updated live';
  assert.equal(effectiveResources(state, owner, [file])[1].resource.title, 'Updated live');
  assert.deepEqual(resourceWriteOwner(state, owner, 'attach'), { kind: 'todo', id: 'source' });
  assert.deepEqual(resourceWriteOwner(state, owner, 'attach-local'), owner);
  assert.deepEqual(resourceWriteOwner(state, owner, 'detach-todo'), owner);
});
test('generation1, deleted and unlinked sources never silently merge or reroute writes', () => {
  for (const state of [fixture(2), fixture(), fixture()]) {
    if (state.tracking.version === 3) {
      if (!state.todos.archive[0].deletedAt) state.todos.archive[0].deletedAt = '2026-11-21';
    }
    assert.deepEqual(effectiveResources(state, owner, [file]), [{ owner, resource: file }]);
    assert.deepEqual(resourceWriteOwner(state, owner, 'attach'), owner);
  }
  const state = fixture();
  state.tracking.activities[0].todoId = null;
  assert.equal(effectiveResources(state, owner, [file]).length, 1);
});
