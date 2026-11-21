<script setup lang="ts">
import { computed, ref } from 'vue';
import { day, human } from '../display';
import { investment } from '../statistics';
import { now, state, ui } from '../store';
import DateField from './DateField.vue';
import Icon from './Icon.vue';
import { useScroll } from '../scroll';
defineEmits<{ close: [] }>();
ui.statistics ||= { open: true, from: before(6), to: day(now.value) };
const to = computed({
  get: () => ui.statistics!.to,
  set: (value) => {
    ui.statistics!.to = value;
  },
});
const from = computed({
  get: () => ui.statistics!.from,
  set: (value) => {
    ui.statistics!.from = value;
  },
});
const scroll = ref<HTMLElement>();
const saveScroll = useScroll(scroll, () => `statistics:${from.value}:${to.value}`);
function before(days: number) {
  const date = new Date(`${day(now.value)}T12:00:00`);
  date.setDate(date.getDate() - days);
  return day(+date);
}
function preset(days: number) {
  from.value = before(days - 1);
  to.value = day(now.value);
}
const result = computed(() => {
  try {
    return {
      data: investment(state.value?.tracking.activities || [], from.value, to.value, now.value),
      error: '',
    };
  } catch (error) {
    return { data: null, error: (error as Error).message };
  }
});
const maximum = computed(() =>
  Math.max(1, ...(result.value.data?.daily.map((d) => d.milliseconds) || [])),
);
function details(id: string) {
  ui.selectedMatterId = id;
  ui.selectedSessionId = null;
  ui.selectedSessionDate = null;
}
function dateDetails(date: string) {
  ui.timelineDate = date;
  ui.focusedMatterId = null;
  ui.timelineFocusMode = undefined;
}
</script>
<template>
  <section ref="scroll" class="investment" aria-label="投入统计" @scroll="saveScroll">
    <header>
      <button
        class="icon-button"
        aria-label="返回时间轴"
        v-tooltip="'返回时间轴'"
        @click="$emit('close')"
      >
        <Icon name="back" />
      </button>
      <strong>投入统计</strong><span class="spacer" />
      <button class="text-button" @click="preset(7)">7 天</button>
      <button class="text-button" @click="preset(30)">30 天</button>
    </header>
    <div class="range">
      <DateField v-model="from" label="统计开始日期" /><span>至</span
      ><DateField v-model="to" label="统计结束日期" />
    </div>
    <p v-if="result.error" class="editor-error" role="alert">{{ result.error }}</p>
    <template v-if="result.data">
      <div class="totals">
        <div>
          <strong>{{ human(result.data.total) }}</strong><span>有效投入</span>
        </div>
        <div>
          <strong>{{ human(result.data.average) }}</strong><span
            >自然日日均 · {{ result.data.days }} 天</span
          >
        </div>
      </div>
      <p v-if="result.data.includesToday" class="muted">含今天，今天尚未结束</p>
      <div class="statistics-scroll">
        <h3>每日投入</h3>
        <button
          v-for="row in result.data.daily"
          :key="row.date"
          class="trend-row"
          :aria-label="`${row.date} ${human(row.milliseconds)}，查看时间轴`"
          @click="
            dateDetails(row.date);
            $emit('close');
          "
        >
          <time>{{ row.date }}</time><span class="track"
            ><i :style="{ width: `${(row.milliseconds / maximum) * 100}%` }" /></span
          ><span>{{ human(row.milliseconds) }}</span>
        </button>
        <h3>按事项</h3>
        <p v-if="!result.data.matters.length" class="empty-state">此范围没有投入记录</p>
        <button
          v-for="row in result.data.matters"
          :key="row.id"
          class="matter-row"
          v-tooltip="row.name"
          @click="
            details(row.id);
            $emit('close');
          "
        >
          <i class="status-dot" :style="{ background: row.color }" /><span>{{ row.name }}</span
          ><strong>{{ human(row.milliseconds) }}</strong>
        </button>
      </div>
    </template>
  </section>
</template>
<style scoped>
.investment {
  flex: 1;
  min-height: 0;
  padding: 8px 12px;
  overflow-y: auto;
}
header,
.range,
.totals,
.matter-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.range {
  flex-wrap: wrap;
}
header,
.range,
.totals,
.muted {
  margin-bottom: 8px;
}
.totals {
  padding: 12px;
  background: var(--surface);
  border-radius: 12px;
  align-items: stretch;
}
.totals > div {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.totals strong {
  color: var(--accent);
  overflow-wrap: anywhere;
}
.totals span,
.muted {
  color: var(--text-muted);
  font-size: 11px;
}
.statistics-scroll {
  overflow: visible;
}
h3 {
  font-size: 12px;
  margin: 12px 0 8px;
}
.trend-row,
.matter-row {
  width: 100%;
  text-align: left;
  padding: 7px 2px;
  border: 0;
  border-bottom: 1px solid var(--border);
  background: transparent;
  color: var(--text);
}
.trend-row {
  display: grid;
  grid-template-columns: 76px minmax(20px, 1fr) minmax(55px, auto);
  gap: 8px;
  align-items: center;
  font-size: 11px;
}
.trend-row > :last-child {
  text-align: right;
}
.track {
  height: 8px;
  background: var(--surface);
  border-radius: 4px;
  overflow: hidden;
}
.track i {
  display: block;
  height: 100%;
  background: var(--accent);
  border-radius: inherit;
}
.matter-row > span {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.matter-row > strong {
  font-size: 11px;
  font-weight: 500;
}
</style>
