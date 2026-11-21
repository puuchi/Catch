import model from './model.mjs';

const origin = window.location.origin;
const actualStart = Date.now();
const exampleStart = new Date(actualStart);
exampleStart.setHours(16, 20, 0, 0);
const preview = model.createPreview({ now: () => +exampleStart + (Date.now() - actualStart) });
const listeners = new Map();
const send = (type, payload) => window.parent.postMessage({ catchDemo: type, payload }, origin);
const ignore = async () => {};
const acceptance = new URLSearchParams(location.search);
const acceptanceScale = Number(acceptance.get('scale'));
const statisticsScenario = acceptance.get('scenario') === 'statistics';
const remindersScenario = acceptance.get('scenario') === 'reminders';
const reminderNotices = new Map();
let dateMinute = 540;
let openTodoId = null;
function snapshot() {
  const state = preview.snapshot();
  if (remindersScenario) state.tracking.version = 3;
  return state;
}
function reminderView() {
  const todos = snapshot().todos.todos;
  const pending = [];
  for (const todo of todos) {
    if (todo.done || todo.deletedAt || !todo.deadline) continue;
    const key = `${todo.id}:${todo.deadline}`;
    const due = todo.deadline.length === 10 ? +new Date(`${todo.deadline}T${String(Math.floor(dateMinute / 60)).padStart(2, '0')}:${String(dateMinute % 60).padStart(2, '0')}:00`) : Date.parse(todo.deadline);
    if (due > preview.demo.now()) continue;
    if (!reminderNotices.has(key)) reminderNotices.set(key, { todoId: todo.id, deadline: todo.deadline, deliveredAt: preview.demo.now(), dismissed: false, until: null });
    const notice = reminderNotices.get(key);
    if (!notice.dismissed && (!notice.until || notice.until <= preview.demo.now())) pending.push({ ...notice, title: todo.text, systemConfirmed: false, notificationError: '浏览器隔离演示不发送系统通知' });
  }
  return { enabled: remindersScenario, dateMinute, pending, error: null, openTodoId };
}

function emit(event, payload) {
  for (const listener of listeners.get(event) || []) listener({ payload });
}

function tick() {
  const growth = preview.growth();
  emit('catch:tick', { now: preview.demo.now(), growth, celebrate: false });
  if (remindersScenario) emit('catch:reminders', reminderView());
  send('activity', { growth, running: !!preview.demo.current, repeatDue: !!preview.repeatDue() });
}

window.addEventListener('message', (event) => {
  if (event.origin !== origin || event.source !== window.parent) return;
  const { catchDemo, payload } = event.data || {};
  if (catchDemo === 'page') {
    const label = { todos: '待办', current: '正在做', timeline: '时间轴' }[payload];
    const tab = [...document.querySelectorAll('.module-tabs button')].find(
      (item) => item.textContent.trim() === label,
    );
    tab?.click();
    tab?.focus();
  }
  if (catchDemo === 'growth') {
    const strip = document.querySelector('.growth-strip');
    if (strip?.getAttribute('aria-expanded') === 'false') strip.click();
    strip?.focus();
  }
  if (catchDemo === 'advance-growth') {
    preview.demo.simulateGrowth();
    tick();
  }
  if (catchDemo === 'advance-repeat') {
    emit('catch:state', preview.simulateRepeat());
    tick();
  }
});

export const host = {
  boot: async () => ({
    generation: 1,
    state: snapshot(),
    growth: preview.growth(),
    now: preview.demo.now(),
    ui: {
      foregroundId: preview.demo.focusId, timelineDate: preview.demo.today,
      ...(statisticsScenario ? { page: 'timeline', statistics: { open: true, from: preview.demo.today, to: preview.demo.today } } : {}),
    },
    preferences: { transparency: 0, pinned: true, uiScale: [100,115,130,150].includes(acceptanceScale) ? acceptanceScale : 115 },
    isolated: false,
  }),
  command: async (_generation, group, command) => {
    const reply = preview.command(group, command);
    if (remindersScenario) reply.state.tracking.version = 3;
    tick();
    return reply;
  },
  on: async (event, listener) => {
    const list = listeners.get(event) || new Set();
    listeners.set(event, list);
    list.add(listener);
    return () => list.delete(listener);
  },
  reminderState: async () => reminderView(),
  reminderSettings: async (_generation, minute) => { if (!Number.isInteger(minute) || minute < 0 || minute >= 1440) throw Error('提醒时间无效'); dateMinute = minute; return reminderView(); },
  reminderAction: async (_generation, id, deadline, action) => {
    if (action === 'opened') { openTodoId = null; return reminderView(); }
    const notice = reminderView().pending.find((item) => item.todoId === id && item.deadline === deadline);
    if (!notice) throw Error('提醒已失效');
    const original = reminderNotices.get(`${id}:${deadline}`);
    if (action === 'open') openTodoId = id;
    else if (action === 'dismiss') original.dismissed = true;
    else if (['10', '30', '60'].includes(action)) original.until = preview.demo.now() + Number(action) * 60_000;
    else throw Error('提醒操作无效');
    return reminderView();
  },
  layout: ignore,
  painted: async () => { tick(); send('ready'); },
  stash: ignore,
  preferences: ignore,
  backupStatus: async () => ({ directory: '浏览器演示（无本机数据目录）', isolated: true, latest: null }),
  backup: async () => { throw Error('浏览器演示不创建真实备份，请在桌面版操作'); },
  exportBackup: async () => { throw Error('浏览器演示不导出真实备份，请在桌面版操作'); },
  restoreBackup: async () => { throw Error('浏览器演示不恢复真实数据，请在桌面版操作'); },
  openDataDirectory: async () => { throw Error('浏览器演示没有本机数据目录'); },
  collapse: async () => { send('collapse'); return false; },
  minimize: async () => send('collapse'),
  drag: ignore,
  quit: async () => {
    preview.demo.tracking.pause();
    emit('catch:state', preview.snapshot());
    tick();
    send('collapse');
  },
  pick: async (_generation, kind) => kind === 'folder'
    ? ['C:\\社区书架\\归还记录']
    : ['C:\\社区书架\\开放时间.pdf'],
  open: async (_generation, owner, id) => {
    const resource = preview.resources(owner.id).find((item) => item.id === id);
    if (resource?.kind === 'web') {
      const url = new URL(resource.target);
      if (url.protocol === 'https:' || url.protocol === 'http:') window.open(url.href, '_blank', 'noopener,noreferrer');
    } else if (resource) {
      emit('catch:error', '这是演示资料。桌面版可打开本机文件。');
    }
  },
};

const interval = window.setInterval(tick, 1000);
window.addEventListener('pagehide', () => window.clearInterval(interval), { once: true });
