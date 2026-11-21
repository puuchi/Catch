<script setup lang="ts">
defineProps<{
  active: boolean;
  total: number;
  selected: number;
  scope: string;
  locked?: boolean;
}>();
defineEmits<{ start: []; cancel: []; all: []; clear: [] }>();
</script>
<template>
  <div class="batch-toolbar" aria-label="批量操作">
    <template v-if="active">
      <span class="batch-count">{{ scope }} {{ total }} 条 · 已选 {{ selected }} 条</span>
      <button :disabled="locked || !total" @click="$emit('all')">全选</button>
      <button :disabled="locked || !selected" @click="$emit('clear')">清空</button>
      <slot />
      <button :disabled="locked" @click="$emit('cancel')">退出</button>
    </template>
    <button v-else :disabled="locked || !total" @click="$emit('start')">批量选择</button>
  </div>
</template>
<style scoped>
.batch-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 6px;
  flex: 0 0 auto;
  padding: 5px 12px;
  border-bottom: 1px solid var(--border);
  font-size: 10px;
}
.batch-count {
  flex: 1 1 100%;
  color: var(--text-muted);
}
.batch-toolbar button,
:slotted(button) {
  padding: 3px 6px;
  border: 1px solid var(--border);
  border-radius: 5px;
  font-size: 10px;
}
</style>
