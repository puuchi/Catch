<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import Icon from './Icon.vue';
import Resources from './Resources.vue';
import { allMatters, day, duration, human, statusShort, time } from '../display';
import type { MatterFilter } from '../display';
import type { Matter } from '../models';
import { ui } from '../store';
import { useScroll } from '../scroll';
import { escapeRouter } from '../keyboard';
const props = defineProps<{ matters: Matter[]; now: number; locked: boolean }>();
defineEmits<{ close: []; continue: [id: string] }>();
const filter = computed<MatterFilter>({
  get: () => ui.allMattersFilter || 'all',
  set: (value) => {
    ui.allMattersFilter = value;
  },
});
const query = computed({
  get: () => ui.allMattersQuery || '',
  set: (value) => {
    ui.allMattersQuery = value;
  },
});
const selectedId = computed({
  get: () => ui.allMattersSelectedId || null,
  set: (value) => {
    ui.allMattersSelectedId = value;
  },
});
const scroll = ref<HTMLElement>();
const saveScroll = useScroll(scroll, () => 'all-matters');
onBeforeUnmount(
  escapeRouter.register({
    active: () => !!query.value && !selectedId.value,
    close: () => {
      query.value = '';
    },
    priority: 40,
  }),
);
onBeforeUnmount(
  escapeRouter.register({
    active: () => !!selectedId.value,
    close: () => {
      selectedId.value = null;
    },
    priority: 15,
  }),
);
const rows = computed(() => allMatters(props.matters, props.now, filter.value, query.value));
const options: { id: MatterFilter; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'unfinished', label: '未结束' },
  { id: 'completed', label: '已结束' },
];
watch(
  rows,
  (items) => {
    if (selectedId.value && !items.some((row) => row.matter.id === selectedId.value))
      selectedId.value = null;
  },
  { immediate: true },
);
</script>
<template>
  <section class="all-matters" aria-label="全部事项">
    <header class="all-heading">
      <button
        class="icon-button"
        type="button"
        aria-label="返回正在做"
        v-tooltip="'返回正在做'"
        @click="$emit('close')"
      >
        <Icon name="back" />
      </button>
      <strong>全部事项</strong><span class="all-count">{{ rows.length }} 项</span>
    </header>
    <div class="all-filters" role="group" aria-label="事项状态">
      <button
        v-for="option in options"
        :key="option.id"
        type="button"
        :aria-pressed="filter === option.id"
        @click="filter = option.id"
      >
        {{ option.label }}
      </button>
    </div>
    <div class="all-search">
      <input
        v-model="query"
        type="search"
        aria-label="搜索全部事项名称"
        placeholder="搜索事项名称"
        autocomplete="off"
      />
      <button
        v-if="query"
        class="icon-button"
        type="button"
        aria-label="清除事项名称搜索"
        v-tooltip="'清除搜索'"
        @click="query = ''"
      >
        <Icon name="close" />
      </button>
    </div>
    <div ref="scroll" class="all-list" @scroll="saveScroll">
      <article
        v-for="row in rows"
        :key="row.matter.id"
        class="all-entry"
        :data-matter-id="row.matter.id"
      >
        <div class="all-entry-heading">
          <i class="status-dot" :style="{ background: row.matter.color }" aria-hidden="true" />
          <h2>
            <button
              type="button"
              :aria-expanded="selectedId === row.matter.id"
              :aria-label="`查看事项详情：${row.matter.name}`"
              @click="selectedId = selectedId === row.matter.id ? null : row.matter.id"
            >
              {{ row.matter.name }}
            </button>
          </h2>
          <span class="all-state">{{
            row.matter.status === 'completed' ? '已结束' : statusShort(row.matter.status)
          }}</span>
        </div>
        <p class="all-progress">{{ row.progress || '尚无进展记录' }}</p>
        <div class="all-entry-footer">
          <div class="all-meta">
            <time :datetime="row.latestAt"
              >最近投入 {{ day(Date.parse(row.latestAt)).replaceAll('-', '/') }}</time
            ><span>累计 {{ human(row.duration) }}</span>
          </div>
          <button
            v-if="row.matter.status !== 'running'"
            class="all-continue"
            type="button"
            :disabled="locked"
            :aria-label="`${row.matter.status === 'completed' ? '重新开始' : '继续'}：${row.matter.name}`"
            @click="$emit('continue', row.matter.id)"
          >
            <Icon name="play" />{{ row.matter.status === 'completed' ? '重新开始' : '继续' }}
          </button>
          <span v-else class="all-running">正在投入</span>
        </div>
        <section
          v-if="selectedId === row.matter.id"
          class="all-details"
          :aria-label="`${row.matter.name}的详情`"
        >
          <Resources
            :owner="{ kind: 'matter', id: row.matter.id }"
            :resources="row.matter.resources"
          />
          <p class="all-detail-note">{{ row.matter.sessions.length }} 次投入 · 历史记录</p>
          <ol class="all-sessions">
            <li v-for="session in [...row.matter.sessions].reverse()" :key="session.id">
              <div class="all-meta">
                <time :datetime="session.startTime"
                  >{{ day(Date.parse(session.startTime)).replaceAll('-', '/') }}
                  {{ time(session.startTime) }}</time
                ><span>{{ human(duration(session, now)) }}</span>
              </div>
              <p>{{ session.progress || '本次未填写进展' }}</p>
            </li>
          </ol>
        </section>
      </article>
      <p v-if="!rows.length" class="empty-state">
        {{
          query
            ? '没有符合名称的事项。'
            : filter === 'completed'
              ? '还没有已结束事项。'
              : filter === 'unfinished'
                ? '没有未结束事项。'
                : '还没有事项，从正在做开始一件事。'
        }}
      </p>
    </div>
  </section>
</template>
<style scoped>
.all-matters {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  min-width: 0;
}
.all-heading {
  display: flex;
  align-items: center;
  gap: 7px;
  padding-bottom: 10px;
}
.all-heading strong {
  font-size: 12px;
}
.all-count {
  color: var(--text-muted);
  font-size: 10px;
  margin-left: auto;
}
.all-filters {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  padding-bottom: 9px;
}
.all-filters button {
  min-height: 28px;
  padding: 4px 9px;
  font-size: 11px;
  border: 1px solid var(--border);
  border-radius: 7px;
}
.all-filters button[aria-pressed='true'] {
  color: var(--accent);
  background: #e3ebdc;
  border-color: #c6d4b9;
}
.all-search {
  display: flex;
  align-items: center;
  gap: 5px;
  padding-bottom: 10px;
}
.all-search input {
  width: 100%;
  min-width: 0;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  padding: 8px;
  font-size: 11px;
}
.all-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
.all-entry {
  padding: 11px 1px;
  border-bottom: 1px solid var(--border);
}
.all-entry-heading {
  display: flex;
  gap: 6px;
  align-items: baseline;
}
.all-entry-heading h2 {
  flex: 1;
  min-width: 0;
  font-size: 12px;
  line-height: 1.5;
}
.all-entry-heading h2 button {
  display: block;
  width: 100%;
  min-width: 0;
  padding: 0;
  text-align: left;
  color: var(--text);
  font: inherit;
  overflow-wrap: anywhere;
}
.all-state,
.all-running {
  color: var(--text-muted);
  font-size: 10px;
  flex-shrink: 0;
}
.all-progress {
  margin: 5px 0 7px 12px;
  color: var(--text-muted);
  font-size: 11px;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
.all-entry-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 7px;
  margin-left: 12px;
}
.all-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 3px 9px;
  color: var(--text-muted);
  font-size: 10px;
}
.all-meta time {
  overflow-wrap: anywhere;
}
.all-continue {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 5px 7px;
  border-radius: 6px;
  background: #e6eddf;
  color: var(--accent);
  font-size: 11px;
  flex-shrink: 0;
}
.all-continue .ui-icon {
  width: 13px;
  height: 13px;
}
.all-details {
  margin-top: 10px;
  padding: 9px;
  border: 1px solid var(--border);
  border-radius: 9px;
  background: #f1f4eb;
  min-width: 0;
}
.all-detail-note {
  color: var(--text-muted);
  font-size: 10px;
  margin: 8px 0;
}
.all-sessions {
  list-style: none;
  margin: 0;
  padding: 0;
}
.all-sessions li {
  padding: 7px 0;
  border-top: 1px solid var(--border);
}
.all-sessions p {
  margin-top: 4px;
  font-size: 11px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
