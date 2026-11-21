import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { CompanionDocument } from './companion-state';
import type {
  Boot,
  Group,
  IpcRequest,
  Owner,
  Preferences,
  Reply,
  ResourceKind,
  UiState,
} from './models';
export interface BackupSummary {
  id: string;
  createdAt: string;
  reason: string;
}
export interface BackupStatus {
  directory: string;
  isolated: boolean;
  latest: BackupSummary | null;
}
export interface Reminder {
  todoId: string;
  deadline: string;
  title: string;
  deliveredAt: number;
  systemConfirmed: boolean;
  notificationError: string | null;
}
export interface ReminderView {
  enabled: boolean;
  dateMinute: number;
  pending: Reminder[];
  error: string | null;
  openTodoId: string | null;
}
export const host = {
  companionAction: (generation: number, kind: string, id: string, startedAt?: number) =>
    invoke('companion_action', { generation, kind, id, startedAt }),
  companionLoad: (generation: number) =>
    invoke<CompanionDocument>('companion_load', { generation }),
  companionSave: (generation: number, expectedRevision: number, command: Record<string, unknown>) =>
    invoke<CompanionDocument>('companion_save', { generation, expectedRevision, command }),
  companionConvert: (generation: number, expectedRevision: number, id: string) =>
    invoke<CompanionDocument>('companion_convert', { generation, expectedRevision, id }),
  layout: (generation: number, layout: Record<string, unknown>) =>
    invoke('report_layout', { generation, layout }),
  boot: () => invoke<Boot>('boot'),
  command: (
    generation: number,
    group: Group,
    command: Record<string, unknown>,
    expectedRevision: number,
    expectedTodosRevision?: number,
  ) => {
    const request: IpcRequest = {
      requestId: crypto.randomUUID(),
      expectedRevision,
      operation: {
        group,
        command: group === 'recurrence' ? { command, expectedTodosRevision } : command,
      },
    };
    return invoke<Reply>('execute', { generation, request });
  },
  stash: (generation: number, ui: UiState) => invoke('stash_ui', { generation, ui }),
  collapse: (generation: number, ui: UiState) => invoke('collapse', { generation, ui }),
  painted: (generation: number) => invoke('view_painted', { generation }),
  preferences: (generation: number, preferences: Preferences) =>
    invoke('save_preferences', { generation, preferences }),
  pick: (generation: number, kind: ResourceKind) =>
    invoke<string[]>('pick_resources', { generation, kind }),
  open: (generation: number, owner: Owner, id: string) =>
    invoke('open_resource', { generation, owner, id }),
  classify: (generation: number, path: string) =>
    invoke<'file' | 'folder'>('classify_resource', { generation, path }),
  backupStatus: (generation: number) => invoke<BackupStatus>('backup_status', { generation }),
  backup: (generation: number) => invoke<BackupSummary>('create_backup', { generation }),
  exportBackup: (generation: number) => invoke<string | null>('export_backup', { generation }),
  restoreBackup: (generation: number) => invoke<boolean>('restore_backup', { generation }),
  openDataDirectory: (generation: number) => invoke<void>('open_data_directory', { generation }),
  reminderState: (generation: number) => invoke<ReminderView>('reminder_state', { generation }),
  reminderSettings: (generation: number, dateMinute: number) =>
    invoke<ReminderView>('reminder_settings', { generation, dateMinute }),
  reminderAction: (generation: number, todoId: string, deadline: string, action: string) =>
    invoke<ReminderView>('reminder_action', { generation, todoId, deadline, action }),
  quit: (generation: number) => invoke('quit', { generation }),
  minimize: () => getCurrentWindow().minimize(),
  drag: () => getCurrentWindow().startDragging(),
  on: listen,
};
