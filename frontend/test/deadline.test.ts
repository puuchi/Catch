import assert from 'node:assert/strict';
import test from 'node:test';
import { deadlineDay, deadlineLabel, exactDeadline } from '../src/deadline.ts';
import { visibleTodos } from '../src/display.ts';
import type { Todo } from '../src/models.ts';

test('date-only deadlines retain their calendar date and precise deadlines use local time', () => {
  assert.equal(deadlineDay('2026-11-21'), '2026-11-21');
  const local = new Date(2026, 10, 21, 23, 45);
  assert.equal(deadlineDay(local.toISOString()), '2026-11-21');
  assert.equal(deadlineLabel(local.toISOString()), '11月21日 23:45');
  assert.equal(exactDeadline('2026-11-21', '23:45'), local.toISOString());
  assert.equal(exactDeadline('2026-02-30', '12:00'), null);
  assert.equal(exactDeadline('2026-11-21', '24:00'), null);
  assert.equal(exactDeadline('2026-11-21', '09:60'), null);
});

test('precise deadline keeps the today priority without changing todo identity', () => {
  const tomorrow = {
    id: 'tomorrow',
    text: 'tomorrow',
    deadline: '2026-11-22',
    done: false,
  } as Todo;
  const today = {
    id: 'original',
    text: 'today',
    deadline: new Date(2026, 10, 21, 15).toISOString(),
    done: false,
  } as Todo;
  assert.deepEqual(
    visibleTodos([tomorrow, today], '2026-11-21').map((todo) => todo.id),
    ['original', 'tomorrow'],
  );
});
