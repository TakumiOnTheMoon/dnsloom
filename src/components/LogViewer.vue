<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, nextTick } from 'vue';
import { clearMosdnsLogs, isTauri, readMosdnsLogs } from '@/api/tauri';
import type { LogEntry } from '@/types/dns';

const LEVELS = ['ALL', 'INFO', 'WARN', 'ERROR'];
const level = ref<string>('ALL');
const keyword = ref('');
const entries = ref<LogEntry[]>([]);
const loading = ref(false);
const error = ref<string | null>(null);
const autoRefresh = ref(true);
const autoScroll = ref(true);
const logBox = ref<HTMLElement | null>(null);

let timer: number | undefined;

const lastLine = computed(() =>
  entries.value.length ? entries.value[entries.value.length - 1] : null,
);

async function refresh() {
  if (!isTauri()) {
    error.value = '浏览器预览模式下无法读取日志，请通过 `npm run tauri dev` 启动。';
    return;
  }
  loading.value = true;
  error.value = null;
  try {
    entries.value = await readMosdnsLogs(
      300,
      level.value === 'ALL' ? null : level.value,
      keyword.value.trim() || null,
    );
    if (autoScroll.value) {
      await nextTick();
      if (logBox.value) {
        logBox.value.scrollTop = logBox.value.scrollHeight;
      }
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function clearLogs() {
  if (!isTauri()) return;
  try {
    await clearMosdnsLogs();
    entries.value = [];
    error.value = null;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

function startTimer() {
  stopTimer();
  timer = window.setInterval(() => {
    if (autoRefresh.value) void refresh();
  }, 2000);
}
function stopTimer() {
  if (timer) window.clearInterval(timer);
  timer = undefined;
}

onMounted(() => {
  void refresh();
  startTimer();
});
onUnmounted(stopTimer);
</script>

<template>
  <section class="logs glass-panel">
    <header class="logs__head">
      <div>
        <h2 class="logs__title">MosDNS 实时日志</h2>
        <p class="logs__subtitle">读取 <code>logs/mosdns.log</code> 尾部内容</p>
      </div>
      <div class="logs__actions">
        <button class="btn" type="button" :disabled="loading" @click="refresh">
          {{ loading ? '读取中…' : '刷新' }}
        </button>
        <button class="btn btn--danger" type="button" @click="clearLogs">清空日志</button>
      </div>
    </header>

    <div class="logs__filters">
      <label class="field">
        <span class="field__label">级别</span>
        <select v-model="level" class="input" @change="refresh">
          <option v-for="l in LEVELS" :key="l" :value="l">{{ l }}</option>
        </select>
      </label>

      <label class="field field--grow">
        <span class="field__label">关键字</span>
        <input
          v-model="keyword"
          class="input"
          type="text"
          placeholder="例如 example.com / error / forward_overseas"
          @keyup.enter="refresh"
        />
      </label>

      <label class="check">
        <input v-model="autoRefresh" type="checkbox" />
        <span>自动刷新（2s）</span>
      </label>
      <label class="check">
        <input v-model="autoScroll" type="checkbox" />
        <span>自动滚动</span>
      </label>
    </div>

    <p v-if="error" class="logs__banner">{{ error }}</p>

    <p class="logs__count">
      共 {{ entries.length }} 条
      <span v-if="lastLine"> · 最新：{{ lastLine.level }} {{ lastLine.timestamp }}</span>
    </p>

    <div class="logs__list">
      <p v-if="!entries.length" class="logs__empty">
        （没有日志：可能服务尚未启动，或已被清空）
      </p>
      <pre v-else ref="logBox" class="logs__box"><span
        v-for="(e, i) in entries"
        :key="i"
        class="logs__line"
        :data-level="e.level"
      >{{ e.raw }}
</span></pre>
    </div>
  </section>
</template>

<style scoped>
.logs {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.logs__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.logs__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.logs__subtitle {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.logs__subtitle code {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
}

.logs__actions {
  display: flex;
  gap: var(--dl-space-2);
}

.logs__filters {
  display: flex;
  align-items: flex-end;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.field {
  display: inline-flex;
  flex-direction: column;
  gap: var(--dl-space-1);
}

.field--grow {
  flex: 1 1 240px;
}

.field__label {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.input {
  padding: var(--dl-space-1) var(--dl-space-2);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-inset);
  color: var(--dl-color-text);
  font-family: inherit;
  font-size: var(--dl-font-size-sm);
  min-width: 0;
}

.input:focus {
  outline: 2px solid var(--dl-color-accent-border);
  outline-offset: 1px;
}

.check {
  display: inline-flex;
  align-items: center;
  gap: var(--dl-space-1);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-secondary);
  cursor: pointer;
}

.logs__banner {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-danger);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
  font-size: var(--dl-font-size-sm);
}

.logs__count {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
  font-family: var(--dl-font-family-mono);
}

.logs__list {
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--glass-bg-code);
  overflow: hidden;
}

.logs__empty {
  padding: var(--dl-space-4);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.logs__box {
  margin: 0;
  padding: var(--dl-space-3);
  max-height: 340px;
  overflow: auto;
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  line-height: var(--dl-line-height-base);
  white-space: pre-wrap;
  word-break: break-all;
  color: var(--dl-color-text-secondary);
}

.logs__line[data-level='ERROR'] {
  color: var(--dl-color-danger);
}

.logs__line[data-level='WARN'] {
  color: var(--dl-color-warning);
}

.logs__line[data-level='INFO'] {
  color: var(--dl-color-text-secondary);
}

.btn {
  padding: var(--dl-space-1) var(--dl-space-3);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-elevated);
  color: var(--dl-color-text);
  font-size: var(--dl-font-size-sm);
  cursor: pointer;
  transition: border-color var(--dl-transition-fast), color var(--dl-transition-fast),
    background var(--dl-transition-fast);
}

.btn:hover:not(:disabled) {
  border-color: var(--dl-color-accent-border);
  color: var(--dl-color-accent);
  background: var(--dl-color-accent-soft);
}

.btn:disabled {
  cursor: default;
  color: var(--dl-color-text-muted);
}

.btn--danger:hover:not(:disabled) {
  border-color: var(--dl-color-danger);
  color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
}
</style>
