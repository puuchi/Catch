import { test } from 'node:test';
import assert from 'node:assert/strict';
import { investment } from '../src/statistics.ts';
import { bounds } from '../src/display.ts';
import type { Matter } from '../src/models.ts';

const iso = (stamp: number) => new Date(stamp).toISOString();
function matter(id: string, segments: { start: string; end: string | null }[]): Matter {
  return { id, name: '同名', color: '#2e5a49', sessions: [{ id: `${id}-1`, segments }] } as Matter;
}
test('natural-day average includes empty days; midnight, pause and running time reconcile', () => {
  const midnight = bounds('2026-11-20')[0];
  const a = matter('a', [
    { start: iso(midnight - 600_000), end: iso(midnight + 600_000) },
    { start: iso(midnight + 3_600_000), end: null },
  ]);
  const b = matter('b', [{ start: iso(midnight + 600_000), end: iso(midnight + 900_000) }]);
  const now = midnight + 4_200_000;
  const result = investment([a, b, a], '2026-11-18', '2026-11-20', now);
  assert.deepEqual(
    result.daily.map((d) => d.milliseconds),
    [0, 600_000, 1_500_000],
  );
  assert.equal(result.total, 2_100_000);
  assert.equal(result.average, 700_000);
  assert.equal(result.days, 3);
  assert.equal(result.includesToday, true);
  assert.deepEqual(
    result.matters.map((m) => m.id),
    ['a', 'b'],
  );
  assert.equal(
    result.matters.reduce((n, m) => n + m.milliseconds, 0),
    result.total,
  );
});
test('correction, removal and restoration recalculate without cached totals', () => {
  const start = bounds('2026-11-20')[0],
    now = start + 3_600_000;
  const a = matter('a', [{ start: iso(start), end: iso(start + 600_000) }]);
  assert.equal(investment([a], '2026-11-20', '2026-11-20', now).total, 600_000);
  a.sessions[0].segments[0].end = iso(start + 300_000);
  assert.equal(investment([a], '2026-11-20', '2026-11-20', now).total, 300_000);
  assert.equal(investment([], '2026-11-20', '2026-11-20', now).total, 0);
  assert.equal(investment([a], '2026-11-20', '2026-11-20', now).total, 300_000);
});
test('invalid, reversed and future ranges fail visibly', () => {
  const now = bounds('2026-11-20')[0];
  for (const [from, to] of [
    ['2026-02-30', '2026-03-01'],
    ['2026-11-21', '2026-11-20'],
    ['2026-11-20', '2026-11-21'],
    ['bad', 'bad'],
  ])
    assert.throws(() => investment([], from, to, now));
});
