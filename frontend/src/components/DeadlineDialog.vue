<script setup lang="ts">
import { ref } from 'vue';
import { deadlineDay, exactDeadline } from '../deadline';
import { day } from '../display';
import Modal from './Modal.vue';
import DateField from './DateField.vue';
const props = defineProps<{ value: string }>();
const emit = defineEmits<{ select: [value: string]; close: [] }>();
const date = ref(deadlineDay(props.value) || day());
const exact = ref(props.value.length > 10);
const initial = props.value.length > 10 ? new Date(props.value) : null;
const time = ref(
  initial
    ? `${String(initial.getHours()).padStart(2, '0')}:${String(initial.getMinutes()).padStart(2, '0')}`
    : '09:00',
);
const error = ref('');
const dateValid = ref(true);
function save() {
  const result = exact.value ? exactDeadline(date.value, time.value) : date.value;
  if (!dateValid.value || !result || !exactDeadline(date.value, '12:00')) {
    error.value = '请输入有效的本地日期和时间';
    return;
  }
  emit('select', result);
  emit('close');
}
function clear() {
  emit('select', '');
  emit('close');
}
</script>
<template>
  <Modal title="截止提醒" @close="emit('close')">
    <form class="deadline-form" @submit.prevent="save">
      <DateField
        v-model="date"
        label="截止日期"
        :clearable="false"
        @validity="dateValid = $event"
      />
      <label><input v-model="exact" type="checkbox" />指定具体时间</label>
      <label v-if="exact">本地时间 <input v-model="time" type="time" required /></label>
      <p v-else class="muted">按“日期提醒时间”提醒，默认 09:00，可在截止提醒设置中修改。</p>
      <p class="muted">Catch 运行时发送提醒；退出期间的到期事项将在下次启动后合并提醒。</p>
      <p v-if="error" role="alert">{{ error }}</p>
      <footer>
        <button type="button" @click="clear">清除截止</button><span class="spacer" /><button
          type="button"
          @click="emit('close')"
        >
          取消</button
        ><button type="submit">保存</button>
      </footer>
    </form>
  </Modal>
</template>
<style scoped>
.deadline-form {
  display: grid;
  gap: 12px;
}
label,
footer {
  display: flex;
  align-items: center;
  gap: 8px;
}
footer {
  flex-wrap: wrap;
}
input[type='time'] {
  padding: 5px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
}
p {
  margin: 0;
  font-size: 11px;
  line-height: 1.6;
}
</style>
