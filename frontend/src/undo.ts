import { ref } from 'vue';
import { dispatch, state } from './store';
import { runBatch } from './batch';
export interface DeletedRef {
  group: 'todos' | 'tracking';
  id: string;
}
interface UndoBatch {
  id: number;
  items: DeletedRef[];
  working: boolean;
  error: string;
  deadline: number;
}
export const undoBatches = ref<UndoBatch[]>([]);
let sequence = 0;
export async function captureDeletion(
  group: 'todos' | 'tracking',
  type: string,
  payload: Record<string, unknown>,
) {
  const before = new Set(state.value?.tracking.trash.map((entry) => entry.id));
  const next = await dispatch(group, type, payload);
  if (group === 'tracking')
    return next.tracking.trash
      .filter((entry) => !before.has(entry.id))
      .map((entry): DeletedRef => ({ group, id: entry.id }));
  const id = String(payload.id);
  return next.todos.todos.some((todo) => todo.id === id && todo.deletedAt) ? [{ group, id }] : [];
}
export function dismissUndo(id: number) {
  undoBatches.value = undoBatches.value.filter((batch) => batch.id !== id);
}
export function offerUndo(items: DeletedRef[]) {
  if (!items.length) return;
  const id = ++sequence;
  undoBatches.value.push({ id, items, working: false, error: '', deadline: Date.now() + 12_000 });
  const expire = () => {
    const batch = undoBatches.value.find((value) => value.id === id);
    if (!batch || batch.error) return;
    if (batch.working || batch.deadline > Date.now()) setTimeout(expire, 1000);
    else dismissUndo(id);
  };
  setTimeout(expire, 12_000);
}
export async function removeWithUndo(
  group: 'todos' | 'tracking',
  type: string,
  payload: Record<string, unknown>,
) {
  offerUndo(await captureDeletion(group, type, payload));
}
export async function undoDeletion(id: number) {
  const batch = undoBatches.value.find((value) => value.id === id);
  if (!batch || batch.working) return;
  batch.working = true;
  const result = await runBatch(batch.items, async (item) => {
    const present =
      item.group === 'tracking'
        ? state.value?.tracking.trash.some((entry) => entry.id === item.id)
        : state.value?.todos.todos.some((todo) => todo.id === item.id && todo.deletedAt);
    if (!present) throw Error('记录已恢复或移除，请在回收站核对');
    await dispatch(item.group, item.group === 'tracking' ? 'restore-trash' : 'restore', {
      id: item.id,
    });
  });
  batch.working = false;
  if (!result.failed.length) dismissUndo(id);
  else {
    batch.items = result.failed.map((failure) => failure.item);
    batch.error = `已恢复 ${result.succeeded.length} 条，${result.failed.length} 条未恢复：${result.failed[0].error}`;
  }
}
