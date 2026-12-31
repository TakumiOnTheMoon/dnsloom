<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import {
  exportConfigJson,
  getAutostartEnabled,
  importConfigJson,
  isTauri,
  setAutostartEnabled,
} from '@/api/tauri';
import type { DnsConfig } from '@/types/dns';

const props = defineProps<{
  /** 当前配置里的「启动应用时自动拉起 DNS 服务」开关 */
  autoStartDns: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:autoStartDns', value: boolean): void;
  (e: 'imported', config: DnsConfig): void;
}>();

const autostart = ref(false);
const autostartBusy = ref(false);
const backupBusy = ref(false);
const error = ref<string | null>(null);
const notice = ref<string | null>(null);
const fileInput = ref<HTMLInputElement | null>(null);

let noticeTimer: number | undefined;

function flash(message: string) {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = null), 4000);
}

function errText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** 读取开机自启当前状态 */
async function loadAutostart() {
  if (!isTauri()) return;
  try {
    autostart.value = await getAutostartEnabled();
  } catch (e) {
    error.value = errText(e);
  }
}

/** 切换开机自启 */
async function toggleAutostart(event: Event) {
  const enabled = (event.target as HTMLInputElement).checked;
  autostartBusy.value = true;
  try {
    autostart.value = await setAutostartEnabled(enabled);
    error.value = null;
    flash(autostart.value ? '已开启开机自启动' : '已关闭开机自启动');
  } catch (e) {
    error.value = errText(e);
    autostart.value = !enabled;
  } finally {
    autostartBusy.value = false;
  }
}

/** 切换「启动应用时自动拉起 DNS 服务」（由父组件落盘） */
function toggleAutoStartDns(event: Event) {
  emit('update:autoStartDns', (event.target as HTMLInputElement).checked);
}

function todayStamp(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}`;
}

/** 导出配置备份：取回 JSON 文本后触发浏览器下载 */
async function handleExport() {
  if (!isTauri() || backupBusy.value) return;
  backupBusy.value = true;
  try {
    const json = await exportConfigJson();
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `dnsloom-backup-${todayStamp()}.json`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
    error.value = null;
    flash('已导出配置备份');
  } catch (e) {
    error.value = errText(e);
  } finally {
    backupBusy.value = false;
  }
}

function pickFile() {
  fileInput.value?.click();
}

/** 选择备份文件 → 确认覆盖 → 后端校验并导入 */
async function handleFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;

  const confirmed = window.confirm(
    `确认用「${file.name}」覆盖当前配置？\n导入前会校验格式与端口合法性，校验失败不会改动现有配置。`,
  );
  if (!confirmed) return;

  backupBusy.value = true;
  try {
    const text = await file.text();
    const result = await importConfigJson(text, true);
    emit('imported', result.config);
    error.value = null;
    flash('配置已导入并生效');
  } catch (e) {
    error.value = errText(e);
  } finally {
    backupBusy.value = false;
  }
}

onMounted(loadAutostart);
onUnmounted(() => window.clearTimeout(noticeTimer));
</script>

<template>
  <section class="settings glass-panel">
    <header class="settings__head">
      <h2 class="settings__title">常驻与备份</h2>
      <p class="settings__subtitle">开机自启、启动即拉起服务，以及跨 Mac / Windows 的配置迁移。</p>
    </header>

    <p v-if="error" class="settings__banner settings__banner--danger">{{ error }}</p>
    <p v-if="notice" class="settings__banner">{{ notice }}</p>

    <div class="settings__rows">
      <div class="row">
        <div class="row__text">
          <strong class="row__label">开机自动启动 DnsLoom</strong>
          <span class="row__hint">登录系统后静默驻留托盘（macOS 使用 LaunchAgent）</span>
        </div>
        <label class="switch">
          <input
            type="checkbox"
            :checked="autostart"
            :disabled="autostartBusy || !isTauri()"
            @change="toggleAutostart"
          />
          <span class="switch__track"><span class="switch__thumb" /></span>
        </label>
      </div>

      <div class="row">
        <div class="row__text">
          <strong class="row__label">启动应用时自动拉起 DNS 服务</strong>
          <span class="row__hint">配合开机自启，实现零干预的网关常驻</span>
        </div>
        <label class="switch">
          <input
            type="checkbox"
            :checked="props.autoStartDns"
            :disabled="!isTauri()"
            @change="toggleAutoStartDns"
          />
          <span class="switch__track"><span class="switch__thumb" /></span>
        </label>
      </div>

      <div class="row row--actions">
        <div class="row__text">
          <strong class="row__label">配置备份</strong>
          <span class="row__hint">导出 / 导入包含三组上游池与防泄漏策略的完整 JSON</span>
        </div>
        <div class="row__buttons">
          <button class="btn" type="button" :disabled="backupBusy || !isTauri()" @click="handleExport">
            {{ backupBusy ? '处理中…' : '导出配置备份 (JSON)' }}
          </button>
          <button class="btn" type="button" :disabled="backupBusy || !isTauri()" @click="pickFile">
            导入配置备份 (JSON)
          </button>
          <input
            ref="fileInput"
            class="row__file"
            type="file"
            accept="application/json,.json"
            @change="handleFile"
          />
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.settings__head {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-1);
}

.settings__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.settings__subtitle {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.settings__banner {
  padding: var(--dl-space-2) var(--dl-space-3);
  border: 1px solid var(--dl-color-accent-border);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-accent-soft);
  color: var(--dl-color-accent);
  font-size: var(--dl-font-size-sm);
}

.settings__banner--danger {
  border-color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
}

.settings__rows {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
}

.row {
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

.row--actions {
  align-items: flex-start;
}

.row__text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1 1 240px;
}

.row__label {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
}

.row__hint {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.row__buttons {
  display: flex;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.row__file {
  display: none;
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
</style>
