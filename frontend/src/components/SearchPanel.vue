<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import Icon from './Icon.vue';
import { escapeRouter } from '../keyboard';
import { searchLocal, type SearchResult, type SearchScope } from '../search';
import type { Snapshot } from '../models';
import { ui } from '../store';
import { useScroll } from '../scroll';
const props = defineProps<{ snapshot: Snapshot; scope: SearchScope }>();
const emit = defineEmits<{ close: []; locate: [result: SearchResult] }>();
const query = computed({
  get: () => ui.search?.query || '',
  set: (value) => {
    if (ui.search) ui.search.query = value;
  },
});
const includeTrash = computed({
  get: () => !!ui.search?.includeTrash,
  set: (value) => {
    if (ui.search) ui.search.includeTrash = value;
  },
});
const resultsScroll = ref<HTMLElement>();
const saveScroll = useScroll(resultsScroll, () => `search:${props.scope}`);
const input = ref<HTMLInputElement>();
const scopeNames = {
  todos: '待办（含已完成）',
  archive: '归档待办',
  matters: '事项与历史进展',
  matterNames: '全部事项名称',
  trash: '回收站',
};
const sources = {
  todo: '待办',
  archive: '归档待办',
  matter: '事项名称',
  session: '历史进展',
  trash: '回收站',
  records: '收集记录',
};
const results = computed(() =>
  searchLocal(props.snapshot, query.value, props.scope, includeTrash.value),
);
async function focusQuery() {
  await nextTick();
  input.value?.focus();
  input.value?.select();
}
defineExpose({ focusQuery });
let unregister = () => {};
onMounted(() => {
  unregister = escapeRouter.register({
    active: () => true,
    priority: 50,
    close: () => {
      if (query.value) query.value = '';
      else emit('close');
    },
  });
  void focusQuery();
});
onBeforeUnmount(() => unregister());
</script>
<template>
  <section class="local-search" aria-label="列表搜索">
    <header class="search-heading">
      <strong>{{ scopeNames[scope] }}</strong><button
        class="icon-button"
        aria-label="关闭搜索"
        v-tooltip="'关闭搜索 · Esc'"
        @click="emit('close')"
      >
        <Icon name="close" />
      </button>
    </header>
    <input
      ref="input"
      v-model="query"
      type="search"
      aria-label="搜索当前列表"
      placeholder="搜索…"
      autocomplete="off"
    />
    <label v-if="scope !== 'trash'" class="search-trash"
      ><input v-model="includeTrash" type="checkbox" />包含回收站</label
    >
    <div ref="resultsScroll" class="search-results" @scroll="saveScroll">
      <p v-if="!query.trim()" class="search-empty">输入关键词搜索当前范围。</p>
      <p v-else-if="!results.length" class="search-empty">没有匹配结果。</p>
      <button
        v-for="result in results"
        :key="result.key"
        class="search-result"
        @click="emit('locate', result)"
      >
        <span class="search-source"
          >{{ sources[result.source]
          }}<template v-if="result.date"> · {{ result.date }}</template></span
        >
        <strong>{{ result.title }}</strong><span v-if="result.text" class="search-preview">{{
          result.text
        }}</span>
      </button>
    </div>
  </section>
</template>
<style scoped>
.local-search {
  display: flex;
  flex-direction: column;
  gap: 6px;
  height: 100%;
  min-height: 0;
  padding: 8px 10px;
  box-sizing: border-box;
}
.search-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.search-trash {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 10px;
  color: var(--text-muted);
}
.search-results {
  overflow: auto;
  min-height: 0;
  flex: 1;
}
.search-result {
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  text-align: left;
  gap: 3px;
  padding: 7px 5px;
  border-bottom: 1px solid var(--border);
  overflow-wrap: anywhere;
}
.search-source,
.search-empty {
  font-size: 10px;
  color: var(--text-muted);
}
.search-preview {
  white-space: pre-wrap;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
  font-size: 11px;
}
</style>
