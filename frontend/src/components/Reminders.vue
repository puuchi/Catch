<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { host, type Reminder, type ReminderView } from '../bridge';
import { generation, state } from '../store';
import { deadlineLabel } from '../deadline';
import Modal from './Modal.vue';
import Icon from './Icon.vue';
const emit = defineEmits<{ open: [id: string] }>();
const view = ref<ReminderView>();
const error = ref('');
const busy = ref(false);
const expanded = ref(false);
const opened = ref(false);
const settings = ref(false);
const dateTime = ref('09:00');
let stop = () => {};
let stopOpen = () => {};
let stopped = false;
const enabled = computed(() => (state.value?.tracking.version || 0) >= 3);
async function accept(value: ReminderView) {
  view.value = value;
  if (!settings.value)
    dateTime.value = `${String(Math.floor(value.dateMinute / 60)).padStart(2, '0')}:${String(value.dateMinute % 60).padStart(2, '0')}`;
  if (value.openTodoId) {
    opened.value = false;
    emit('open', value.openTodoId);
    await host.reminderAction(generation.value, value.openTodoId, '', 'opened');
  } else if (value.openTodoId === '') {
    opened.value = true;
    expanded.value = true;
    await host.reminderAction(generation.value, '', '', 'opened');
  }
}
async function action(reminder: Reminder, kind: string) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    await accept(
      await host.reminderAction(generation.value, reminder.todoId, reminder.deadline, kind),
    );
  } catch (value) {
    error.value = String(value);
  } finally {
    busy.value = false;
  }
}
async function save() {
  const parts = /^(\d{2}):(\d{2})$/.exec(dateTime.value);
  if (!parts || +parts[1] > 23 || +parts[2] > 59) {
    error.value = '请输入有效时间';
    return;
  }
  busy.value = true;
  try {
    await accept(await host.reminderSettings(generation.value, +parts[1] * 60 + +parts[2]));
    settings.value = false;
  } catch (value) {
    error.value = String(value);
  } finally {
    busy.value = false;
  }
}
watch(
  enabled,
  async (active) => {
    if (!active) return;
    try {
      const unlisten = await host.on<ReminderView>('catch:reminders', ({ payload }) => {
        void accept(payload).catch((value) => {
          error.value = String(value);
        });
      });
      if (stopped) {
        unlisten();
        return;
      }
      stop = unlisten;
      stopOpen = await host.on('catch:open-reminders', () => {
        opened.value = true;
        expanded.value = true;
      });
      await accept(await host.reminderState(generation.value));
    } catch (value) {
      error.value = String(value);
    }
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  stopped = true;
  stop();
  stopOpen();
});
</script>
<template>
  <button
    v-if="enabled"
    type="button"
    class="icon-button"
    aria-label="截止提醒"
    v-tooltip="`截止提醒${view?.pending.length ? ` · ${view.pending.length}` : ''}`"
    @click="
      opened = true;
      expanded = true;
    "
  >
    <Icon name="calendar" /><small v-if="view?.pending.length">{{ view.pending.length }}</small>
  </button>
  <Modal v-if="opened && enabled" title="截止提醒" @close="opened = false">
    <section class="reminders editor-body" aria-label="截止提醒列表">
      <header>
        <button type="button" :aria-expanded="expanded" @click="expanded = !expanded">
          截止提醒<span v-if="view?.pending.length"> · {{ view.pending.length }}</span>
        </button>
        <button type="button" :aria-expanded="settings" @click="settings = !settings">
          日期提醒时间
        </button>
      </header>
      <p v-if="error || view?.error" role="alert">{{ error || view?.error }}</p>
      <form v-if="settings" @submit.prevent="save">
        <label>本地时间 <input v-model="dateTime" type="time" required /></label
        ><button type="submit" :disabled="busy">保存</button>
      </form>
      <div v-if="expanded">
        <p v-if="!view?.pending.length" class="muted">暂无待处理提醒。Catch 退出期间不发送通知。</p>
        <article v-for="reminder in view?.pending" :key="`${reminder.todoId}:${reminder.deadline}`">
          <button
            type="button"
            class="reminder-title"
            :disabled="busy"
            @click="action(reminder, 'open')"
          >
            {{ reminder.title }}
          </button>
          <small>{{ deadlineLabel(reminder.deadline) }}</small>
          <p v-if="reminder.notificationError" role="status">
            系统通知不可用：{{ reminder.notificationError }}
          </p>
          <p v-else-if="!reminder.systemConfirmed" role="status">
            系统通知尚未确认，请在此处理提醒。
          </p>
          <div class="reminder-actions">
            <span>稍后</span
            ><button
              v-for="minutes in [10, 30, 60]"
              :key="minutes"
              type="button"
              :disabled="busy"
              @click="action(reminder, String(minutes))"
            >
              {{ minutes }}分</button
            ><button type="button" :disabled="busy" @click="action(reminder, 'dismiss')">
              忽略
            </button>
          </div>
        </article>
      </div>
    </section>
  </Modal>
</template>
<style scoped>
.reminders {
  margin: 8px 0;
  border-top: 1px solid var(--border);
  padding-top: 6px;
  font-size: 11px;
}
header,
form,
.reminder-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
header {
  justify-content: space-between;
}
button {
  padding: 4px 2px;
  color: var(--accent);
}
article {
  padding: 8px 0;
  border-bottom: 1px solid var(--border);
}
.reminder-title {
  display: block;
  text-align: left;
  overflow-wrap: anywhere;
}
p {
  margin: 4px 0;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
small {
  color: var(--text-muted);
}
input {
  padding: 4px;
  background: var(--panel);
  border: 1px solid var(--border);
  color: var(--text);
  border-radius: 5px;
}
</style>
