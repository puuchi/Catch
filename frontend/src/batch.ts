export function toggleSelection(
  visible: string[],
  selected: Set<string>,
  id: string,
  anchor: string | null,
  range: boolean,
) {
  const keys = [...new Set(visible)];
  const next = new Set([...selected].filter((key) => keys.includes(key)));
  const index = keys.indexOf(id),
    origin = anchor === null ? -1 : keys.indexOf(anchor);
  if (index < 0) return { selected: next, anchor: null };
  if (range && origin >= 0) {
    for (const key of keys.slice(Math.min(origin, index), Math.max(origin, index) + 1))
      next.add(key);
  } else if (next.has(id)) next.delete(id);
  else next.add(id);
  return { selected: next, anchor: id };
}

export async function runBatch<T>(items: T[], action: (item: T) => Promise<void>) {
  const succeeded: T[] = [],
    failed: { item: T; error: string }[] = [];
  for (const item of items) {
    try {
      await action(item);
      succeeded.push(item);
    } catch (error) {
      failed.push({ item, error: error instanceof Error ? error.message : String(error) });
    }
  }
  return { succeeded, failed };
}
