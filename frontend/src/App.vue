<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { host } from './bridge';
import {
  busy,
  celebrating,
  collapse,
  dispatch,
  flushUi,
  generation,
  growth,
  inform,
  initialize,
  isolated,
  message,
  now,
  preferences,
  savingPreferences,
  togglePinned,
  trayAvailable,
  state,
  ui,
} from './store';
import Icon from './components/Icon.vue';
import Todos from './components/Todos.vue';
import Current from './components/Current.vue';
import Timeline from './components/Timeline.vue';
import Trash from './components/Trash.vue';
import Editors from './components/Editors.vue';
import ResourceDialog from './components/ResourceDialog.vue';
import RepeatDialog from './components/RepeatDialog.vue';
import Settings from './components/Settings.vue';
import PlantSprite from './components/PlantSprite.vue';
import Modal from './components/Modal.vue';
import UndoToast from './components/UndoToast.vue';
import SearchPanel from './components/SearchPanel.vue';
import Reminders from './components/Reminders.vue';
import CompanionPanel from './components/CompanionPanel.vue';
import { companionData, flushCompanionDraft } from './companion-state';
import type { SearchResult, SearchScope } from './search';
import { human } from './display';
import type { Owner, Page } from './models';
import {
  afterClose,
  captureFocus,
  editingElement,
  escapeRouter,
  installKeyboardRouter,
  visibleFocusTarget,
} from './keyboard';
const ready = ref(false),
  quitConfirm = ref(false);
const breakNotice = ref<{ kind: string; id: string }>();
const breakPrompt = computed(() => {
  const rest = companionData.value?.breakState;
  if (rest) return { kind: now.value >= rest.endsAt ? 'ended' : 'rest', id: rest.targetId };
  if (breakNotice.value?.kind === 'due' && current.value?.id === breakNotice.value.id)
    return breakNotice.value;
  return undefined;
});
async function companionAction(kind: string, id: string) {
  if (busy.value) return;
  try {
    await flushCompanionDraft();
    await flushUi();
    await host.companionAction(
      generation.value,
      kind,
      id,
      kind === 'end-break' ? companionData.value?.breakState?.startedAt : undefined,
    );
    breakNotice.value = undefined;
  } catch (error) {
    inform(error);
  }
}
const growthTop = ref(0);
let restorePanelFocus = () => {};
let removeKeyboard = () => {};
let removeBrowseLayer = () => {};
let removePanelLayer = () => {};
let removeFind = () => {};
const searching = computed({
  get: () => !!ui.search?.open,
  set: (value) => {
    if (ui.search) ui.search.open = value;
    else ui.search = { open: value, scope: searchScope.value, query: '', includeTrash: false };
  },
});
const searchPanel = ref<InstanceType<typeof SearchPanel>>();
let restoreSearchFocus = () => {};
const searchScope = computed<SearchScope>(() =>
  ui.page === 'todos'
    ? ui.history
      ? 'archive'
      : 'todos'
    : ui.page === 'trash'
      ? 'trash'
      : ui.page === 'current' && ui.allMattersOpen
        ? 'matterNames'
        : 'matters',
);
watch(
  () => [ui.page, ui.history, ui.allMattersOpen],
  () => {
    if (ready.value) searching.value = false;
  },
);
function closeSearch() {
  searching.value = false;
  afterClose(restoreSearchFocus);
}
function openSearch() {
  if (searchScope.value === 'matterNames' && !searching.value) {
    const input = document.querySelector<HTMLInputElement>(
      '[aria-label="全部事项"] input[type="search"]',
    );
    if (input) {
      input.focus();
      input.select();
      return;
    }
  }
  if (ui.search?.scope !== searchScope.value) {
    ui.search = { open: false, scope: searchScope.value, query: '', includeTrash: false };
  }
  if (!searching.value) {
    const active = document.activeElement as HTMLElement | null;
    restoreSearchFocus = captureFocus(
      visibleFocusTarget(active)
        ? active
        : document.querySelector<HTMLElement>('.module-tabs .selected'),
    );
  }
  searching.value = true;
  void nextTick(() => searchPanel.value?.focusQuery());
}
async function locateSearch(result: SearchResult) {
  const snapshot = state.value;
  const exists =
    snapshot &&
    (result.source === 'todo' || result.source === 'archive'
      ? [...snapshot.todos.todos, ...snapshot.todos.archive].some(
          (todo) => todo.id === result.id && !todo.deletedAt,
        )
      : result.source === 'trash'
        ? [...snapshot.todos.todos, ...snapshot.todos.archive].some(
            (todo) => todo.id === result.id && todo.deletedAt,
          ) || snapshot.tracking.trash.some((entry) => entry.id === result.id)
        : snapshot.tracking.activities.some(
            (matter) =>
              matter.id === result.matterId &&
              (!result.sessionId ||
                matter.sessions.some((session) => session.id === result.sessionId)),
          ));
  if (!exists) {
    inform('内容已变化，请重新搜索或选择。');
    return;
  }
  searching.value = false;
  let selector = '';
  if (result.source === 'todo' || result.source === 'archive') {
    page('todos');
    const todo = [...(state.value?.todos.todos || []), ...(state.value?.todos.archive || [])].find(
      (todo) => todo.id === result.id,
    );
    ui.history = result.source === 'archive' || !!todo?.done;
    ui.archiveFrom = ui.archiveTo = '';
    if (!ui.expandedTodos.includes(result.id)) ui.expandedTodos.push(result.id);
    ui.collapsedTodos = ui.collapsedTodos?.filter((id) => id !== result.id);
    ui.expandedTodoNotes = [...new Set([...(ui.expandedTodoNotes || []), result.id])];
    selector = `[data-resource-kind="todo"][data-resource-id="${CSS.escape(result.id)}"]`;
  } else if (result.source === 'trash') {
    page('trash');
    ui.trashFilter = 'all';
    ui.trashFrom = ui.trashTo = '';
    selector = `[data-search-trash-id="${CSS.escape(result.id)}"]`;
  } else if (result.matterId) {
    page('timeline');
    if (ui.statistics) ui.statistics.open = false;
    ui.selectedMatterId = result.matterId;
    ui.selectedSessionId = result.sessionId || null;
    ui.selectedSessionDate = result.date || null;
  }
  await nextTick();
  requestAnimationFrame(() => {
    const target = selector
      ? document.querySelector<HTMLElement>(selector)
      : document.querySelector<HTMLElement>('.timeline-page');
    target?.scrollIntoView({ block: 'center' });
    target
      ?.querySelector<HTMLButtonElement>('.history-entry-title[aria-expanded="false"]')
      ?.click();
    target?.querySelector<HTMLElement>('button,input')?.focus({ preventScroll: true });
  });
}
function updateViewport() {
  const scale = preferences.uiScale / 100;
  document.body.style.zoom = String(scale);
  document.body.style.setProperty('--viewport-width', `${window.innerWidth / scale}px`);
  document.body.style.setProperty('--viewport-height', `${window.innerHeight / scale}px`);
}
function positionGrowth() {
  const strip = document.querySelector('.growth-strip');
  if (strip)
    growthTop.value = strip.getBoundingClientRect().bottom / (preferences.uiScale / 100) + 4;
}
function toggleGrowth() {
  if (!ui.growthOpen)
    restorePanelFocus = captureFocus(document.querySelector<HTMLElement>('.growth-strip'));
  positionGrowth();
  ui.growthOpen = !ui.growthOpen;
  ui.settingsOpen = false;
}
function toggleAppearance() {
  if (!ui.settingsOpen)
    restorePanelFocus = captureFocus(document.querySelector<HTMLElement>('#btnAppearance'));
  ui.settingsOpen = !ui.settingsOpen;
  ui.growthOpen = false;
}
const tabs: { id: Page; name: string; icon: string }[] = [
  { id: 'todos', name: '待办', icon: 'list' },
  { id: 'current', name: '正在做', icon: 'timer' },
  { id: 'timeline', name: '时间轴', icon: 'timeline' },
];
const current = computed(() =>
  state.value?.tracking.activities.find((m) => m.status === 'running'),
);
async function reportLayout() {
  if (!ready.value) return;
  await nextTick();
  const rect = (selector: string) => {
    const element = document.querySelector(selector);
    if (!element) return null;
    const r = element.getBoundingClientRect();
    return {
      x: r.x,
      y: r.y,
      width: r.width,
      height: r.height,
      scrollHeight: element.scrollHeight,
      clientHeight: element.clientHeight,
    };
  };
  await host
    .layout(generation.value, {
      width: window.innerWidth,
      height: window.innerHeight,
      dpr: window.devicePixelRatio,
      uiScale: preferences.uiScale,
      page: ui.page,
      bodyFont: getComputedStyle(document.body).fontSize,
      app: rect('#app'),
      content: rect('.app-content'),
      pageBounds: rect('.module-page'),
      currentCard: rect('.current-card'),
      startForm: rect('.start-activity-form'),
      footer: rect('.app-tools'),
    })
    .catch(() => {});
}
watch(
  () => [ui.page, ui.selectedMatterId, ui.settingsOpen, ui.growthOpen],
  () => void reportLayout(),
);
watch(
  () => preferences.uiScale,
  () => {
    updateViewport();
    positionGrowth();
    void reportLayout();
  },
  { immediate: true, flush: 'sync' },
);
window.addEventListener('resize', () => {
  updateViewport();
  positionGrowth();
  void reportLayout();
});
function page(value: Page) {
  ui.page = value;
  ui.settingsOpen = false;
  ui.growthOpen = false;
  if (value !== 'trash') ui.previousPage = value;
}
function toggleArchive() {
  const returning = ui.page === 'todos' && ui.history;
  page('todos');
  ui.history = !returning;
}
async function quit() {
  try {
    await flushCompanionDraft();
    await flushUi();
    if (current.value) {
      quitConfirm.value = true;
      return;
    }
    await host.quit(generation.value);
  } catch (error) {
    inform(error);
  }
}
async function confirmedQuit() {
  try {
    await flushCompanionDraft();
    await flushUi();
    await host.quit(generation.value);
  } catch (error) {
    inform(error);
  }
}
onMounted(async () => {
  removeKeyboard = installKeyboardRouter();
  removeFind = escapeRouter.registerFind({
    active: () =>
      ready.value &&
      !ui.settingsOpen &&
      !ui.growthOpen &&
      !ui.editor &&
      !ui.resourceDraft &&
      !ui.repeatDraft &&
      !document.querySelector('dialog[open],[role="menu"]') &&
      (!editingElement(document.activeElement) ||
        !!document.activeElement?.closest('.local-search,[aria-label="全部事项"]')),
    focus: openSearch,
  });
  removePanelLayer = escapeRouter.register({
    active: () => !!ui.settingsOpen || !!ui.growthOpen,
    close: () => {
      ui.settingsOpen = false;
      ui.growthOpen = false;
      afterClose(restorePanelFocus);
    },
    priority: 20,
  });
  removeBrowseLayer = escapeRouter.register({
    active: () => ready.value,
    close: () => {
      if (busy.value || savingPreferences.value) return;
      if (document.querySelector('dialog[open],[role="menu"]')) return;
      if (editingElement(document.activeElement)) {
        (document.activeElement as HTMLElement).blur();
        document
          .querySelector<HTMLElement>('.module-tabs .selected')
          ?.focus({ preventScroll: true });
        return;
      }
      void collapse();
    },
  });
  try {
    await initialize();
    ready.value = true;
    await nextTick();
    positionGrowth();
    await document.fonts.ready;
    await Promise.all(Array.from(document.images, (image) => image.decode().catch(() => {})));
    await new Promise<void>((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
    );
    await host.painted(generation.value);
    await reportLayout();
    await host.on('catch:request-quit', () => void quit());
    await host.on('catch:request-collapse', () => void collapse());
    await host.on<{ kind: string; id: string }>('catch:break', ({ payload }) => {
      breakNotice.value = payload;
    });
    await host.on<string>('catch:companion-open', () => {
      ui.companionPanel = 'inbox';
    });
    await host.on<{ kind: string; id?: string }>('catch:companion-action', async ({ payload }) => {
      await companionAction(payload.kind, payload.id || '');
    });
    await host.on('catch:request-layout', () => {
      updateViewport();
      positionGrowth();
      void reportLayout();
    });
    await getCurrentWebview().onDragDropEvent(async (event) => {
      if (event.payload.type !== 'drop') return;
      const point = event.payload.position,
        element = document
          .elementFromPoint(point.x / window.devicePixelRatio, point.y / window.devicePixelRatio)
          ?.closest<HTMLElement>('[data-resource-id]');
      const id = element?.dataset.resourceId || ui.foregroundId;
      if (!id) {
        inform('先选中一项待办或正在做的事项');
        return;
      }
      const owner: Owner = {
        kind: element?.dataset.resourceKind === 'todo' ? 'todo' : 'matter',
        id,
      };
      for (const target of event.payload.paths) {
        try {
          await dispatch('resources', 'attach', {
            owner,
            kind: await hostFileKind(target),
            target,
          });
        } catch (error) {
          inform(error);
          break;
        }
      }
    });
  } catch (error) {
    inform(error);
  }
});
async function hostFileKind(path: string) {
  return host.classify(generation.value, path);
}
function outside(event: PointerEvent) {
  if (document.querySelector('dialog[open]')) return;
  if (ui.settingsOpen && !(event.target as HTMLElement).closest('.settings-panel,#btnAppearance'))
    ui.settingsOpen = false;
  if (ui.growthOpen && !(event.target as HTMLElement).closest('.growth-panel,.growth-strip'))
    ui.growthOpen = false;
}
document.addEventListener('pointerdown', outside);
onBeforeUnmount(() => {
  removeKeyboard();
  removeBrowseLayer();
  removePanelLayer();
  removeFind();
  document.removeEventListener('pointerdown', outside);
});
</script>
<template>
  <header
    class="titlebar"
    @pointerdown="
      !($event.target as HTMLElement).closest('button') && $event.button === 0 && host.drag()
    "
  >
    <div class="titlebar-left">
      <span class="brand-mark"><Icon name="check" /></span><strong class="app-title">Catch</strong>
    </div>
    <div class="titlebar-buttons">
      <button
        class="btn-pin"
        :class="{ active: preferences.pinned }"
        :aria-pressed="preferences.pinned"
        :disabled="savingPreferences"
        v-tooltip="'置顶'"
        aria-label="固定置顶"
        @pointerdown.stop
        @click="togglePinned"
      >
        <Icon name="pin" /></button
      ><button v-tooltip="'最小化'" aria-label="最小化" @pointerdown.stop @click="host.minimize()">
        <Icon name="minus" /></button
      ><button
        v-tooltip="'收起 · Esc（浏览时）'"
        aria-label="收起"
        :disabled="!ready || !!busy || savingPreferences"
        @pointerdown.stop
        @click="collapse"
      >
        <span class="collapse-dot" />
      </button>
    </div>
  </header>
  <nav class="module-tabs" aria-label="功能导航">
    <button
      v-for="tab in tabs"
      :key="tab.id"
      :class="{ selected: ui.page === tab.id }"
      :aria-selected="ui.page === tab.id"
      @click="page(tab.id)"
    >
      <Icon :name="tab.icon" />{{ tab.name
      }}<i v-if="tab.id === 'current' && current" class="nav-dot" />
    </button>
  </nav>
  <div v-if="breakPrompt" class="break-notice" role="status">
    <span>{{
      breakPrompt.kind === 'due'
        ? '休息一下？'
        : breakPrompt.kind === 'ended'
          ? '休息已结束'
          : '休息中'
    }}</span>
    <button
      v-if="breakPrompt.kind === 'due'"
      class="quiet-button"
      @click="companionAction('break', breakPrompt.id)"
    >
      开始休息
    </button>
    <button v-else class="quiet-button" @click="companionAction('end-break', breakPrompt.id)">
      继续原事项
    </button>
  </div>
  <button
    v-if="growth && companionData?.variant !== 'timer'"
    class="growth-strip"
    :class="{ celebrating }"
    v-tooltip="growth.selected ? '查看今日成长' : '选择今天的植物'"
    :aria-expanded="!!ui.growthOpen"
    aria-controls="growthPanel"
    @click="toggleGrowth"
  >
    <PlantSprite :plant="growth.plant" :stage="growth.stage" :size="25" />
    <span class="growth-caption">
      <span
        >今日投入 <strong>{{ human(growth.investedMs) }}</strong></span
      >
      <span v-if="growth.goalMinutes" class="growth-goal">/ {{ growth.goalMinutes }} 分</span>
    </span>
    <span v-if="growth.reached" class="growth-check"><Icon name="check" /></span>
    <span class="spacer" /><Icon name="chevron" />
  </button>
  <div v-if="message || state?.storageBlocked" class="activity-message" role="status">
    <span>{{
      message || (state?.storageBlocked ? '保存状态需要检查，请保留文件并重启。' : '')
    }}</span><button
      v-if="message"
      v-tooltip="'关闭提示'"
      aria-label="关闭提示"
      @click="message = ''"
    >
      ×
    </button>
  </div>
  <UndoToast />
  <main v-if="ready" class="app-content">
    <SearchPanel
      v-if="searching && state"
      ref="searchPanel"
      :snapshot="state"
      :scope="searchScope"
      @close="closeSearch"
      @locate="locateSearch"
    />
    <Todos v-else-if="ui.page === 'todos'" /><Current v-else-if="ui.page === 'current'" /><Timeline
      v-else-if="ui.page === 'timeline'"
    /><Trash v-else />
  </main>
  <div v-else class="empty-state loading">
    {{ message ? '暂时无法加载，请检查上方提示。' : '正在打开…' }}
  </div>
  <footer class="app-tools">
    <div class="app-tools-left">
      <Reminders
        @open="(id) => locateSearch({ key: `todo:${id}`, source: 'todo', id, title: '', text: '' })"
      />
      <CompanionPanel
        @todo="(id) => locateSearch({ key: `todo:${id}`, source: 'todo', id, title: '', text: '' })"
      />
      <button v-tooltip="'搜索当前列表 · Ctrl+F'" aria-label="搜索当前列表" @click="openSearch">
        <Icon name="search" />
      </button>
      <button
        id="btnAppearance"
        v-tooltip="'窗口设置'"
        aria-label="窗口设置"
        :aria-expanded="ui.settingsOpen"
        @click="toggleAppearance"
      >
        <Icon name="sliders" /></button
      ><button
        v-tooltip="'回收站'"
        aria-label="打开回收站"
        :aria-pressed="ui.page === 'trash'"
        @click="
          ui.page === 'trash'
            ? page(ui.previousPage)
            : ((ui.previousPage = ui.page), (ui.page = 'trash'))
        "
      >
        <Icon name="trash" />
      </button>
      <button
        v-if="ui.page === 'todos'"
        v-tooltip="ui.page === 'todos' && ui.history ? '返回待办' : '归档'"
        :aria-label="ui.page === 'todos' && ui.history ? '返回待办' : '归档'"
        :aria-pressed="ui.page === 'todos' && ui.history"
        @click="toggleArchive"
      >
        <Icon name="archive" />
      </button>
    </div>
    <div id="timeline-tools" class="timeline-footer-tools" aria-label="时间轴工具" />
    <span v-if="isolated" class="local-preview" v-tooltip="'使用独立预览数据，不会修改原版记录'"
      >本地预览</span
    ><button v-if="!trayAvailable" @click="quit"><Icon name="power" />退出</button>
  </footer>
  <Settings v-if="ui.settingsOpen && ready" /><Editors /><ResourceDialog /><RepeatDialog />
  <Settings
    v-if="ui.growthOpen && ready"
    id="growthPanel"
    mode="growth"
    :style="{ top: `${growthTop}px`, maxHeight: `calc(100% - ${growthTop + 44}px)` }"
  />
  <Modal v-if="quitConfirm" title="暂停并退出？" @close="quitConfirm = false"
    ><div class="editor-body">
      <p class="confirm-name">{{ current?.name }}</p>
    </div>
    <footer class="editor-buttons">
      <button @click="quitConfirm = false">取消</button
      ><button class="primary" :disabled="!!busy" @click="confirmedQuit">暂停并退出</button>
    </footer></Modal
  >
</template>
<style scoped>
.break-notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 4px 12px;
  font-size: 11px;
  border-bottom: 1px solid var(--border);
}
</style>
