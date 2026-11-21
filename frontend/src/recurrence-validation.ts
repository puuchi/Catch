import type { Schedule } from './models';

export class RecurrenceValidationError extends Error {
  readonly field: 'number' | 'schedule';
  constructor(message: string, field: 'number' | 'schedule') {
    super(message);
    this.field = field;
  }
}

export function scheduleNumber(schedule: Schedule): string {
  return schedule.kind === 'every'
    ? String(schedule.days)
    : schedule.kind === 'monthly'
      ? String(schedule.day)
      : '';
}

// Raw text belongs to the UI draft; only a validated copy becomes an active rule.
export function validateSchedule(schedule: Schedule, rawNumber?: string): Schedule {
  if (schedule.kind === 'every' || schedule.kind === 'monthly') {
    const maximum = schedule.kind === 'every' ? 3650 : 31;
    const raw = rawNumber ?? scheduleNumber(schedule);
    const number = Number(raw);
    const existing = schedule.kind === 'every' ? schedule.days : schedule.day;
    if (
      !/^[0-9]+$/.test(raw) ||
      !Number.isSafeInteger(number) ||
      number < 1 ||
      number > maximum ||
      (rawNumber === undefined && typeof existing !== 'number')
    )
      throw new RecurrenceValidationError(
        schedule.kind === 'every' ? '间隔天数须为 1–3650 的整数' : '每月日期须为 1–31 的整数',
        'number',
      );
    return schedule.kind === 'every'
      ? { kind: 'every', days: number }
      : { kind: 'monthly', day: number };
  }
  if (schedule.kind === 'weekly') {
    if (
      !Array.isArray(schedule.weekdays) ||
      !schedule.weekdays.length ||
      schedule.weekdays.some((day) => !Number.isInteger(day) || day < 0 || day > 6) ||
      new Set(schedule.weekdays).size !== schedule.weekdays.length
    )
      throw new RecurrenceValidationError('请选择有效且不重复的星期', 'schedule');
    return { kind: 'weekly', weekdays: [...schedule.weekdays] };
  }
  if (schedule.kind !== 'daily')
    throw new RecurrenceValidationError('请选择有效的重复方式', 'schedule');
  return { kind: 'daily' };
}
