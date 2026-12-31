<script setup lang="ts">
import { computed, ref } from 'vue';
import { isTauri, runDnsSelfTest } from '@/api/tauri';
import type { ProbeResult, SelfTestReport } from '@/types/dns';

const report = ref<SelfTestReport | null>(null);
const running = ref(false);
const error = ref<string | null>(null);

const allPassed = computed(
  () => !!report.value && report.value.total > 0 && report.value.passed === report.value.total,
);

function tone(p: ProbeResult): 'success' | 'warning' | 'danger' {
  if (p.ok) return 'success';
  return p.rcode === 'TIMEOUT' ? 'danger' : 'warning';
}

function latencyLabel(p: ProbeResult): string {
  return p.latencyMs == null ? '—' : `${p.latencyMs} ms`;
}

async function run() {
  if (!isTauri()) {
    error.value = '浏览器预览模式下无法执行自检，请通过 `npm run tauri dev` 启动。';
    return;
  }
  running.value = true;
  error.value = null;
  try {
    report.value = await runDnsSelfTest();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    running.value = false;
  }
}
</script>

<template>
  <section class="selftest glass-panel">
    <header class="selftest__head">
      <div>
        <h2 class="selftest__title">防泄漏自检</h2>
        <p class="selftest__subtitle">
          向当前监听的 <code>listen</code> 发起真实 UDP 查询，逐项验证三池与过滤策略。
        </p>
      </div>
      <button class="btn btn--primary" type="button" :disabled="running" @click="run">
        {{ running ? '检测中…' : '开始自检' }}
      </button>
    </header>

    <p v-if="error" class="selftest__banner">{{ error }}</p>

    <template v-if="report">
      <div class="selftest__summary" :data-tone="allPassed ? 'success' : 'warning'">
        <span class="selftest__summary-count">{{ report.passed }}/{{ report.total }}</span>
        <span class="selftest__summary-text">{{ report.summary }}</span>
        <span class="selftest__summary-addr">{{ report.address }}</span>
      </div>

      <ul class="selftest__probes">
        <li
          v-for="(p, i) in report.probes"
          :key="i"
          class="probe"
          :data-tone="tone(p)"
        >
          <div class="probe__head">
            <span class="probe__dot" aria-hidden="true" />
            <strong class="probe__name">{{ p.name }}</strong>
            <span class="probe__qname">{{ p.qname }} · {{ p.qtype }}</span>
            <span class="probe__latency">{{ latencyLabel(p) }}</span>
          </div>

          <div class="probe__meta">
            <span class="probe__tag">{{ p.ok ? '通过' : '未通过' }}</span>
            <span class="probe__tag">RCODE {{ p.rcode }}</span>
            <span class="probe__tag">ANCOUNT {{ p.answerCount }}</span>
            <span v-for="a in p.answers" :key="a" class="probe__answer">{{ a }}</span>
          </div>

          <p v-if="p.detail" class="probe__detail">{{ p.detail }}</p>
        </li>
      </ul>

      <div v-if="report.advice.length" class="selftest__advice">
        <h3 class="selftest__advice-title">修复建议</h3>
        <ul class="selftest__advice-list">
          <li v-for="(a, i) in report.advice" :key="i">{{ a }}</li>
        </ul>
      </div>
    </template>

    <p v-else-if="!running && !error" class="selftest__empty">
      点击「开始自检」验证：连通性 / 国内直连池 / 跨境安全池 / 记录过滤策略
    </p>
  </section>
</template>

<style scoped>
.selftest {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-4);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.selftest__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.selftest__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.selftest__subtitle {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.selftest__subtitle code {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
}

.selftest__banner {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-danger);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
  font-size: var(--dl-font-size-sm);
}

.selftest__empty {
  padding: var(--dl-space-4);
  border: 1px dashed var(--dl-color-border-strong);
  border-radius: var(--dl-radius-md);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
  text-align: center;
}

.selftest__summary {
  display: flex;
  align-items: baseline;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
  padding: var(--dl-space-3) var(--dl-space-4);
  border-radius: var(--dl-radius-md);
  border: 1px solid var(--dl-color-border-strong);
  background: var(--dl-color-bg-inset);
}

.selftest__summary[data-tone='success'] {
  border-color: var(--dl-color-success);
  background: var(--dl-color-success-soft);
  color: var(--dl-color-success);
}

.selftest__summary[data-tone='warning'] {
  border-color: var(--dl-color-warning);
  background: var(--dl-color-warning-soft);
  color: var(--dl-color-warning);
}

.selftest__summary-count {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.selftest__summary-text {
  font-size: var(--dl-font-size-sm);
}

.selftest__summary-addr {
  margin-left: auto;
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.selftest__probes {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
}

.probe {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
  padding: var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-left-width: 3px;
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-bg-inset);
}

.probe[data-tone='success'] {
  border-left-color: var(--dl-color-success);
}

.probe[data-tone='warning'] {
  border-left-color: var(--dl-color-warning);
}

.probe[data-tone='danger'] {
  border-left-color: var(--dl-color-danger);
}

.probe__head {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.probe__dot {
  width: 8px;
  height: 8px;
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-text-muted);
  flex: 0 0 auto;
}

.probe[data-tone='success'] .probe__dot {
  background: var(--dl-color-success);
}

.probe[data-tone='warning'] .probe__dot {
  background: var(--dl-color-warning);
}

.probe[data-tone='danger'] .probe__dot {
  background: var(--dl-color-danger);
}

.probe__name {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-semibold);
}

.probe__qname {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.probe__latency {
  margin-left: auto;
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-secondary);
}

.probe__meta {
  display: flex;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
  align-items: center;
}

.probe__tag {
  padding: 1px var(--dl-space-2);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-pill);
  font-size: var(--dl-font-size-xs);
  font-family: var(--dl-font-family-mono);
  color: var(--dl-color-text-muted);
}

.probe__answer {
  padding: 1px var(--dl-space-2);
  border: 1px solid var(--dl-color-accent-border);
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-accent-soft);
  color: var(--dl-color-accent);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
}

.probe__detail {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-secondary);
  word-break: break-word;
}

.selftest__advice {
  padding: var(--dl-space-3) var(--dl-space-4);
  border: 1px solid var(--dl-color-warning);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-warning-soft);
}

.selftest__advice-title {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
  color: var(--dl-color-warning);
  margin-bottom: var(--dl-space-2);
}

.selftest__advice-list {
  margin: 0;
  padding-left: var(--dl-space-5);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-secondary);
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-1);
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

.btn--primary {
  border-color: var(--dl-color-accent-border);
  background: var(--dl-color-accent-soft);
  color: var(--dl-color-accent);
}
</style>
