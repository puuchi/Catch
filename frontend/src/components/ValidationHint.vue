<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from 'vue';
import { escapeRouter } from '../keyboard';
const props = defineProps<{ message: string }>();
const emit = defineEmits<{ dismiss: [] }>();
const root = ref<HTMLElement>();
let unregister: (() => void) | undefined;
const dismiss = (event: PointerEvent) => {
  if (!root.value?.parentElement?.contains(event.target as Node)) emit('dismiss');
};
onMounted(() => {
  unregister = escapeRouter.register({
    active: () => !!props.message && !!root.value?.parentElement?.contains(document.activeElement),
    close: () => emit('dismiss'),
    priority: 40,
  });
  document.addEventListener('pointerdown', dismiss, true);
});
onBeforeUnmount(() => {
  unregister?.();
  document.removeEventListener('pointerdown', dismiss, true);
});
</script>
<template>
  <span ref="root" v-if="message" class="validation-hint" role="alert">{{ message }}</span>
</template>
