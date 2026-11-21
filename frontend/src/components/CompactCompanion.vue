<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import Icon from './Icon.vue';
import PlantSprite from './PlantSprite.vue';
import type { Plant } from '../models';
import { companionTime, submitsNote, type CompanionAction, type CompanionTask } from '../companion';
const props = withDefaults(
  defineProps<{
    current?: CompanionTask;
    tasks: CompanionTask[];
    variant?: 'plant' | 'timer';
    edge?: 'tl' | 'tr' | 'bl' | 'br';
    draft: string;
    quote?: string;
    breakDue?: boolean;
    breakEnded?: boolean;
    plant?: Plant;
    stage?: number;
    command: (action: CompanionAction) => Promise<void>;
  }>(),
  { variant: 'plant', edge: 'br', plant: 'sprout', stage: 2 },
);
const emit = defineEmits<{
  'update:draft': [value: string];
  expand: [];
  exit: [];
  move: [dx: number, dy: number];
  visibility: [visible: boolean];
  rest: [];
  'drag-end': [];
  'quote-next': [];
}>();
const root = ref<HTMLElement>();
const note = ref<HTMLTextAreaElement>();
const mode = ref<'view' | 'tasks' | 'note' | 'quote'>('view');
const visible = ref(false);
watch(visible, (value) => emit('visibility', value));
const busy = ref(false);
const error = ref('');
const notice = ref('');
const composing = ref(false);
let compositionEnded = -Infinity;
let hoverTimer: ReturnType<typeof setTimeout> | undefined;
let noticeTimer: ReturnType<typeof setTimeout> | undefined;
let pointer: { x: number; y: number } | undefined;
let dragged = false;
function compositionStart() {
  composing.value = true;
}
function compositionEnd() {
  composing.value = false;
  compositionEnded = performance.now();
}
const status = computed(() =>
  !props.current
    ? '暂无事项'
    : { running: '正在投入', paused: '已暂停', rest: '休息中' }[props.current.status],
);
function reveal() {
  clearTimeout(hoverTimer);
  hoverTimer = setTimeout(() => {
    visible.value = true;
  }, 220);
}
function leave() {
  clearTimeout(hoverTimer);
  if (mode.value === 'view' && !root.value?.contains(document.activeElement)) visible.value = false;
}
async function open(value: typeof mode.value) {
  if (busy.value) return;
  mode.value = value;
  visible.value = true;
  error.value = '';
  notice.value = '';
  if (value === 'note') {
    await nextTick();
    note.value?.focus();
  }
}
function close() {
  if (busy.value) return;
  clearTimeout(hoverTimer);
  mode.value = 'view';
  visible.value = false;
}
function outside(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) close();
}
async function run(action: CompanionAction) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  notice.value = '';
  try {
    await props.command(action);
    if (action.kind === 'note') {
      if (props.draft === action.text) emit('update:draft', '');
      mode.value = 'view';
      visible.value = false;
      notice.value = '已收集';
      clearTimeout(noticeTimer);
      noticeTimer = setTimeout(() => {
        notice.value = '';
      }, 2200);
    } else {
      mode.value = 'view';
      visible.value = true;
    }
  } catch (failure) {
    error.value = failure instanceof Error ? failure.message : String(failure);
  } finally {
    busy.value = false;
  }
}
function saveNote() {
  if (props.draft.trim()) void run({ kind: 'note', text: props.draft });
}
function noteKey(event: KeyboardEvent) {
  if (submitsNote(event, composing.value || performance.now() - compositionEnded < 80)) {
    event.preventDefault();
    saveNote();
  }
}
function key(event: KeyboardEvent) {
  if (
    event.key !== 'Escape' ||
    event.isComposing ||
    event.keyCode === 229 ||
    composing.value ||
    performance.now() - compositionEnded < 80
  )
    return;
  event.preventDefault();
  event.stopPropagation();
  if (!event.repeat) {
    close();
    root.value?.querySelector<HTMLButtonElement>('.companion-body')?.focus();
    clearTimeout(hoverTimer);
  }
}
function begin(event: PointerEvent) {
  if (event.button !== 0) return;
  pointer = { x: event.clientX, y: event.clientY };
  dragged = false;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}
function move(event: PointerEvent) {
  if (!pointer) return;
  const dx = event.clientX - pointer.x,
    dy = event.clientY - pointer.y;
  if (!dragged && Math.hypot(dx, dy) < 5) return;
  dragged = true;
  close();
  emit('move', dx, dy);
  pointer = { x: event.clientX, y: event.clientY };
}
function finishDrag() {
  pointer = undefined;
  if (dragged) emit('drag-end');
}
defineExpose({
  openNote: () => open('note'),
  openTasks: () => open('tasks'),
  reveal: () => open('view'),
  close,
});
onMounted(() => document.addEventListener('pointerdown', outside, true));
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', outside, true);
  clearTimeout(hoverTimer);
  clearTimeout(noticeTimer);
});
</script>
<template>
  <div
    ref="root"
    class="compact-companion"
    :class="[`edge-${edge}`, { 'has-panel': visible }]"
    @pointerenter="reveal"
    @pointerleave="leave"
    @keydown="key"
  >
    <button
      class="companion-body"
      :aria-label="`打开 Catch · ${status}`"
      @focus="reveal"
      @keydown.down.prevent="visible = true"
      @click="!dragged && emit('expand')"
      @pointerdown="begin"
      @pointermove="move"
      @pointerup="finishDrag"
      @pointercancel="finishDrag"
    >
      <PlantSprite v-if="variant === 'plant'" :plant="plant" :stage="stage" :size="48" />
      <span v-else class="companion-dial"
        ><Icon name="timer" /><strong>{{ companionTime(current?.sessionMs || 0) }}</strong></span
      >
      <span class="companion-base-status">{{ status }}</span>
    </button>
    <span v-if="notice" class="companion-notice" role="status">{{ notice }}</span>
    <section v-if="visible" class="companion-panel" aria-label="Catch 浮窗面板">
      <header class="companion-header">
        <span>{{ status }}</span><button
          class="icon-button"
          aria-label="收起浮窗面板"
          v-tooltip="'收起 · Esc'"
          @click="close"
        >
          <Icon name="close" />
        </button>
      </header>
      <div v-if="breakDue || breakEnded" class="companion-times">
        <small>{{
          breakEnded ? '休息结束，准备好后继续' : '投入一段时间了，要休息一下吗？'
        }}</small>
        <button v-if="breakDue" class="quiet-button" :disabled="busy" @click="emit('rest')">
          休息
        </button>
      </div>
      <strong class="companion-title" v-tooltip="current?.title || ''">{{
        current?.title || '准备好时再开始'
      }}</strong>
      <div class="companion-times">
        <strong>本次 {{ companionTime(current?.sessionMs || 0) }}</strong
        ><span>累计 {{ companionTime(current?.totalMs || 0) }}</span>
      </div>
      <div class="companion-toolbar">
        <button
          v-if="current"
          class="icon-button"
          :disabled="busy"
          :aria-label="current.status === 'running' ? '暂停当前事项' : '继续当前事项'"
          v-tooltip="current.status === 'running' ? '暂停' : '继续'"
          @click="run({ kind: current.status === 'running' ? 'pause' : 'resume', id: current.id })"
        >
          <Icon :name="current.status === 'running' ? 'pause' : 'play'" />
        </button>
        <button
          class="icon-button"
          :disabled="busy || mode === 'note'"
          aria-label="切换事项"
          :aria-pressed="mode === 'tasks'"
          v-tooltip="'切换事项'"
          @click="open('tasks')"
        >
          <Icon name="list" />
        </button>
        <button
          class="icon-button"
          :disabled="busy"
          aria-label="速记"
          :aria-pressed="mode === 'note'"
          v-tooltip="draft ? '速记 · 有未保存草稿' : '速记'"
          @click="open('note')"
        >
          <Icon name="edit" /><i v-if="draft" class="draft-dot" />
        </button>
        <button
          v-if="quote"
          class="icon-button"
          :disabled="busy || mode === 'note'"
          aria-label="查看语录"
          :aria-pressed="mode === 'quote'"
          v-tooltip="'查看语录'"
          @click="open('quote')"
        >
          <Icon name="info" />
        </button>
        <span class="companion-spacer" /><button
          class="icon-button"
          aria-label="打开主界面"
          v-tooltip="'打开主界面'"
          @click="emit('expand')"
        >
          <Icon name="arrow" /></button
        ><button
          class="icon-button"
          aria-label="退出 Catch"
          v-tooltip="'退出'"
          @click="emit('exit')"
        >
          <Icon name="power" />
        </button>
      </div>
      <div v-if="mode === 'tasks'" class="companion-tasks" aria-label="切换事项列表">
        <p v-if="!tasks.length" class="companion-empty">没有后台事项</p>
        <button
          v-for="task in tasks"
          :key="task.id"
          class="companion-task"
          :disabled="busy || task.id === current?.id"
          :aria-label="`继续：${task.title}`"
          @click="run({ kind: 'switch', id: task.id })"
        >
          <span>{{ task.title }}</span><small
            >{{
              task.id === current?.id
                ? '当前事项'
                : task.status === 'paused'
                  ? '已暂停'
                  : task.status === 'rest'
                    ? '休息中'
                    : '正在投入'
            }}
            · {{ companionTime(task.totalMs) }}</small
          >
        </button>
      </div>
      <div v-else-if="mode === 'note'" class="companion-note">
        <textarea
          ref="note"
          :value="draft"
          aria-label="速记内容"
          placeholder="记下一点想法…"
          :readonly="busy"
          rows="3"
          @input="emit('update:draft', ($event.target as HTMLTextAreaElement).value)"
          @compositionstart="compositionStart"
          @compositionend="compositionEnd"
          @keydown="noteKey"
        />
        <div class="note-save">
          <small>Enter 保存 · Shift+Enter 换行</small
          ><button :disabled="busy || !draft.trim()" @click="saveNote">
            {{ busy ? '保存中…' : '保存' }}
          </button>
        </div>
      </div>
      <div v-else-if="mode === 'quote'">
        <blockquote class="companion-quote">{{ quote }}</blockquote>
        <button
          class="icon-button"
          aria-label="换一句"
          v-tooltip="'换一句'"
          @click="emit('quote-next')"
        >
          <Icon name="repeat" />
        </button>
      </div>
      <p v-if="error" class="companion-error" role="alert">{{ error }}</p>
    </section>
  </div>
</template>
<style scoped>
.compact-companion {
  position: relative;
  width: max-content;
  max-width: 100%;
  font-size: 12px;
  color: var(--text);
}
.companion-body {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  min-width: 58px;
  padding: 3px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 14px;
  touch-action: none;
}
.companion-base-status {
  font-size: 9px;
  color: var(--text-muted);
}
.companion-dial {
  display: flex;
  align-items: center;
  gap: 4px;
  font-variant-numeric: tabular-nums;
}
.companion-panel {
  position: absolute;
  z-index: 2;
  width: min(296px, calc(100vw - 16px));
  max-height: min(calc(100vh - 100px), var(--companion-height, 100vh));
  overflow-y: auto;
  padding: 9px 10px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 12px;
  box-shadow: 0 5px 18px #25332d20;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.edge-tl .companion-panel,
.edge-tr .companion-panel {
  top: 100%;
  padding-top: 9px;
}
.edge-bl .companion-panel,
.edge-br .companion-panel {
  bottom: 100%;
}
.edge-tl .companion-panel,
.edge-bl .companion-panel {
  left: 0;
}
.edge-tr .companion-panel,
.edge-br .companion-panel {
  right: 0;
}
.companion-header,
.companion-times,
.companion-toolbar,
.note-save {
  display: flex;
  align-items: center;
  gap: 6px;
}
.companion-header {
  justify-content: space-between;
  font-size: 10px;
  color: var(--text-muted);
}
.companion-title {
  flex-shrink: 0;
  font-size: 12px;
  line-height: 1.5;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.companion-times {
  flex-wrap: wrap;
  font-variant-numeric: tabular-nums;
}
.companion-times > span {
  font-size: 10px;
  color: var(--text-muted);
}
.companion-toolbar {
  border-top: 1px solid var(--border);
  padding-top: 5px;
  flex-wrap: wrap;
}
.companion-toolbar .icon-button {
  position: relative;
  flex: none;
}
.companion-spacer {
  flex: 1;
}
.draft-dot {
  position: absolute;
  right: 2px;
  top: 2px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--accent);
}
.companion-tasks {
  flex: 0 1 auto;
  min-height: 48px;
  max-height: 144px;
  overflow: auto;
}
.companion-task {
  display: flex;
  flex-direction: column;
  text-align: left;
  width: 100%;
  height: 48px;
  justify-content: center;
  gap: 2px;
  padding: 4px 5px;
  border-top: 1px solid var(--border);
}
.companion-task > span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100%;
}
.companion-task small,
.note-save small,
.companion-empty {
  font-size: 10px;
  color: var(--text-muted);
}
.companion-note textarea {
  display: block;
  resize: vertical;
  width: 100%;
  min-height: 66px;
  max-height: 160px;
}
.note-save {
  justify-content: space-between;
  flex-wrap: wrap;
  margin-top: 4px;
}
.companion-quote {
  font-size: 11px;
  color: var(--text-muted);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  max-height: 90px;
  overflow: auto;
}
.companion-error {
  color: var(--urgent);
  font-size: 10px;
  overflow-wrap: anywhere;
}
.companion-notice {
  position: absolute;
  bottom: 100%;
  right: 0;
  background: var(--panel);
  padding: 3px 7px;
  border-radius: 6px;
  font-size: 10px;
  white-space: nowrap;
}
</style>
