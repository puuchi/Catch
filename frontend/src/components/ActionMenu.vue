<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import Icon from './Icon.vue';
import { applicationScale } from '../ui-scale';
import {
  afterClose,
  captureFocus,
  escapeRouter,
  rememberFocus,
  visibleFocusTarget,
} from '../keyboard';

const props = defineProps<{
  items: { id: string; label: string; icon: string; disabled?: boolean; danger?: boolean }[];
  x: number;
  y: number;
  trigger?: HTMLElement;
  label: string;
}>();
const emit = defineEmits<{ select: [id: string]; close: [] }>();
const menu = ref<HTMLElement>();
const restoreFocus = captureFocus(props.trigger);
let unregister = () => {};
let forgetFocus = () => {};
let restoreOnClose = true;
const position = ref({
  left: `${props.x / applicationScale()}px`,
  top: `${props.y / applicationScale()}px`,
});

function close(restoreFocus = false) {
  restoreOnClose = restoreFocus;
  emit('close');
}
function outside(event: PointerEvent) {
  if (!menu.value?.contains(event.target as Node)) close();
}
function key(event: KeyboardEvent) {
  if (event.key === 'Tab') {
    event.preventDefault();
    close(true);
    return;
  }
  if (!['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key))
    return;
  event.preventDefault();
  const buttons = Array.from(
    menu.value?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') || [],
  );
  if (!buttons.length) return;
  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  let index = current;
  if (event.key === 'Home') index = 0;
  else if (event.key === 'End') index = buttons.length - 1;
  else {
    const direction = ['ArrowDown', 'ArrowRight'].includes(event.key) ? 1 : -1;
    index = (current + direction + buttons.length) % buttons.length;
  }
  buttons[index]?.focus();
}
function dismiss() {
  close();
}
function select(id: string) {
  if (visibleFocusTarget(props.trigger)) props.trigger.focus({ preventScroll: true });
  emit('select', id);
  emit('close');
}
onMounted(async () => {
  unregister = escapeRouter.register({
    active: () => !!menu.value?.isConnected,
    close: () => close(true),
    priority: 100,
  });
  if (menu.value) forgetFocus = rememberFocus(menu.value, props.trigger);
  await nextTick();
  const rect = menu.value?.getBoundingClientRect();
  if (rect) {
    const scale = applicationScale();
    // Pointer/DOM rects use viewport pixels; fixed offsets live inside body zoom.
    position.value = {
      left: `${Math.max(8, Math.min(props.x / scale, (window.innerWidth - rect.width) / scale - 8))}px`,
      top: `${Math.max(8, Math.min(props.y / scale, (window.innerHeight - rect.height) / scale - 8))}px`,
    };
  }
  menu.value
    ?.querySelector<HTMLButtonElement>('button:not(:disabled)')
    ?.focus({ preventScroll: true });
  document.addEventListener('pointerdown', outside);
  window.addEventListener('resize', dismiss);
  window.addEventListener('scroll', dismiss, true);
});
onBeforeUnmount(() => {
  unregister();
  forgetFocus();
  if (restoreOnClose) afterClose(restoreFocus);
  document.removeEventListener('pointerdown', outside);
  window.removeEventListener('resize', dismiss);
  window.removeEventListener('scroll', dismiss, true);
});
</script>

<template>
  <Teleport to="body">
    <div
      ref="menu"
      class="action-menu"
      role="menu"
      :aria-label="label"
      :style="position"
      @keydown="key"
      @contextmenu.prevent
    >
      <button
        v-for="item in items"
        :key="item.id"
        type="button"
        class="icon-button"
        :class="{ 'action-menu-danger': item.danger }"
        role="menuitem"
        v-tooltip="`${item.label}（Esc 关闭菜单）`"
        :aria-label="item.label"
        :disabled="item.disabled"
        @click="select(item.id)"
      >
        <Icon :name="item.icon" />
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
.action-menu {
  position: fixed;
  z-index: 100;
  display: flex;
  gap: 3px;
  padding: 5px;
  border: 1px solid #d6dfc9;
  border-radius: 9px;
  background: #fffef9;
  box-shadow: 0 7px 20px #25332d20;
}
.action-menu .icon-button {
  width: 30px;
  height: 30px;
}
.action-menu-danger {
  color: var(--urgent);
}
</style>
