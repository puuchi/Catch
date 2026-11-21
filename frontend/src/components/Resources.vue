<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { afterClose, captureFocus, escapeRouter } from '../keyboard';
import Icon from './Icon.vue';
import ActionMenu from './ActionMenu.vue';
import Modal from './Modal.vue';
import { host } from '../bridge';
import { busy, dispatch, generation, inform, state, ui } from '../store';
import { effectiveResources, linkedSource } from '../resource-links';
import type { Owner, Resource, ResourceKind } from '../models';
const props = withDefaults(
  defineProps<{ owner: Owner; resources?: Resource[]; readonly?: boolean; compact?: boolean }>(),
  {
    resources: () => [],
    readonly: false,
    compact: false,
  },
);
const container = ref<HTMLElement>();
const source = computed(() => linkedSource(state.value, props.owner));
const rows = computed(() => effectiveResources(state.value, props.owner, props.resources));
const onlyHere = ref(false);
const unlinking = ref(false);
function ownerOf(resource: Resource): Owner {
  return rows.value.find((row) => row.resource === resource)?.owner || props.owner;
}
const key = computed(() => `${props.owner.kind}:${props.owner.id}`),
  expanded = computed({
    get: () => ui.expandedResources?.includes(key.value) || false,
    set: (value) => {
      ui.expandedResources = value
        ? [...(ui.expandedResources || []).filter((id) => id !== key.value), key.value]
        : (ui.expandedResources || []).filter((id) => id !== key.value);
    },
  }),
  adding = ref(false),
  menu = ref<{ resource: Resource; x: number; y: number; trigger?: HTMLElement } | null>(null);
let unregister = () => {};
watch(
  adding,
  (opened) => {
    unregister();
    if (opened)
      unregister = escapeRouter.register({
        active: () => adding.value,
        priority: 30,
        close: () => {
          const restore = captureFocus(
            container.value?.querySelector<HTMLElement>('.resource-add'),
          );
          adding.value = false;
          afterClose(restore);
        },
      });
  },
  { flush: 'sync' },
);
onBeforeUnmount(() => unregister());
function showMenu(event: MouseEvent, resource: Resource) {
  if (props.readonly) return;
  event.preventDefault();
  const row = (event.currentTarget as HTMLElement).closest('.resource-row');
  const trigger = row?.querySelector<HTMLElement>('.resource-menu-button') || undefined;
  const rect = trigger?.getBoundingClientRect();
  menu.value = {
    resource,
    x: event.type === 'contextmenu' ? event.clientX : rect?.left || 0,
    y: event.type === 'contextmenu' ? event.clientY : rect?.bottom || 0,
    trigger,
  };
}
function menuKey(event: KeyboardEvent, resource: Resource) {
  if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
    event.preventDefault();
    (event.currentTarget as HTMLElement)
      .querySelector<HTMLButtonElement>('.resource-menu-button')
      ?.click();
  }
}
function menuAction(id: string) {
  const resource = menu.value?.resource;
  if (!resource) return;
  if (id === 'modify') void pick(resource.kind, resource);
  if (id === 'remove') void remove(resource);
}
async function pick(kind: ResourceKind, resource?: Resource) {
  adding.value = false;
  if (kind === 'web' || resource) {
    ui.resourceDraft = {
      owner: resource ? ownerOf(resource) : props.owner,
      kind,
      mode: resource ? 'relocate' : source.value && onlyHere.value ? 'attach-local' : 'attach',
      id: resource?.id,
      target: resource?.target || '',
      title: resource?.title || '',
    };
    return;
  }
  try {
    const paths = await host.pick(generation.value, kind);
    for (const target of paths) {
      await dispatch('resources', source.value && onlyHere.value ? 'attach-local' : 'attach', {
        owner: props.owner,
        kind,
        target,
      });
    }
    if (paths.length) expanded.value = true;
  } catch (error) {
    inform(error);
  }
}
async function open(resource: Resource) {
  try {
    await host.open(generation.value, ownerOf(resource), resource.id);
  } catch (error) {
    inform(error);
    expanded.value = true;
    if (!props.readonly) {
      const trigger =
        container.value?.querySelector<HTMLElement>(
          `[data-resource-entry="${CSS.escape(resource.id)}"] .resource-menu-button`,
        ) || undefined;
      const rect = trigger?.getBoundingClientRect();
      menu.value = { resource, x: rect?.left || 8, y: rect?.bottom || 8, trigger };
    }
  }
}
async function remove(resource: Resource) {
  try {
    await dispatch('resources', 'remove', { owner: ownerOf(resource), resourceId: resource.id });
    menu.value = null;
  } catch (error) {
    inform(error);
  }
}
async function detach() {
  try {
    await dispatch('resources', 'detach-todo', { owner: props.owner });
    unlinking.value = false;
  } catch (error) {
    inform(error);
  }
}
</script>
<template>
  <div
    class="resources"
    ref="container"
    :class="{ 'resources-compact': compact }"
    :data-resource-kind="owner.kind"
    :data-resource-id="owner.id"
  >
    <div class="resource-heading">
      <button class="quiet-button" :aria-expanded="expanded" @click="expanded = !expanded">
        <Icon name="clip" />{{
          rows.length ? (compact ? `${rows.length} 份资料` : `资料 ${rows.length}`) : '资料'
        }}</button
      ><button
        v-if="!readonly"
        class="icon-button resource-add"
        v-tooltip="'添加资料'"
        aria-label="添加资料"
        :disabled="!!busy"
        @click="adding = !adding"
      >
        <Icon name="plus" />
      </button>
      <button
        v-if="source && !readonly"
        class="icon-button"
        type="button"
        aria-label="解除待办关联并保留资料"
        v-tooltip="'解除待办关联 · 保留资料'"
        :disabled="!!busy"
        @click="unlinking = true"
      >
        <Icon name="unlink" />
      </button>
    </div>
    <div v-if="adding && !readonly" class="resource-options">
      <label v-if="source" class="resource-local-option"
        ><input v-model="onlyHere" type="checkbox" />仅此事项</label
      >
      <button @click="pick('file')">文件</button><button @click="pick('folder')">文件夹</button
      ><button @click="pick('web')">网页</button>
    </div>
    <div v-if="expanded && rows.length" class="resource-list">
      <div
        v-for="{ resource, owner: resourceOwner } in rows"
        :key="`${resourceOwner.kind}:${resourceOwner.id}:${resource.id}`"
        class="resource-row"
        :data-resource-entry="resource.id"
        @contextmenu.stop="showMenu($event, resource)"
        @keydown.stop="menuKey($event, resource)"
      >
        <button class="resource-open" v-tooltip="resource.target" @click="open(resource)">
          <Icon :name="resource.kind === 'web' ? 'link' : resource.kind" /><span>{{
            resource.title
          }}</span
          ><small v-if="source" class="resource-source">{{
            resourceOwner.kind === 'todo' ? '待办' : '此项'
          }}</small></button
        ><button
          v-if="!readonly"
          class="icon-button resource-menu-button"
          :aria-label="`${resource.title}的操作`"
          v-tooltip="'资料操作'"
          aria-haspopup="menu"
          :aria-expanded="menu?.resource.id === resource.id"
          @click="showMenu($event, resource)"
        >
          ⋯
        </button>
      </div>
    </div>
  </div>
  <ActionMenu
    v-if="menu"
    :x="menu.x"
    :y="menu.y"
    :trigger="menu.trigger"
    label="资料操作"
    :items="[
      { id: 'modify', label: '修改', icon: 'edit', disabled: !!busy },
      { id: 'remove', label: '移除', icon: 'unlink', danger: true, disabled: !!busy },
    ]"
    @select="menuAction"
    @close="menu = null"
  />
  <Modal v-if="unlinking" title="解除待办关联" @close="unlinking = false">
    <div class="editor-body">保留此事项现有资料，后续不再同步待办资料。</div>
    <footer class="editor-buttons">
      <button type="button" :disabled="!!busy" @click="unlinking = false">取消</button>
      <button type="button" :disabled="!!busy" @click="detach">解除关联</button>
    </footer>
  </Modal>
</template>
<style scoped>
.resource-source {
  flex: none;
  font-size: 9px;
  color: var(--text-muted);
}
.resource-local-option {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 10px;
}
</style>
