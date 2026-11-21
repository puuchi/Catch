<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import CompactCompanion from '../components/CompactCompanion.vue';
import type { CompanionAction, CompanionTask } from '../companion';
const variant = ref<'plant' | 'timer'>('plant');
const edge = ref<'tl' | 'tr' | 'bl' | 'br'>('br');
const scale = ref(100);
const width = ref(720);
const scenario = ref('running');
const fail = ref(false);
const draft = ref('');
const receipts = ref<string[]>([]);
const message = ref('');
const generation = ref(0);
const stage = ref<HTMLElement>();
const dragged = ref<{ x: number; y: number }>();
const tasks = ref<CompanionTask[]>([
  {
    id: 'a',
    title:
      '整理社区书架的借阅流程与跨周开放安排，这是用于检验两行截断的超长中文标题 LongEnglishTitleWithoutSpaces',
    status: 'running',
    sessionMs: 1538000,
    totalMs: 7800000,
  },
  {
    id: 'b',
    title: '核对周六读书会流程',
    status: 'paused',
    sessionMs: 480000,
    totalMs: 3480000,
  },
  {
    id: 'c',
    title: '制作借阅登记表',
    status: 'paused',
    sessionMs: 360000,
    totalMs: 360000,
  },
  {
    id: 'd',
    title: '检查归还区的书',
    status: 'paused',
    sessionMs: 900000,
    totalMs: 1500000,
  },
  {
    id: 'e',
    title: '画出新的借阅动线',
    status: 'paused',
    sessionMs: 1200000,
    totalMs: 1200000,
  },
]);
const currentId = ref('a');
const timer = setInterval(() => {
  if (scenario.value !== 'running') return;
  const task = tasks.value.find((task) => task.id === currentId.value);
  if (task?.status === 'running') {
    task.sessionMs += 1000;
    task.totalMs += 1000;
  }
}, 1000);
onBeforeUnmount(() => clearInterval(timer));
const current = computed(() => {
  if (scenario.value === 'none') return undefined;
  const task = tasks.value.find((task) => task.id === currentId.value)!;
  return {
    ...task,
    status:
      scenario.value === 'paused'
        ? ('paused' as const)
        : scenario.value === 'rest'
          ? ('rest' as const)
          : task.status,
    sessionMs: scenario.value === 'long' ? 360123000 : task.sessionMs,
    totalMs: scenario.value === 'long' ? 3587689000 : task.totalMs,
  };
});
const background = computed(() =>
  scenario.value === 'none' ? [] : tasks.value.filter((task) => task.id !== currentId.value),
);
async function command(action: CompanionAction) {
  await new Promise((resolve) => setTimeout(resolve, 300));
  if (fail.value) throw new Error('模拟失败：尚未保存，请保留草稿后重试。');
  if (action.kind === 'note') receipts.value.push(action.text);
  else {
    const next = tasks.value.find((task) => task.id === action.id)!;
    if (action.kind === 'switch') {
      for (const task of tasks.value) task.status = task.id === next.id ? 'running' : 'paused';
      currentId.value = next.id;
    } else next.status = action.kind === 'pause' ? 'paused' : 'running';
    scenario.value = 'running';
  }
}
function move(dx: number, dy: number) {
  const element = stage.value?.querySelector<HTMLElement>('.companion-anchor');
  const rect = element?.getBoundingClientRect(),
    area = stage.value?.getBoundingClientRect();
  if (!rect || !area) return;
  dragged.value = {
    x: Math.max(4, Math.min(area.width - rect.width - 4, rect.left - area.left + dx)),
    y: Math.max(4, Math.min(area.height - rect.height - 4, rect.top - area.top + dy)),
  };
}
</script>
<template>
  <section class="companion-demo">
    <header class="demo-controls">
      <strong>Catch 浮窗原型</strong>
      <label
        >外观<select v-model="variant">
          <option value="plant">植物</option>
          <option value="timer">纯计时</option>
        </select></label
      >
      <label
        >位置<select v-model="edge" @change="dragged = undefined">
          <option value="tl">左上</option>
          <option value="tr">右上</option>
          <option value="bl">左下</option>
          <option value="br">右下</option>
        </select></label
      >
      <label
        >应用缩放<select v-model.number="scale">
          <option>100</option>
          <option>115</option>
          <option>130</option>
          <option>150</option></select
        >%</label
      >
      <label
        >区域宽度<select v-model.number="width">
          <option>720</option>
          <option>480</option>
          <option>360</option>
        </select></label
      >
      <label
        >场景<select v-model="scenario">
          <option value="running">长标题 / 多事项</option>
          <option value="paused">暂停</option>
          <option value="rest">休息</option>
          <option value="none">无事项</option>
          <option value="long">长时长</option>
        </select></label
      >
      <label><input v-model="fail" type="checkbox" />模拟命令失败</label>
      <button
        @click="
          generation++;
          message = '组件已重建；宿主草稿仍保留';
        "
      >
        重建浮窗
      </button>
    </header>
    <p class="demo-isolation">
      独立 Vue 原型 ·
      仅内存样例，尚未接入正式浮窗。100%沿用正文12px；浏览器缩放保持100%，Windows缩放另验。
    </p>
    <main
      ref="stage"
      class="companion-stage"
      :style="{
        width: `${width}px`,
        '--companion-space': `${width / (scale / 100) - 18}px`,
        '--companion-height': `${520 / (scale / 100) - 86}px`,
      }"
    >
      <div
        class="companion-anchor"
        :class="dragged ? 'is-dragged' : `anchor-${edge}`"
        :style="dragged ? { left: `${dragged.x}px`, top: `${dragged.y}px` } : {}"
      >
        <div :style="{ zoom: scale / 100 }">
          <CompactCompanion
            :key="generation"
            v-model:draft="draft"
            :variant="variant"
            :edge="edge"
            :current="current"
            :tasks="background"
            :command="command"
            quote="把今天能做的一小步留在手边。很长的自定义语录也只在主动查看时出现，不替换任务状态或计时，更不覆盖速记输入。"
            @expand="message = '模拟：打开主界面（未调用真实窗口）'"
            @exit="message = '模拟：请求退出（未退出任何应用）'"
            @move="move"
          />
        </div>
      </div>
    </main>
    <p class="demo-receipts" role="status">
      {{ message }} · 已收集到内存：{{ receipts.length }} 条 · 未保存草稿：{{ draft.length }}
      字
    </p>
    <details class="demo-receipts">
      <summary>查看内存收集记录</summary>
      <ol>
        <li v-for="(text, index) in receipts" :key="index">{{ text }}</li>
      </ol>
    </details>
  </section>
</template>
<style>
body:has(.companion-demo) {
  border: 0;
  border-radius: 0;
  overflow: auto;
  background: #eceee7;
}
.companion-demo {
  padding: 16px;
  overflow: auto;
}
.demo-controls {
  display: flex;
  gap: 10px;
  align-items: center;
  flex-wrap: wrap;
}
.demo-controls label {
  display: flex;
  gap: 4px;
  align-items: center;
  font-size: 11px;
}
.demo-controls select,
.demo-controls > button {
  padding: 3px 5px;
  border: 1px solid var(--border);
  border-radius: 5px;
  background: var(--panel);
}
.demo-isolation,
.demo-receipts {
  font-size: 11px;
  color: var(--text-muted);
  margin: 10px 0;
}
.companion-stage {
  position: relative;
  max-width: 100%;
  height: 520px;
  min-height: 450px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: radial-gradient(ellipse at 90% 10%, #e1e9d6aa, transparent 60%), var(--bg);
}
.companion-anchor {
  position: absolute;
  width: max-content;
}
.anchor-tl {
  left: 8px;
  top: 8px;
}
.anchor-tr {
  right: 8px;
  top: 8px;
}
.anchor-bl {
  left: 8px;
  bottom: 8px;
}
.anchor-br {
  right: 8px;
  bottom: 8px;
}
.companion-stage .companion-panel {
  width: min(296px, var(--companion-space));
}
.demo-receipts li {
  white-space: pre-wrap;
  margin-left: 20px;
}
</style>
