<script setup lang="ts">
import { computed } from 'vue';
import type { PoolId, Upstream, UpstreamPool, UpstreamTransport } from '@/types/dns';

const props = defineProps<{
  pools: UpstreamPool[];
}>();

const emit = defineEmits<{
  (e: 'update:pools', value: UpstreamPool[]): void;
}>();

const TRANSPORTS: UpstreamTransport[] = ['udp', 'tcp', 'doh', 'dot'];

const POOL_HINTS: Record<PoolId, string> = {
  local_isp: '仅用于局域网与直连域名，不会用于境外解析',
  domestic_doh: '国内域名严格只走这一组（与境外池互斥，绝不并发抢答）',
  overseas_doh: '所有未知/境外域名的兜底池，必须走代理隧道',
};

const totalEnabled = computed(
  () => props.pools.reduce((n, p) => n + p.upstreams.filter((u) => u.enabled).length, 0),
);

function commit(next: UpstreamPool[]) {
  emit('update:pools', next);
}

function patchPool(poolIndex: number, patch: Partial<UpstreamPool>) {
  commit(props.pools.map((p, i) => (i === poolIndex ? { ...p, ...patch } : p)));
}

function patchUpstream(poolIndex: number, upstreamIndex: number, patch: Partial<Upstream>) {
  commit(
    props.pools.map((p, i) =>
      i !== poolIndex
        ? p
        : {
            ...p,
            upstreams: p.upstreams.map((u, j) => (j === upstreamIndex ? { ...u, ...patch } : u)),
          },
    ),
  );
}

function addUpstream(poolIndex: number) {
  const pool = props.pools[poolIndex];
  const isOverseas = pool.id === 'overseas_doh';
  const newUpstream: Upstream = {
    id: `${pool.id}_${Date.now().toString(36)}`,
    name: '新上游',
    address: isOverseas ? 'https://1.1.1.1/dns-query' : '223.5.5.5:53',
    transport: 'doh',
    proxy: isOverseas ? 'socks5://127.0.0.1:6153' : null,
    timeoutMs: 3000,
    enabled: true,
    weight: 1,
  };
  patchPool(poolIndex, { upstreams: [...pool.upstreams, newUpstream] });
}

function removeUpstream(poolIndex: number, upstreamIndex: number) {
  patchPool(poolIndex, {
    upstreams: props.pools[poolIndex].upstreams.filter((_, j) => j !== upstreamIndex),
  });
}

/** 表单值读取辅助，避免模板里反复写类型断言 */
function val(e: Event): string {
  return (e.target as HTMLInputElement | HTMLSelectElement).value;
}
function checked(e: Event): boolean {
  return (e.target as HTMLInputElement).checked;
}
function num(e: Event, fallback: number): number {
  const n = Number(val(e));
  return Number.isFinite(n) && n > 0 ? n : fallback;
}
</script>

<template>
  <div class="pool-editor">
    <p class="pool-editor__summary">
      共 {{ pools.length }} 个池 / {{ totalEnabled }} 个已启用上游
    </p>

    <section v-for="(pool, pi) in pools" :key="pool.id" class="pool glass-panel">
      <header class="pool__head">
        <div class="pool__title-wrap">
          <span class="pool__badge">{{ pool.id }}</span>
          <h3 class="pool__title">{{ pool.label }}</h3>
        </div>
        <label class="pool__toggle">
          <input type="checkbox" :checked="pool.enabled" @change="patchPool(pi, { enabled: checked($event) })" />
          <span>启用</span>
        </label>
      </header>

      <p class="pool__hint">{{ POOL_HINTS[pool.id] ?? pool.description }}</p>

      <div class="pool__meta">
        <label class="field">
          <span class="field__label">并发查询数</span>
          <input
            class="input input--num"
            type="number"
            min="1"
            max="8"
            :value="pool.concurrent"
            @input="patchPool(pi, { concurrent: Math.max(1, num($event, pool.concurrent)) })"
          />
        </label>
      </div>

      <ul class="upstreams">
        <li v-for="(u, ui) in pool.upstreams" :key="u.id" class="upstream">
          <div class="upstream__row">
            <label class="upstream__check">
              <input type="checkbox" :checked="u.enabled" @change="patchUpstream(pi, ui, { enabled: checked($event) })" />
            </label>

            <input
              class="input upstream__name"
              type="text"
              placeholder="名称"
              :value="u.name"
              @input="patchUpstream(pi, ui, { name: val($event) })"
            />

            <select
              class="input upstream__transport"
              :value="u.transport"
              @change="patchUpstream(pi, ui, { transport: val($event) as UpstreamTransport })"
            >
              <option v-for="t in TRANSPORTS" :key="t" :value="t">{{ t.toUpperCase() }}</option>
            </select>

            <button class="btn btn--danger btn--sm" type="button" title="删除该上游" @click="removeUpstream(pi, ui)">
              删除
            </button>
          </div>

          <div class="upstream__row">
            <input
              class="input upstream__address"
              type="text"
              placeholder="地址：https://… 或 host:port"
              :value="u.address"
              @input="patchUpstream(pi, ui, { address: val($event) })"
            />
          </div>

          <div class="upstream__row">
            <input
              class="input upstream__proxy"
              type="text"
              placeholder="代理（仅跨境池生效，如 socks5://127.0.0.1:6153）"
              :value="u.proxy ?? ''"
              @input="patchUpstream(pi, ui, { proxy: val($event) || null })"
            />
            <label class="field">
              <span class="field__label">超时(ms)</span>
              <input
                class="input input--num"
                type="number"
                min="500"
                step="500"
                :value="u.timeoutMs"
                @input="patchUpstream(pi, ui, { timeoutMs: Math.max(500, num($event, u.timeoutMs)) })"
              />
            </label>
          </div>
        </li>
      </ul>

      <button class="btn btn--sm" type="button" @click="addUpstream(pi)">＋ 添加上游</button>
    </section>
  </div>
</template>

<style scoped>
.pool-editor {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-4);
}

.pool-editor__summary {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.pool {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.pool__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--dl-space-3);
}

.pool__title-wrap {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
  min-width: 0;
}

.pool__badge {
  padding: 2px var(--dl-space-2);
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-accent-soft);
  border: 1px solid var(--dl-color-accent-border);
  color: var(--dl-color-accent);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  white-space: nowrap;
}

.pool__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.pool__toggle,
.upstream__check {
  display: inline-flex;
  align-items: center;
  gap: var(--dl-space-1);
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-secondary);
  cursor: pointer;
}

.pool__hint {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
}

.pool__meta {
  display: flex;
  gap: var(--dl-space-4);
  flex-wrap: wrap;
}

.upstreams {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
}

.upstream {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
  padding: var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--dl-color-bg-inset);
}

.upstream__row {
  display: flex;
  gap: var(--dl-space-2);
  align-items: center;
  flex-wrap: wrap;
}

.upstream__name {
  flex: 1 1 140px;
  min-width: 0;
}

.upstream__transport {
  width: 84px;
  flex: 0 0 auto;
}

.upstream__address {
  flex: 1 1 260px;
  min-width: 0;
}

.upstream__proxy {
  flex: 1 1 240px;
  min-width: 0;
}

.input {
  padding: var(--dl-space-1) var(--dl-space-2);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-elevated);
  color: var(--dl-color-text);
  font-family: inherit;
  font-size: var(--dl-font-size-sm);
  min-width: 0;
}

.input:focus {
  outline: 2px solid var(--dl-color-accent-border);
  outline-offset: 1px;
}

.input--num {
  width: 78px;
}

.field {
  display: inline-flex;
  align-items: center;
  gap: var(--dl-space-2);
}

.field__label {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
  white-space: nowrap;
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

.btn:hover {
  border-color: var(--dl-color-accent-border);
  color: var(--dl-color-accent);
  background: var(--dl-color-accent-soft);
}

.btn--sm {
  padding: 2px var(--dl-space-2);
  font-size: var(--dl-font-size-xs);
}

.btn--danger:hover {
  border-color: var(--dl-color-danger);
  color: var(--dl-color-danger);
  background: var(--dl-color-danger-soft);
}
</style>
