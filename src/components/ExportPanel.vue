<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { exportClientConfig, isTauri, saveExportFile } from '@/api/tauri';
import type { ExportResult, ExportTarget } from '@/types/dns';

const TARGETS: { id: ExportTarget; label: string; note: string }[] = [
  { id: 'surge', label: 'Surge 模块', note: '.sgmodule：仅将上游 DNS 指向 DnsLoom，保留 Fake-IP' },
  { id: 'clash', label: 'Clash / Mihomo', note: 'dns 片段：default-nameserver 指向 DnsLoom' },
  { id: 'openwrt', label: 'OpenWrt / 软路由', note: 'dnsmasq 片段：server=<host>#<port>' },
];

const active = ref<ExportTarget>('surge');
const result = ref<ExportResult | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const copied = ref(false);
const savedPath = ref<string | null>(null);
const saveInput = ref('');

const currentNote = computed(() => TARGETS.find((t) => t.id === active.value)?.note ?? '');

async function load() {
  if (!isTauri()) {
    error.value = '浏览器预览模式下无法调用导出，请通过 `npm run tauri dev` 启动。';
    return;
  }
  loading.value = true;
  error.value = null;
  try {
    result.value = await exportClientConfig(active.value);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

watch(active, () => {
  copied.value = false;
  savedPath.value = null;
  void load();
});

async function copy() {
  if (!result.value) return;
  try {
    await navigator.clipboard.writeText(result.value.content);
    copied.value = true;
    setTimeout(() => (copied.value = false), 1600);
  } catch {
    const el = document.querySelector<HTMLTextAreaElement>('.export__code');
    el?.select();
  }
}

/** 导出到文件：优先用保存对话框（若可用），否则用输入框里的路径 */
async function save() {
  if (!result.value) return;
  const path = saveInput.value.trim();
  if (!path) {
    error.value = '请填写保存路径（例如 C:\\Users\\me\\dnsloom-upstream.sgmodule）';
    return;
  }
  if (!isTauri()) return;
  try {
    await saveExportFile(path, result.value.content);
    savedPath.value = path;
    error.value = null;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

void load();
</script>

<template>
  <section class="export glass-panel">
    <header class="export__head">
      <h2 class="export__title">导出客户端对接配置</h2>
      <p class="export__subtitle">
        基于当前监听的地址与防泄漏策略生成，可直接复制或另存为文件。
      </p>
    </header>

    <div class="export__targets" role="tablist">
      <button
        v-for="t in TARGETS"
        :key="t.id"
        class="target"
        :class="{ 'target--active': active === t.id }"
        type="button"
        role="tab"
        :aria-selected="active === t.id"
        @click="active = t.id"
      >
        {{ t.label }}
      </button>
    </div>
    <p class="export__note">{{ currentNote }}</p>

    <p v-if="error" class="export__banner">{{ error }}</p>

    <div v-if="result" class="export__panel">
      <div class="export__meta">
        <span class="export__file">{{ result.fileName }}</span>
        <span class="export__summary">{{ result.summary }}</span>
      </div>

      <textarea class="export__code" readonly spellcheck="false" :value="result.content" />

      <div class="export__actions">
        <button class="btn btn--primary" type="button" @click="copy">
          {{ copied ? '已复制 ✓' : '一键复制' }}
        </button>
        <button class="btn" type="button" :disabled="loading" @click="load">
          {{ loading ? '生成中…' : '重新生成' }}
        </button>
      </div>

      <div class="export__save">
        <label class="export__save-label">
          <span>另存为路径</span>
          <input
            v-model="saveInput"
            class="input"
            type="text"
            placeholder="C:\\Users\\you\\dnsloom-upstream.sgmodule"
          />
        </label>
        <button class="btn" type="button" @click="save">导出到文件</button>
        <span v-if="savedPath" class="export__saved">已写入：{{ savedPath }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.export {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-4);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.export__head {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-1);
}

.export__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.export__subtitle {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.export__targets {
  display: flex;
  gap: var(--dl-space-1);
  border-bottom: 1px solid var(--dl-color-border);
  flex-wrap: wrap;
}

.target {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--dl-color-text-secondary);
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
  cursor: pointer;
  transition: color var(--dl-transition-fast), border-color var(--dl-transition-fast);
}

.target:hover {
  color: var(--dl-color-text);
}

.target--active {
  color: var(--dl-color-accent);
  border-bottom-color: var(--dl-color-accent);
}

.export__note {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.export__banner {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-danger);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
  font-size: var(--dl-font-size-sm);
}

.export__panel {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
}

.export__meta {
  display: flex;
  align-items: baseline;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.export__file {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-accent);
}

.export__summary {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-secondary);
}

.export__code {
  min-height: 260px;
  padding: var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--glass-bg-code);
  color: var(--dl-color-text);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  line-height: var(--dl-line-height-base);
  white-space: pre;
  overflow: auto;
  resize: vertical;
}

.export__actions {
  display: flex;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.export__save {
  display: flex;
  align-items: flex-end;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
  padding-top: var(--dl-space-2);
  border-top: 1px dashed var(--dl-color-border);
}

.export__save-label {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-1);
  flex: 1 1 320px;
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.export__saved {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-success);
  font-family: var(--dl-font-family-mono);
  word-break: break-all;
}

.input {
  padding: var(--dl-space-1) var(--dl-space-2);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-inset);
  color: var(--dl-color-text);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-sm);
  min-width: 0;
}

.input:focus {
  outline: 2px solid var(--dl-color-accent-border);
  outline-offset: 1px;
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
