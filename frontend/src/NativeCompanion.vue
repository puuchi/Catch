<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import CompactCompanion from './components/CompactCompanion.vue';
import type { CompanionAction, CompanionTask } from './companion';
import type { Snapshot, GrowthView } from './models';
import { duration, foreground, pausedMatters } from './display';
import {
  acceptCompanion,
  changeCompanion,
  collectCompanionDraft,
  companionData,
  companionDraft,
  companionError,
  editCompanionDraft,
  flushCompanionDraft,
  loadCompanion,
} from './companion-state';
interface Boot {
  generation: number;
  state: Snapshot;
  now: number;
  uiScale: number;
  edge: 'tl' | 'tr' | 'bl' | 'br';
  mode: string;
  breakDue: string | null;
  foregroundId: string | null;
  growth: GrowthView;
}
const generation = Number(new URLSearchParams(location.search).get('generation'));
const boot = shallowRef<Boot>();
const now = ref(Date.now());
const quoteIndex = ref(0);
const component = ref<InstanceType<typeof CompactCompanion>>();
const localError = ref('');
let stops: (() => void)[] = [];
let seenMode = '';
let moving = Promise.resolve();
let dragging = false;
function viewport() {
  const scale = (boot.value?.uiScale || 100) / 100;
  document.body.style.setProperty('--native-width', `${window.innerWidth / scale}px`);
  document.body.style.setProperty('--native-height', `${window.innerHeight / scale}px`);
}
const foregroundMatter = computed(() =>
  foreground(
    (boot.value?.state.tracking.activities || []).filter((m) => m.status !== 'completed'),
    companionData.value?.breakState?.targetId || boot.value?.foregroundId || null,
  ),
);
const tasks = computed<CompanionTask[]>(() => {
  const rows = boot.value?.state.tracking.activities || [];
  const selected = foregroundMatter.value;
  return [...(selected ? [selected] : []), ...pausedMatters(rows, selected?.id)].map((m) => ({
    id: m.id,
    title: m.name,
    status:
      companionData.value?.breakState?.targetId === m.id
        ? 'rest'
        : (m.status as 'running' | 'paused'),
    sessionMs: duration({ segments: m.sessions?.at(-1)?.segments || [] }, now.value),
    totalMs: duration(m, now.value),
  }));
});
const current = computed(() => tasks.value.find((t) => t.id === foregroundMatter.value?.id));
const quote = computed(() =>
  companionData.value?.quotesEnabled
    ? companionData.value.quotes.filter((q) => q.enabled)[
        quoteIndex.value % Math.max(1, companionData.value.quotes.filter((q) => q.enabled).length)
      ]?.text
    : undefined,
);
const ended = computed(
  () => !!companionData.value?.breakState && now.value >= companionData.value.breakState.endsAt,
);
async function command(action: CompanionAction) {
  await flushCompanionDraft();
  if (action.kind === 'note') await collectCompanionDraft();
  else
    await invoke('companion_action', {
      generation,
      kind:
        action.kind === 'resume' && current.value?.status === 'rest' ? 'end-break' : action.kind,
      id: action.id,
      startedAt: companionData.value?.breakState?.startedAt,
    });
}
async function close() {
  try {
    await flushCompanionDraft();
    await invoke('companion_close', { generation });
  } catch (e) {
    localError.value = String(e);
    await component.value?.openNote();
  }
}
async function expand() {
  try {
    await flushCompanionDraft();
    await invoke('companion_open_main', { generation });
  } catch (e) {
    localError.value = String(e);
  }
}
async function quit() {
  try {
    await flushCompanionDraft();
    await invoke('companion_quit', { generation });
  } catch (e) {
    localError.value = String(e);
  }
}
async function rest() {
  if (!current.value) return;
  try {
    await flushCompanionDraft();
    await invoke('companion_action', { generation, kind: 'break', id: current.value.id });
  } catch (e) {
    localError.value = String(e);
  }
}
function move(dx: number, dy: number) {
  dragging = true;
  moving = moving
    .then(() => invoke<void>('companion_move', { generation, dx, dy }))
    .catch((e) => {
      localError.value = String(e);
    });
}
async function finishDrag() {
  await moving;
  dragging = false;
  await close();
}
async function apply(value: Boot) {
  boot.value = value;
  now.value = value.now;
  document.body.style.zoom = String(value.uiScale / 100);
  viewport();
  if (value.mode !== seenMode) {
    seenMode = value.mode;
    await nextTick();
    if (value.mode === 'note') await component.value?.openNote();
    else if (value.mode === 'tasks') await component.value?.openTasks();
    else await component.value?.reveal();
  }
}
onMounted(async () => {
  window.addEventListener('resize', viewport);
  try {
    stops.push(await listen<Boot>('catch:companion-state', (event) => void apply(event.payload)));
    stops.push(
      await listen<number>('catch:companion-tick', (event) => {
        now.value = event.payload;
      }),
    );
    stops.push(
      await listen('catch:companion-data', (event) =>
        acceptCompanion(event.payload as NonNullable<typeof companionData.value>),
      ),
    );
    stops.push(await listen('catch:companion-blur', () => void close()));
    stops.push(await listen('catch:companion-request-expand', () => void expand()));
    stops.push(await listen('catch:companion-request-quit', () => void quit()));
    stops.push(
      await listen<{ kind: string; id: string }>('catch:break', () => {
        void component.value?.reveal();
      }),
    );
    await loadCompanion(generation);
    await apply(await invoke<Boot>('companion_boot', { generation }));
    await nextTick();
    await invoke('companion_ready', { generation });
  } catch (e) {
    localError.value = String(e);
  }
});
onBeforeUnmount(() => {
  stops.forEach((stop) => stop());
  window.removeEventListener('resize', viewport);
});
</script>
<template>
  <main v-if="boot" class="native-companion" :class="`native-${boot.edge}`">
    <CompactCompanion
      ref="component"
      :current="current"
      :tasks="tasks.filter((t) => t.id !== current?.id)"
      :variant="companionData?.variant"
      :plant="boot.growth.plant"
      :stage="boot.growth.stage"
      :edge="boot.edge"
      :draft="companionDraft"
      :quote="quote"
      :command="command"
      :break-due="boot.breakDue === current?.id"
      :break-ended="ended"
      @update:draft="editCompanionDraft"
      @expand="expand"
      @move="move"
      @drag-end="finishDrag"
      @rest="rest"
      @quote-next="quoteIndex++"
      @visibility="
        (value) => {
          if (!value && !dragging) void close();
        }
      "
      @exit="quit"
    />
    <p v-if="localError || companionError" class="native-error" role="alert">
      {{ localError || companionError }}
    </p>
  </main>
  <p v-else-if="localError" class="native-error" role="alert">{{ localError }}</p>
</template>
<style>
html,
body,
#app {
  background: transparent !important;
  border: 0;
  border-radius: 0;
  overflow: hidden;
}
.native-companion {
  position: absolute;
  left: 8px;
  top: 8px;
  width: calc(var(--native-width) - 16px);
  height: calc(var(--native-height) - 16px);
  --companion-height: calc(var(--native-height) - 100px);
  display: flex;
  align-items: flex-start;
  pointer-events: none;
}
.native-companion .companion-panel {
  width: min(296px, calc(var(--native-width) - 16px));
}
.native-companion > .compact-companion {
  pointer-events: auto;
}
.native-bl,
.native-br {
  align-items: flex-end;
}
.native-tr,
.native-br {
  justify-content: flex-end;
}
.native-error {
  position: absolute;
  left: 8px;
  right: 8px;
  bottom: 90px;
  background: var(--panel);
  color: var(--mac-red);
  padding: 6px;
  font-size: 11px;
  pointer-events: auto;
}
</style>
