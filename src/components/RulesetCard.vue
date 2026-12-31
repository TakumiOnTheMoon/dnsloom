<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { clearRulesets, getRulesetStatus, isTauri, updateRulesets } from '@/api/tauri';
import type { RulesetFileInfo, RulesetStatus } from '@/types/dns';

const props = defineProps<{
  /** 是否启用 GeoSite 智能分流 */
  useGeositeRules: boolean;
  /** 规则集下载镜像前缀（空串表示直连上游源） */
  rulesetMirror: string;
}>();

const emit = defineEmits<{
  (e: 'update:useGeositeRules', value: boolean): void;
  (e: 'update:rulesetMirror', value: string): void;
  /** 请求父组件保存配置（开关切换后自动落盘） */
  (e: 'save'): void;
}>();

const status = ref<RulesetStatus | null>(null);
const loading = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);
const notice = ref<string | null>(null);

let noticeTimer: number | undefined;

function flash(message: string) {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = null), 4000);
}

function errText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** 是否已具备可用规则（国内直连集就绪） */
const ready = computed(() => !!status.value?.ready);

/** 已下载文件数量 / 总数 */
const downloaded = computed(() => {
  const files = status.value?.files ?? [];
  return `${files.filter((f) => f.exists).length}/${files.length}`;
});

function formatBytes(n: number): string {
  if (n <= 0) return '—';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(2)} MB`;
}

function fileHint(f: RulesetFileInfo): string {
  if (!f.exists) return '未下载';
  const at = f.updatedAt ? f.updatedAt.replace('T', ' ').replace('Z', ' UTC') : '—';
  return `${f.lineCount.toLocaleString()} 条 · ${formatBytes(f.sizeBytes)} · ${at}`;
}

async function loadStatus() {
  if (!isTauri()) return;
  loading.value = true;
  try {
    status.value = await getRulesetStatus();
  } catch (e) {
    error.value = errText(e);
  } finally {
    loading.value = false;
  }
}

/** 切换「启用 GeoSite 智能分流」并请求父组件自动保存 */
function toggleUse(event: Event) {
  emit('update:useGeositeRules', (event.target as HTMLInputElement).checked);
  emit('save');
}

function onMirrorInput(event: Event) {
  emit('update:rulesetMirror', (event.target as HTMLInputElement).value);
}

/** 一键下载 / 更新规则集 */
async function handleUpdate() {
  if (!isTauri() || busy.value) return;
  busy.value = true;
  try {
    status.value = await updateRulesets(props.rulesetMirror || null);
    error.value = null;
    flash(ready.value ? '规则集已更新' : '规则集部分更新，请查看文件状态');
  } catch (e) {
    error.value = errText(e);
  } finally {
    busy.value = false;
  }
}

/** 清空规则集缓存（回退到手动列表） */
async function handleClear() {
  if (!isTauri() || busy.value) return;
  const ok = window.confirm('确认清空已下载的规则集？清空后将自动回退到手动「国内直连域名」列表。');
  if (!ok) return;
  busy.value = true;
  try {
    status.value = await clearRulesets();
    error.value = null;
    flash('已清空规则集缓存');
  } catch (e) {
    error.value = errText(e);
  } finally {
    busy.value = false;
  }
}

onMounted(loadStatus);
onUnmounted(() => window.clearTimeout(noticeTimer));
</script>

<template>
  <section class="ruleset glass-panel">
    <header class="ruleset__head">
      <div class="ruleset__title-wrap">
        <h3 class="ruleset__title">GeoSite 规则集</h3>
        <span class="ruleset__pill glass-pill" :data-ready="ready">
          {{ ready ? '已就绪' : '未下载' }}
        </span>
      </div>
      <span class="ruleset__count">已下载 {{ downloaded }}</span>
    </header>

    <p class="ruleset__hint">
      使用全量 geosite 规则（国内直连 / 海外代理）替代手工域名列表；未下载时自动回退到手动列表，不会影响服务启动。
    </p>

    <p v-if="error" class="ruleset__banner ruleset__banner--danger">{{ error }}</p>
    <p v-if="notice" class="ruleset__banner">{{ notice }}</p>

    <div class="ruleset__row">
      <div class="ruleset__text">
        <strong class="ruleset__label">启用 GeoSite 智能分流</strong>
        <span class="ruleset__sub">命中 geosite_cn → 国内 DoH；命中 geosite_proxy → 跨境加密 DoH</span>
      </div>
      <label class="switch">
        <input
          type="checkbox"
          :checked="props.useGeositeRules"
          :disabled="!isTauri()"
          @change="toggleUse"
        />
        <span class="switch__track"><span class="switch__thumb" /></span>
      </label>
    </div>

    <ul class="ruleset__files">
      <li v-for="f in status?.files ?? []" :key="f.name" class="file">
        <span class="file__dot" :data-exists="f.exists" aria-hidden="true" />
        <span class="file__name">{{ f.label }}</span>
        <span class="file__hint">{{ fileHint(f) }}</span>
      </li>
    </ul>

    <p v-if="!status && loading" class="ruleset__empty">读取规则集状态中…</p>

    <label class="ruleset__mirror">
      <span class="ruleset__label">下载镜像前缀（可选）</span>
      <input
        class="glass-input ruleset__mirror-input"
        type="text"
        placeholder="https://ghproxy.net/（留空则直连 GitHub）"
        :value="props.rulesetMirror"
        @input="onMirrorInput"
      />
    </label>

    <div class="ruleset__actions">
      <button
        class="glass-button ruleset__btn"
        type="button"
        :disabled="busy || !isTauri()"
        @click="handleUpdate"
      >
        {{ busy ? '处理中…' : '一键下载 / 更新规则集' }}
      </button>
      <button
        class="glass-button ruleset__btn"
        type="button"
        :disabled="busy || !isTauri()"
        @click="handleClear"
      >
        清空缓存规则
      </button>
      <span class="ruleset__dir">{{ status?.rulesDir }}</span>
    </div>
  </section>
</template>

<style scoped>
.ruleset {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
  padding: var(--dl-space-4);
}

.ruleset__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.ruleset__title-wrap {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
}

.ruleset__title {
  font-size: var(--dl-font-size-md);
  font-weight: var(--dl-font-weight-semibold);
}

.ruleset__pill {
  padding: 2px var(--dl-space-3);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.ruleset__pill[data-ready='true'] {
  border-color: var(--dl-color-success);
  color: var(--dl-color-success);
  background: var(--dl-color-success-soft);
}

.ruleset__count {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.ruleset__hint {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.ruleset__banner {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-accent-border);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-accent-soft);
  color: var(--dl-color-accent);
  font-size: var(--dl-font-size-sm);
}

.ruleset__banner--danger {
  border-color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
}

.ruleset__row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--dl-space-3);
  padding: var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-bg-inset);
  flex-wrap: wrap;
}

.ruleset__text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1 1 240px;
}

.ruleset__label {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
}

.ruleset__sub {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.ruleset__files {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
}

.file {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-bg-inset);
  flex-wrap: wrap;
}

.file__dot {
  width: 8px;
  height: 8px;
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-text-muted);
  flex: 0 0 auto;
}

.file__dot[data-exists='true'] {
  background: var(--dl-color-success);
}

.file__name {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
}

.file__hint {
  margin-left: auto;
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.ruleset__empty {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.ruleset__mirror {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-1);
}

.ruleset__mirror-input {
  padding: var(--dl-space-1) var(--dl-space-2);
  color: var(--dl-color-text);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-sm);
  min-width: 0;
  width: 100%;
}

.ruleset__actions {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.ruleset__btn {
  padding: var(--dl-space-1) var(--dl-space-3);
  color: var(--dl-color-text);
  font-size: var(--dl-font-size-sm);
  cursor: pointer;
}

.ruleset__btn:disabled {
  cursor: default;
  color: var(--dl-color-text-muted);
}

.ruleset__dir {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
  word-break: break-all;
}

/* ---- 胶囊开关 ---- */
.switch {
  position: relative;
  display: inline-flex;
  flex: 0 0 auto;
  width: 46px;
  height: 26px;
}

.switch input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.switch input:disabled {
  cursor: default;
}

.switch__track {
  display: flex;
  align-items: center;
  width: 100%;
  height: 100%;
  padding: 2px;
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-bg-elevated);
  transition: background var(--dl-transition-fast), border-color var(--dl-transition-fast);
}

.switch__thumb {
  width: 20px;
  height: 20px;
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-text-muted);
  transition: transform var(--dl-transition-fast), background var(--dl-transition-fast);
}

.switch input:checked + .switch__track {
  border-color: var(--dl-color-accent);
  background: var(--dl-color-accent-soft);
}

.switch input:checked + .switch__track .switch__thumb {
  transform: translateX(20px);
  background: var(--dl-color-accent);
}

.switch input:disabled + .switch__track {
  opacity: 0.55;
}
</style>
