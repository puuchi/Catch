<script setup lang="ts">
import { ref } from 'vue';
import Icon from './Icon.vue';
import CalendarDialog from './CalendarDialog.vue';
import DeadlineDialog from './DeadlineDialog.vue';
import { state } from '../store';
import { deadlineLabel } from '../deadline';
defineProps<{ modelValue: string | null }>();
const emit = defineEmits<{ 'update:modelValue': [value: string | null] }>();
const opened = ref(false),
  trigger = ref<HTMLButtonElement>();
function close() {
  opened.value = false;
}
</script>
<template>
  <span class="date-option">
    <button
      ref="trigger"
      type="button"
      class="icon-button"
      :class="{ active: !!modelValue }"
      aria-label="截止日期"
      v-tooltip="modelValue ? `截止日期 ${deadlineLabel(modelValue)}` : '截止日期'"
      @click="opened = true"
    >
      <Icon name="calendar" />
    </button>
    <DeadlineDialog
      v-if="opened && (state?.tracking.version || 0) >= 3"
      :value="modelValue || ''"
      @select="emit('update:modelValue', $event || null)"
      @close="close"
    />
    <CalendarDialog
      v-else-if="opened"
      :value="modelValue || ''"
      label="截止日期"
      clearable
      @select="emit('update:modelValue', $event || null)"
      @close="close"
    />
  </span>
</template>
