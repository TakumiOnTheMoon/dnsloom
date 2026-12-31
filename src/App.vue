<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import StatusCard from '@/components/StatusCard.vue';
import PoolEditor from '@/components/PoolEditor.vue';
import AntiLeakPanel from '@/components/AntiLeakPanel.vue';
import YamlPreviewModal from '@/components/YamlPreviewModal.vue';
import ExportPanel from '@/components/ExportPanel.vue';
import LogViewer from '@/components/LogViewer.vue';
import SelfTestPanel from '@/components/SelfTestPanel.vue';
import SettingsCard from '@/components/SettingsCard.vue';
import {
  checkHealth,
  getServiceStatus,
  isTauri,
  loadDnsConfig,
  onServiceStatus,
  openRuntimeDir,
  previewMosdnsYaml,
  restartDns,
  saveDnsConfigAndSync,
  startDns,
  stopDns,
} from '@/api/tauri';
import {
  createDefaultConfig,
  type DnsConfig,
  type HealthReport,
  type ServiceStatus,
} from '@/types/dns';

type TabId = 'overview' | 'pools' | 'antileak' | 'export' | 'logs';

const TAB_LABELS: Record<TabId, string> = {
  overview: '总览',
  pools: '上游池',
  antileak: '防泄漏策略',
  export: '配置导出',
  logs: '日志与自检',
};
const TABS: TabId[] = ['overview', 'pools', 'antileak', 'export', 'logs'];

const health = ref<HealthReport | null>(null);
const service = ref<ServiceStatus | null>(null);
const config = ref<DnsConfig>(createDefaultConfig());
const loading = ref(true);
const error = ref<string | null>(null);
const notice = ref<string | null>(null);
const busy = ref(false);
const activeTab = ref<TabId>('overview');
const yamlOpen = ref(false);
const yamlText = ref('');
const yamlLoading = ref(false);
const openedDir = ref<string | null>(null);

let unlisten: (() => void) | null = null;
let noticeTimer: number | undefined;

function flash(message: string) {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => (notice.value = null), 4000);
}

const serviceState = computed(() => service.value?.state ?? 'stopped');
const isRunning = computed(
  () => serviceState.value === 'running' || serviceState.value === 'starting',
);

function sidecarStatus(h: HealthReport): 'success' | 'warning' | 'danger' {
  if (h.sidecarPresent && h.sidecarReady) return 'success';
  if (h.sidecarPresent) return 'warning';
  return 'danger';
}

const STATE_LABELS: Record<string, string> = {
  running: '运行中',
  starting: '启动中…',
  error: '错误',
  crashed: '已崩溃',
  stopped: '已停止',
};
const stateLabel = computed(() => STATE_LABELS[serviceState.value] ?? '已停止');

const stateTone = computed<'success' | 'warning' | 'danger' | 'neutral'>(() => {
  switch (serviceState.value) {
    case 'running':
      return 'success';
    case 'starting':
      return 'warning';
    case 'error':
    case 'crashed':
      return 'danger';
    default:
      return 'neutral';
  }
});

const uptimeLabel = computed(() => {
  const s = service.value?.uptimeSecs ?? 0;
  if (!s) return '—';
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return h > 0 ? `${h}h ${m}m` : m > 0 ? `${m}m ${sec}s` : `${sec}s`;
});

async function refreshHealth() {
  if (!isTauri()) return;
  try {
    health.value = await checkHealth();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

async function refreshStatus() {
  if (!isTauri()) return;
  try {
    service.value = await getServiceStatus();
  } catch {
    /* 状态查询失败不致命 */
  }
}

async function boot() {
  loading.value = true;
  error.value = null;
  try {
    if (!isTauri()) {
      error.value = '当前为浏览器预览模式，请通过 `npm run tauri dev` 启动桌面应用。';
      config.value = createDefaultConfig();
      return;
    }
    config.value = await loadDnsConfig();
    await refreshHealth();
    await refreshStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function handleStart() {
  if (!isTauri() || busy.value) return;
  busy.value = true;
  try {
    const saved = await saveDnsConfigAndSync(config.value);
    if (!saved.ok) {
      error.value = saved.errors.join(' ');
      return;
    }
    error.value = null;
    service.value = await startDns();
    flash('DNS 服务已启动');
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function handleStop() {
  if (!isTauri() || busy.value) return;
  busy.value = true;
  try {
    service.value = await stopDns();
    flash('DNS 服务已停止');
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function handleRestart() {
  if (!isTauri() || busy.value) return;
  busy.value = true;
  try {
    const saved = await saveDnsConfigAndSync(config.value);
    if (!saved.ok) {
      error.value = saved.errors.join(' ');
      return;
    }
    error.value = null;
    service.value = await restartDns();
    flash('DNS 服务已重启');
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function handleSave() {
  if (!isTauri()) return;
  busy.value = true;
  try {
    const result = await saveDnsConfigAndSync(config.value);
    if (result.ok) {
      error.value = null;
      flash('配置已保存');
    } else {
      error.value = result.errors.join(' ');
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    busy.value = false;
  }
}

async function openYaml() {
  yamlOpen.value = true;
  await loadYaml();
}

async function loadYaml() {
  if (!isTauri()) {
    yamlText.value = '# 浏览器预览模式下无法调用后端生成\n';
    return;
  }
  yamlLoading.value = true;
  try {
    yamlText.value = await previewMosdnsYaml(config.value);
  } catch (e) {
    yamlText.value = `# 生成失败: ${e instanceof Error ? e.message : String(e)}\n`;
  } finally {
    yamlLoading.value = false;
  }
}

function onPoolsUpdate(pools: DnsConfig['pools']) {
  config.value = { ...config.value, pools };
}
function onLeakUpdate(leakProtection: DnsConfig['leakProtection']) {
  config.value = { ...config.value, leakProtection };
}
function onListenUpdate(listen: string) {
  config.value = { ...config.value, listen };
}
function onApiPortUpdate(apiPort: number) {
  config.value = { ...config.value, apiPort };
}

/** 打开数据目录（可传 logs / runtime），并回显最终路径 */
async function openDir(subdir?: 'logs' | 'runtime') {
  if (!isTauri()) return;
  try {
    openedDir.value = await openRuntimeDir(subdir);
    error.value = null;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/** 切换「启动应用时自动拉起 DNS 服务」并立即落盘 */
async function onAutoStartDnsUpdate(value: boolean) {
  config.value = { ...config.value, autoStartDns: value };
  if (!isTauri()) return;
  try {
    const result = await saveDnsConfigAndSync(config.value);
    if (!result.ok) {
      error.value = result.errors.join(' ');
      return;
    }
    error.value = null;
    flash(value ? '已开启：启动应用时自动拉起 DNS 服务' : '已关闭：启动应用时自动拉起 DNS 服务');
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/** 导入配置备份后：替换内存配置并刷新健康状态 / 服务状态 */
async function onConfigImported(next: DnsConfig) {
  config.value = next;
  await refreshHealth();
  await refreshStatus();
  flash('配置已导入并生效');
}

onMounted(async () => {
  await boot();
  if (isTauri()) {
    try {
      unlisten = await onServiceStatus((status) => {
        service.value = status;
      });
    } catch {
      /* 事件订阅失败时仍可轮询 */
    }
  }
});

onUnmounted(() => {
  unlisten?.();
  window.clearTimeout(noticeTimer);
});
</script>

<template>
  <div class="app">
    <header class="app__header glass-elevated">
      <div class="app__brand">
        <span class="app__logo" aria-hidden="true">DL</span>
        <div>
          <h1 class="app__title">DnsLoom</h1>
          <p class="app__subtitle">上层 DNS 路由与防泄漏控制台</p>
        </div>
      </div>

      <div class="app__controls">
        <span class="state-chip" :data-tone="stateTone">
          <span class="state-chip__dot" aria-hidden="true" />
          {{ stateLabel }}
        </span>
        <span v-if="service?.pid" class="app__pid">PID {{ service.pid }}</span>
        <span class="app__uptime">运行 {{ uptimeLabel }}</span>

        <button class="btn glass-button" type="button" :disabled="busy || !isTauri()" @click="handleSave">
          保存配置
        </button>
        <button class="btn glass-button" type="button" :disabled="busy || !isTauri()" @click="openYaml">
          查看 YAML
        </button>
        <button
          v-if="!isRunning"
          class="btn btn--primary glass-button"
          type="button"
          :disabled="busy || !isTauri()"
          @click="handleStart"
        >
          启动服务
        </button>
        <template v-else>
          <button class="btn glass-button" type="button" :disabled="busy || !isTauri()" @click="handleRestart">
            重启服务
          </button>
          <button class="btn btn--danger glass-button" type="button" :disabled="busy || !isTauri()" @click="handleStop">
            停止服务
          </button>
        </template>
      </div>
    </header>

    <nav class="app__tabs glass-pill" role="tablist">
      <button
        v-for="tab in TABS"
        :key="tab"
        class="tab"
        :class="{ 'tab--active': activeTab === tab }"
        role="tab"
        type="button"
        :aria-selected="activeTab === tab"
        @click="activeTab = tab"
      >
        {{ TAB_LABELS[tab] }}
      </button>
    </nav>

    <p v-if="error" class="app__banner app__banner--danger">{{ error }}</p>
    <p v-if="notice" class="app__banner">{{ notice }}</p>

    <main class="app__main">
      <section v-if="activeTab === 'overview'" class="app__overview">
        <div class="app__grid">
          <StatusCard
            title="服务状态"
            :status="stateTone"
            :value="stateLabel"
            :hint="service?.lastError ?? service?.configPath"
            :loading="loading && !service"
          />
          <StatusCard
            title="本地监听"
            :status="service?.state === 'running' ? 'success' : 'neutral'"
            :value="service?.listen ?? config.listen"
            hint="绝不占用系统 53 端口"
            :loading="loading && !service"
          />
          <StatusCard
            title="MosDNS Sidecar"
            :status="health ? sidecarStatus(health) : 'neutral'"
            :value="health ? (health.sidecarReady ? '运行中' : health.sidecarPresent ? '已就绪·未启动' : '缺失') : '—'"
            :hint="health?.sidecarVersion ? `版本 ${health.sidecarVersion}` : health?.sidecarPath"
            :loading="loading && !health"
          />
          <StatusCard
            title="DnsLoom 版本"
            status="info"
            :value="health?.appVersion ?? '—'"
            :hint="health?.platform"
            :loading="loading && !health"
          />
        </div>

        <div class="app__dirs">
          <button class="btn glass-button" type="button" :disabled="!isTauri()" @click="openDir()">
            打开数据目录
          </button>
          <button class="btn glass-button" type="button" :disabled="!isTauri()" @click="openDir('logs')">
            打开日志目录
          </button>
          <button class="btn glass-button" type="button" :disabled="!isTauri()" @click="openDir('runtime')">
            打开运行目录
          </button>
          <span v-if="openedDir" class="app__dir-path">{{ openedDir }}</span>
        </div>

        <SettingsCard
          :auto-start-dns="config.autoStartDns"
          @update:auto-start-dns="onAutoStartDnsUpdate"
          @imported="onConfigImported"
        />

        <section v-if="health?.issues?.length" class="app__issues glass-panel">
          <h2 class="app__issues-title">环境探测问题</h2>
          <ul class="app__issues-list">
            <li v-for="(issue, i) in health.issues" :key="i">{{ issue }}</li>
          </ul>
        </section>
      </section>

      <section v-else-if="activeTab === 'pools'">
        <PoolEditor :pools="config.pools" @update:pools="onPoolsUpdate" />
      </section>

      <section v-else-if="activeTab === 'antileak'">
        <AntiLeakPanel
          :model-value="config.leakProtection"
          :listen="config.listen"
          :api-port="config.apiPort"
          @update:model-value="onLeakUpdate"
          @update:listen="onListenUpdate"
          @update:api-port="onApiPortUpdate"
          @save="handleSave"
        />
      </section>

      <section v-else-if="activeTab === 'export'">
        <ExportPanel />
      </section>

      <section v-else class="app__logs">
        <SelfTestPanel />
        <LogViewer />
      </section>
    </main>

    <YamlPreviewModal
      :open="yamlOpen"
      :yaml="yamlText"
      :loading="yamlLoading"
      @close="yamlOpen = false"
      @refresh="loadYaml"
    />
  </div>
</template>

<style scoped>
.app {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding: var(--dl-space-6);
  gap: var(--dl-space-4);
}

.app__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--dl-space-4);
  flex-wrap: wrap;
  padding: var(--dl-space-3) var(--dl-space-4);
}

.app__brand {
  display: flex;
  align-items: center;
  gap: var(--dl-space-3);
}

.app__logo {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-accent-soft);
  border: 1px solid var(--dl-color-accent-border);
  color: var(--dl-color-accent);
  font-weight: var(--dl-font-weight-semibold);
  font-size: var(--dl-font-size-md);
  letter-spacing: 0.04em;
}

.app__title {
  font-size: var(--dl-font-size-xl);
  font-weight: var(--dl-font-weight-semibold);
  line-height: var(--dl-line-height-tight);
}

.app__subtitle {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.app__controls {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.app__pid,
.app__uptime {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
  white-space: nowrap;
}

.state-chip {
  display: inline-flex;
  align-items: center;
  gap: var(--dl-space-2);
  padding: var(--dl-space-1) var(--dl-space-3);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-pill);
  font-size: var(--dl-font-size-sm);
  white-space: nowrap;
  color: var(--dl-color-text-secondary);
}

.state-chip__dot {
  width: 8px;
  height: 8px;
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-text-muted);
}

.state-chip[data-tone='success'] {
  border-color: var(--dl-color-success);
  color: var(--dl-color-success);
  background: var(--dl-color-success-soft);
}

.state-chip[data-tone='success'] .state-chip__dot {
  background: var(--dl-color-success);
}

.state-chip[data-tone='warning'] {
  border-color: var(--dl-color-warning);
  color: var(--dl-color-warning);
  background: var(--dl-color-warning-soft);
}

.state-chip[data-tone='warning'] .state-chip__dot {
  background: var(--dl-color-warning);
}

.state-chip[data-tone='danger'] {
  border-color: var(--dl-color-danger);
  color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
}

.state-chip[data-tone='danger'] .state-chip__dot {
  background: var(--dl-color-danger);
}

.app__tabs {
  display: inline-flex;
  align-items: center;
  align-self: flex-start;
  gap: var(--dl-space-1);
  padding: var(--dl-space-1);
  border-radius: var(--radius-pill);
}

.tab {
  padding: var(--dl-space-2) var(--dl-space-4);
  border: 1px solid transparent;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--dl-color-text-secondary);
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
  cursor: pointer;
  transition: color var(--dl-transition-fast), background var(--dl-transition-fast),
    box-shadow var(--dl-transition-fast), border-color var(--dl-transition-fast);
}

.tab:hover {
  color: var(--dl-color-text);
}

.tab--active {
  color: var(--dl-color-accent);
  border-color: var(--dl-color-accent-border);
  background: var(--dl-color-accent-soft);
  box-shadow: inset 0 1px 0 var(--glass-inner-glow);
}

.app__main {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-5);
}

.app__banner {
  padding: var(--dl-space-3) var(--dl-space-4);
  border-radius: var(--dl-radius-md);
  border: 1px solid var(--dl-color-accent-border);
  background: var(--dl-color-accent-soft);
  color: var(--dl-color-accent);
  font-size: var(--dl-font-size-sm);
}

.app__banner--danger {
  border-color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
  color: var(--dl-color-danger);
}

.app__grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: var(--dl-space-4);
}

.app__overview {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-4);
}

.app__logs {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-5);
}

.app__dirs {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  flex-wrap: wrap;
}

.app__dir-path {
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
  word-break: break-all;
}

.app__issues {
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.app__issues-title {
  font-size: var(--dl-font-size-md);
  font-weight: var(--dl-font-weight-medium);
  color: var(--dl-color-text-secondary);
  margin-bottom: var(--dl-space-2);
}

.app__issues-list {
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

.btn--danger:hover:not(:disabled) {
  border-color: var(--dl-color-danger);
  color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
}
</style>
