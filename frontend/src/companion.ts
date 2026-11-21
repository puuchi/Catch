export interface CompanionTask {
  id: string;
  title: string;
  status: 'running' | 'paused' | 'rest';
  sessionMs: number;
  totalMs: number;
}
export type CompanionAction =
  { kind: 'pause' | 'resume' | 'switch'; id: string } | { kind: 'note'; text: string };
export function companionTime(ms: number) {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(seconds / 3600);
  return `${hours ? `${hours}:` : ''}${String(Math.floor(seconds / 60) % 60).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}
export function submitsNote(
  event: Pick<KeyboardEvent, 'key' | 'shiftKey' | 'isComposing' | 'keyCode' | 'repeat'>,
  composing: boolean,
) {
  return (
    event.key === 'Enter' &&
    !event.shiftKey &&
    !event.isComposing &&
    event.keyCode !== 229 &&
    !event.repeat &&
    !composing
  );
}
