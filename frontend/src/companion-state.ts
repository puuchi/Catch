import { ref, shallowRef } from 'vue';
import { host } from './bridge';

export interface CollectedRecord {
  id: string;
  text: string;
  createdAt: number;
  updatedAt: number;
  deletedAt: number | null;
  todoId: string | null;
}
export interface CompanionDocument {
  version: number;
  revision: number;
  variant: 'plant' | 'timer';
  draft: string;
  records: CollectedRecord[];
  quotesEnabled: boolean;
  quotes: { id: string; text: string; enabled: boolean }[];
  breakSettings: { enabled: boolean; afterMinutes: number; durationMinutes: number };
  breakState: { targetId: string; startedAt: number; endsAt: number } | null;
}
export const companionData = shallowRef<CompanionDocument>();
export const companionDraft = ref('');
export const companionError = ref('');
let token = 0;
let dirty = false;
let queue: Promise<unknown> = Promise.resolve();
let draftTimer: ReturnType<typeof setTimeout> | undefined;
let pendingNote: { id: string; text: string } | undefined;
export function acceptCompanion(value: CompanionDocument) {
  if (companionData.value && value.revision < companionData.value.revision) return;
  companionData.value = value;
  if (!dirty) companionDraft.value = value.draft;
}
export async function loadCompanion(generation: number) {
  token = generation;
  const value = await host.companionLoad(token);
  acceptCompanion(value);
}
export function editCompanionDraft(text: string) {
  companionDraft.value = text;
  dirty = true;
  clearTimeout(draftTimer);
  draftTimer = setTimeout(() => {
    void flushCompanionDraft().catch((error) => (companionError.value = String(error)));
  }, 350);
}
export function changeCompanion(command: Record<string, unknown>) {
  const operation = queue
    .catch(() => {})
    .then(async () => {
      if (!companionData.value) throw Error('收集资料尚未加载');
      let result: CompanionDocument;
      try {
        result = await host.companionSave(token, companionData.value.revision, command);
      } catch (error) {
        // Refresh the CAS token while retaining unsaved input for an explicit retry.
        try {
          const latest = await host.companionLoad(token);
          acceptCompanion(latest);
          if (
            command.type === 'save-note' &&
            latest.records.some((row) => row.id === command.id && row.text === command.text)
          )
            return latest;
        } catch {
          /* Keep the original error. */
        }
        throw error;
      }
      acceptCompanion(result);
      companionError.value = '';
      return result;
    });
  queue = operation;
  return operation;
}
export async function flushCompanionDraft() {
  clearTimeout(draftTimer);
  await queue.catch(() => {});
  while (dirty) {
    const text = companionDraft.value;
    await changeCompanion({ type: 'set-draft', text });
    if (companionDraft.value === text) dirty = false;
  }
}
export async function collectCompanionDraft() {
  await flushCompanionDraft();
  const text = companionDraft.value;
  if (!text.trim()) throw Error('先写下要收集的内容');
  if (pendingNote?.text !== text) pendingNote = { id: crypto.randomUUID(), text };
  await changeCompanion({ type: 'save-note', id: pendingNote.id, text });
  pendingNote = undefined;
  if (companionDraft.value === text) companionDraft.value = '';
}
