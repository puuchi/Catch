<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue';
import Modal from './Modal.vue';
import DateField from './DateField.vue';
import { busy, dispatch, state, ui } from '../store';
import type { Schedule } from '../models';
import {
  RecurrenceValidationError,
  scheduleNumber,
  validateSchedule,
} from '../recurrence-validation';
const error = ref('');
const errorField = ref<'number' | 'schedule' | null>(null);
const numberInput = ref<HTMLInputElement>();
const scheduleInput = ref<HTMLSelectElement>();
const errorId = useId();
const rawNumber = computed({
  get: () =>
    ui.repeatDraft?.rawNumber ?? (ui.repeatDraft ? scheduleNumber(ui.repeatDraft.schedule) : ''),
  set: (value: string) => {
    if (ui.repeatDraft) ui.repeatDraft.rawNumber = value;
    error.value = '';
    errorField.value = null;
  },
});
const kind = computed({
  get: () => ui.repeatDraft?.schedule.kind || 'daily',
  set: (value) => {
    if (ui.repeatDraft) {
      ui.repeatDraft.schedule =
        value === 'weekly'
          ? { kind: value, weekdays: [0, 1, 2, 3, 4] }
          : value === 'every'
            ? { kind: value, days: 2 }
            : value === 'monthly'
              ? { kind: value, day: 1 }
              : { kind: 'daily' };
      delete ui.repeatDraft.rawNumber;
      error.value = '';
      errorField.value = null;
    }
  },
});
watch(
  () => ui.repeatDraft,
  () => {
    error.value = '';
    errorField.value = null;
    if (ui.repeatDraft) validate();
  },
  { immediate: true },
);
function validate(): Schedule | null {
  const draft = ui.repeatDraft;
  if (!draft) return null;
  try {
    const schedule = validateSchedule(draft.schedule, draft.rawNumber);
    error.value = '';
    errorField.value = null;
    return schedule;
  } catch (cause) {
    error.value = (cause as Error).message;
    errorField.value = cause instanceof RecurrenceValidationError ? cause.field : null;
    return null;
  }
}
function weekday(value: number) {
  const schedule = ui.repeatDraft?.schedule;
  if (schedule?.kind !== 'weekly') return;
  schedule.weekdays = schedule.weekdays.includes(value)
    ? schedule.weekdays.filter((day) => day !== value)
    : [...schedule.weekdays, value].sort();
  if (errorField.value === 'schedule') validate();
}
async function save() {
  const draft = ui.repeatDraft;
  if (!draft || busy.value) return;
  const schedule = validate();
  if (!schedule) {
    await nextTick();
    (errorField.value === 'number' ? numberInput.value : scheduleInput.value)?.focus({
      preventScroll: true,
    });
    return;
  }
  try {
    if (draft.mode === 'composer') {
      ui.composerSchedule = schedule;
      ui.composerStartsOn = draft.startsOn;
      ui.repeatDraft = null;
      return;
    }
    if (draft.mode === 'convert')
      await dispatch('recurrence', 'convert', {
        id: draft.todoId,
        schedule,
        startsOn: draft.startsOn,
      });
    else {
      const template = state.value?.recurrences.templates.find((t) => t.id === draft.templateId);
      if (!template) throw Error('周期规则已不存在');
      await dispatch('recurrence', 'update', {
        id: template.id,
        fields: template.fields,
        resources: template.resources,
        schedule,
      });
    }
    ui.repeatDraft = null;
  } catch (cause) {
    error.value = (cause as Error).message;
    errorField.value = null;
  }
}
async function stop() {
  const draft = ui.repeatDraft;
  if (!draft || busy.value) return;
  try {
    if (draft.mode === 'composer') ui.composerSchedule = null;
    else if (draft.templateId) await dispatch('recurrence', 'stop', { id: draft.templateId });
    ui.repeatDraft = null;
  } catch (cause) {
    error.value = (cause as Error).message;
    errorField.value = null;
  }
}
</script>
<template>
  <Modal v-if="ui.repeatDraft" title="重复" @close="ui.repeatDraft = null"
    ><form novalidate @submit.prevent="save">
      <div class="editor-body">
        <select
          ref="scheduleInput"
          v-model="kind"
          aria-label="重复方式"
          :aria-invalid="errorField === 'schedule' || undefined"
          :aria-describedby="errorField === 'schedule' ? errorId : undefined"
        >
          <option value="daily">每天</option>
          <option value="weekly">每周</option>
          <option value="every">间隔天数</option>
          <option value="monthly">每月</option>
        </select>
        <div
          v-if="ui.repeatDraft.schedule.kind === 'weekly'"
          class="weekday-picker"
          aria-label="重复星期"
        >
          <button
            v-for="(label, index) in ['一', '二', '三', '四', '五', '六', '日']"
            :key="index"
            type="button"
            :class="{ selected: ui.repeatDraft.schedule.weekdays.includes(index) }"
            :aria-pressed="ui.repeatDraft.schedule.weekdays.includes(index)"
            @click="weekday(index)"
          >
            {{ label }}
          </button>
        </div>
        <label v-if="ui.repeatDraft.schedule.kind === 'every'" class="inline-field"
          >每
          <input
            ref="numberInput"
            v-model="rawNumber"
            type="text"
            inputmode="numeric"
            aria-label="间隔天数"
            :aria-invalid="errorField === 'number' || undefined"
            :aria-describedby="errorField === 'number' ? errorId : undefined"
            @blur="validate"
          />
          天</label
        >
        <p
          v-if="errorField === 'number' && kind === 'every'"
          :id="errorId"
          role="alert"
          class="editor-error"
        >
          {{ error }}
        </p>
        <template v-if="ui.repeatDraft.schedule.kind === 'monthly'"
          ><label class="inline-field"
            >每月
            <input
              ref="numberInput"
              v-model="rawNumber"
              type="text"
              inputmode="numeric"
              aria-label="每月日期"
              :aria-invalid="errorField === 'number' || undefined"
              :aria-describedby="errorField === 'number' ? errorId : undefined"
              @blur="validate"
            />
            日</label
          >
          <p v-if="errorField === 'number'" :id="errorId" role="alert" class="editor-error">
            {{ error }}
          </p>
          <p class="muted small">不足该日期时，取当月最后一天</p></template
        >
        <div v-if="ui.repeatDraft.mode !== 'template'" class="stack-field">
          <span>从这一天开始</span>
          <DateField v-model="ui.repeatDraft.startsOn" label="周期开始日期" :clearable="false" />
        </div>
        <p v-if="error && errorField !== 'number'" :id="errorId" role="alert" class="editor-error">
          {{ error }}
        </p>
        <button
          v-if="ui.repeatDraft.mode !== 'convert'"
          type="button"
          class="quiet-button"
          @click="stop"
        >
          {{ ui.repeatDraft.mode === 'composer' ? '不重复' : '停止重复' }}
        </button>
      </div>
      <footer class="editor-buttons">
        <button type="button" @click="ui.repeatDraft = null">取消</button
        ><button class="primary" :disabled="!!busy">确定</button>
      </footer>
    </form></Modal
  >
</template>
