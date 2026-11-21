<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, useId } from 'vue';
import Icon from './Icon.vue';
import { afterClose, captureFocus, escapeRouter } from '../keyboard';
defineProps<{ title: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const titleId = useId();
const restoreFocus = captureFocus();
let unregister = () => {};
onMounted(() => {
  dialog.value?.showModal();
  unregister = escapeRouter.register({
    active: () => !!dialog.value?.open,
    close: () => emit('close'),
    priority: 100,
    modal: true,
    root: () => dialog.value,
  });
});
onBeforeUnmount(() => {
  unregister();
  dialog.value?.close();
  afterClose(restoreFocus);
});
</script>
<template>
  <dialog
    ref="dialog"
    class="modal"
    :aria-labelledby="titleId"
    @cancel.prevent
    @click="$event.target === dialog && emit('close')"
  >
    <div class="modal-card">
      <header class="editor-heading">
        <strong :id="titleId">{{ title }}</strong><button
          type="button"
          class="icon-button"
          v-tooltip="'关闭 · Esc'"
          aria-label="关闭"
          @click="emit('close')"
        >
          <Icon name="close" />
        </button>
      </header>
      <slot />
    </div>
  </dialog>
</template>
