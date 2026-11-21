<script setup lang="ts">
import { dismissUndo, undoBatches, undoDeletion } from '../undo';
import Icon from './Icon.vue';
function retain(id: number) {
  const batch = undoBatches.value.find((value) => value.id === id);
  if (batch) batch.deadline = Date.now() + 12_000;
}
</script>
<template>
  <aside v-if="undoBatches.length" class="undo-stack" aria-label="删除撤销">
    <div
      v-for="batch in undoBatches"
      :key="batch.id"
      class="undo-toast"
      @pointerenter="retain(batch.id)"
      @focusin="retain(batch.id)"
    >
      <span role="status">{{ batch.error || `已移入回收站 ${batch.items.length} 条` }}</span>
      <button class="quiet-button" :disabled="batch.working" @click="undoDeletion(batch.id)">
        {{ batch.working ? '恢复中…' : '撤销' }}
      </button>
      <button
        class="icon-button"
        :disabled="batch.working"
        aria-label="关闭撤销提示"
        v-tooltip="'关闭撤销提示'"
        @click="dismissUndo(batch.id)"
      >
        <Icon name="close" />
      </button>
    </div>
  </aside>
</template>
<style scoped>
.undo-stack {
  position: absolute;
  inset: auto 8px 42px;
  z-index: 20;
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 35%;
  overflow-y: auto;
}
.undo-toast {
  display: flex;
  gap: 8px;
  align-items: center;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  box-shadow: 0 4px 16px #25332d18;
}
.undo-toast > span {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.undo-toast .quiet-button {
  flex: none;
  color: var(--accent);
}
</style>
