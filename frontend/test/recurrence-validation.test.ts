import assert from 'node:assert/strict';
import test from 'node:test';
import type { Schedule, UiState } from '../src/models.ts';
import {
  RecurrenceValidationError,
  scheduleNumber,
  validateSchedule,
} from '../src/recurrence-validation.ts';

test('repeat numbers reject invalid raw input without clamping or changing the draft', () => {
  for (const schedule of [
    { kind: 'every', days: 2 },
    { kind: 'monthly', day: 1 },
  ] as Schedule[]) {
    const maximum = schedule.kind === 'every' ? 3650 : 31;
    for (const raw of [
      '',
      ' ',
      '0',
      '-1',
      '1.5',
      'abc',
      '1e2',
      'Infinity',
      String(maximum + 1),
      '99999999999999999999',
    ]) {
      const draft = { schedule, rawNumber: raw };
      const before = JSON.stringify(draft);
      assert.throws(
        () => validateSchedule(draft.schedule, draft.rawNumber),
        (error) => error instanceof RecurrenceValidationError && error.field === 'number',
      );
      assert.equal(JSON.stringify(draft), before);
    }
    for (const number of [1, maximum]) {
      const valid = validateSchedule(schedule, String(number));
      assert.deepEqual(
        valid,
        schedule.kind === 'every'
          ? { kind: 'every', days: number }
          : { kind: 'monthly', day: number },
      );
      assert.notEqual(valid, schedule);
    }
  }
});

test('invalid UI text survives the existing JSON draft handoff in every editing mode', () => {
  for (const mode of ['composer', 'convert', 'template'] as const) {
    const draft: NonNullable<UiState['repeatDraft']> = {
      mode,
      schedule: { kind: 'every', days: 2 },
      rawNumber: '-1.5',
      startsOn: '2026-11-20',
    };
    const restored: typeof draft = JSON.parse(JSON.stringify(draft));
    assert.equal(restored.rawNumber, '-1.5');
    assert.throws(() => validateSchedule(restored.schedule, restored.rawNumber));
    assert.deepEqual(restored.schedule, { kind: 'every', days: 2 });
    restored.rawNumber = '30';
    assert.deepEqual(validateSchedule(restored.schedule, restored.rawNumber), {
      kind: 'every',
      days: 30,
    });
  }
});

test('older drafts without raw input work, while invalid active rules require correction', () => {
  for (const schedule of [
    { kind: 'every', days: 2 },
    { kind: 'monthly', day: 31 },
  ] as Schedule[]) {
    assert.equal(scheduleNumber(schedule), schedule.kind === 'every' ? '2' : '31');
    assert.deepEqual(validateSchedule(schedule), schedule);
  }
  for (const value of [0, -1, 1.5, 3651, '', '2', null, NaN, Infinity])
    assert.throws(() => validateSchedule({ kind: 'every', days: value } as Schedule));
  assert.throws(() => validateSchedule({ kind: 'monthly', day: 32 }));
});

test('weekly selections and daily rules use the same validation boundary', () => {
  const weekdays = [0, 2, 6];
  const valid = validateSchedule({ kind: 'weekly', weekdays });
  assert.deepEqual(valid, { kind: 'weekly', weekdays });
  if (valid.kind === 'weekly') assert.notEqual(valid.weekdays, weekdays);
  for (const days of [[], [0, 0], [-1], [7], [1.5]])
    assert.throws(
      () => validateSchedule({ kind: 'weekly', weekdays: days }),
      (error) => error instanceof RecurrenceValidationError && error.field === 'schedule',
    );
  assert.deepEqual(validateSchedule({ kind: 'daily' }, 'invalid unused numeric draft'), {
    kind: 'daily',
  });
});
