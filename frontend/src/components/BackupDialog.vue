<script setup lang="ts">
import { onMounted, ref } from 'vue';
import Modal from './Modal.vue';
import { host, type BackupStatus } from '../bridge';
import { flushUi, generation } from '../store';

const emit = defineEmits<{ close: [] }>();
const status = ref<BackupStatus | null>(null);
const working = ref(false);
const error = ref('');
const message = ref('');

function close() {
  if (!working.value) emit('close');
}
function timestamp(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}
function reason(value: string) {
  return (
    { manual: '手动备份', startup: '启动保护', 'before-restore': '恢复前保护' }[value] || value
  );
}
async function run(action: () => Promise<void>) {
  if (working.value) return;
  working.value = true;
  error.value = '';
  message.value = '';
  try {
    await flushUi();
    await action();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    working.value = false;
  }
}
async function refresh() {
  await run(async () => {
    status.value = await host.backupStatus(generation.value);
  });
}
async function create() {
  await run(async () => {
    const backup = await host.backup(generation.value);
    if (status.value) status.value.latest = backup;
    else status.value = await host.backupStatus(generation.value);
    message.value = '完整备份已保存';
  });
}
async function exportBackup() {
  await run(async () => {
    const destination = await host.exportBackup(generation.value);
    if (destination) {
      message.value = `完整备份已导出到：${destination}`;
      status.value = await host.backupStatus(generation.value);
    }
  });
}
async function restore() {
  await run(async () => {
    if (await host.restoreBackup(generation.value)) message.value = '恢复完成，正在重新载入界面';
  });
}
async function openDirectory() {
  await run(async () => {
    await host.openDataDirectory(generation.value);
  });
}
onMounted(refresh);
</script>
<template>
  <Modal title="数据与备份" @close="close">
    <div class="editor-body backup-body" :aria-busy="working">
      <dl v-if="status" class="backup-status">
        <dt>
          数据目录 <span class="muted">{{ status.isolated ? '隔离数据' : '正式数据' }}</span>
        </dt>
        <dd class="backup-path">{{ status.directory }}</dd>
        <dt>最近成功备份</dt>
        <dd v-if="status.latest">
          <time :datetime="status.latest.createdAt">{{ timestamp(status.latest.createdAt) }}</time>
          <span class="muted"> · {{ reason(status.latest.reason) }}</span>
          <span class="backup-id muted">{{ status.latest.id }}</span>
        </dd>
        <dd v-else class="muted">尚无成功备份</dd>
      </dl>
      <p v-else-if="working" class="muted" role="status">正在读取备份状态…</p>
      <div class="backup-tools">
        <button type="button" class="quiet-button" :disabled="working" @click="openDirectory">
          打开数据目录
        </button>
        <button type="button" class="quiet-button" :disabled="working" @click="refresh">
          刷新状态
        </button>
      </div>
      <p class="muted backup-note">备份包含全部记录、设置与工作草稿，不包含关联资料的原文件。</p>
      <p class="muted backup-note">创建或导出备份时，正在投入会暂停；之后可手动继续。</p>
      <div class="backup-tools">
        <button type="button" class="primary" :disabled="working" @click="create">
          立即完整备份
        </button>
        <button type="button" class="quiet-button" :disabled="working" @click="exportBackup">
          导出到目录…
        </button>
      </div>
      <div class="backup-restore">
        <p class="muted backup-note">
          恢复将整套覆盖当前数据，先自动备份当前数据，再校验并恢复。恢复后保持暂停。
        </p>
        <button type="button" class="quiet-button" :disabled="working" @click="restore">
          选择备份恢复…
        </button>
      </div>
      <p v-if="error" class="editor-error" role="alert">{{ error }}</p>
      <p v-if="message" class="backup-note backup-path" role="status">{{ message }}</p>
      <p v-if="working && status" class="muted backup-note" role="status">正在处理，请稍候…</p>
    </div>
    <footer class="editor-buttons">
      <button type="button" :disabled="working" @click="close">关闭</button>
    </footer>
  </Modal>
</template>
<style scoped>
.backup-status {
  display: grid;
  gap: 4px;
  min-width: 0;
}
.backup-status dt:not(:first-child) {
  margin-top: 6px;
}
.backup-status dd {
  margin: 0;
  font-size: 11px;
}
.backup-id {
  display: block;
  overflow-wrap: anywhere;
  font-size: 10px;
}
.backup-path {
  overflow-wrap: anywhere;
  user-select: text;
}
.backup-tools {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.backup-tools button,
.backup-restore button {
  padding: 5px 8px;
  font-size: 10px;
}
.backup-note {
  font-size: 10px;
  line-height: 1.6;
}
.backup-restore {
  display: grid;
  justify-items: start;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
}
</style>
