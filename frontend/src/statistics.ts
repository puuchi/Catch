import { bounds, day, effective } from './display.ts';
import type { Matter } from './models';

export function investment(items: Matter[], from: string, to: string, now: number) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(from) || !/^\d{4}-\d{2}-\d{2}$/.test(to))
    throw Error('请选择有效日期');
  const start = bounds(from)[0],
    end = bounds(to)[1];
  if (
    !Number.isFinite(start) ||
    !Number.isFinite(end) ||
    day(start) !== from ||
    day(end - 1) !== to
  )
    throw Error('请选择有效日期');
  if (from > to) throw Error('结束日期不能早于开始日期');
  if (to > day(now)) throw Error('统计日期不能晚于今天');
  const dates: string[] = [];
  const cursor = new Date(start);
  while (+cursor < end) {
    if (dates.length >= 3660) throw Error('每次最多查看 3660 个自然日');
    dates.push(day(+cursor));
    cursor.setDate(cursor.getDate() + 1);
  }
  // Sessions own effective segments; a cross-midnight session contributes once per day slice.
  const unique = [...new Map(items.map((matter) => [matter.id, matter])).values()];
  const rows = unique.map((matter) => {
    const sessions = [...new Map(matter.sessions.map((session) => [session.id, session])).values()];
    return { matter, segments: sessions.flatMap((session) => session.segments) };
  });
  const daily = dates.map((date) => ({
    date,
    milliseconds: rows.reduce((sum, row) => sum + effective(row.segments, now, bounds(date)), 0),
  }));
  const matters = rows
    .map(({ matter, segments }) => ({
      id: matter.id,
      name: matter.name,
      color: matter.color,
      milliseconds: effective(segments, now, [start, end]),
    }))
    .filter((row) => row.milliseconds > 0)
    .sort((a, b) => b.milliseconds - a.milliseconds || a.id.localeCompare(b.id));
  const total = daily.reduce((sum, row) => sum + row.milliseconds, 0);
  return {
    daily,
    matters,
    total,
    average: total / dates.length,
    days: dates.length,
    includesToday: to === day(now),
  };
}
