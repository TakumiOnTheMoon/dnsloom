<script setup lang="ts">
import RulesetCard from '@/components/RulesetCard.vue';
import type { LeakProtection } from '@/types/dns';

const props = defineProps<{
  modelValue: LeakProtection;
  listen: string;
  apiPort: number;
}>();

const emit = defineEmits<{
  (e: 'update:modelValue', value: LeakProtection): void;
  (e: 'update:listen', value: string): void;
  (e: 'update:apiPort', value: number): void;
  (e: 'save'): void;
}>();

function patch(p: Partial<LeakProtection>) {
  emit('update:modelValue', { ...props.modelValue, ...p });
}

function val(e: Event): string {
  return (e.target as HTMLInputElement | HTMLTextAreaElement).value;
}
function checked(e: Event): boolean {
  return (e.target as HTMLInputElement).checked;
}

/** 把多行文本解析为去重域名列表 */
function parseDomains(text: string): string[] {
  return Array.from(
    new Set(
      text
        .split(/\r?\n/)
        .map((s) => s.trim())
        .filter(Boolean),
    ),
  );
}
</script>

<template>
  <section class="panel glass-panel">
    <h2 class="panel__title">防泄漏策略</h2>

    <div class="panel__group">
      <h3 class="panel__subtitle">监听与 API</h3>
      <div class="panel__row">
        <label class="field">
          <span class="field__label">DNS 监听地址</span>
          <input
            class="input"
            type="text"
            :value="listen"
            placeholder="127.0.0.1:5335"
            @input="emit('update:listen', val($event))"
          />
        </label>
        <label class="field">
          <span class="field__label">API 端口</span>
          <input
            class="input input--num"
            type="number"
            min="1024"
            max="65535"
            :value="apiPort"
            @input="emit('update:apiPort', Number(val($event)) || 9091)"
          />
        </label>
      </div>
      <p class="panel__hint">
        默认 127.0.0.1:5335（5353 会被系统 mDNS 占用）；绝不占用系统 53 端口。
      </p>
    </div>

    <div class="panel__group">
      <h3 class="panel__subtitle">代理隧道绑定</h3>
      <label class="field field--block">
        <span class="field__label">境外加密池代理（socks5 / http）</span>
        <input
          class="input"
          type="text"
          :value="modelValue.proxyUrl ?? ''"
          placeholder="socks5://127.0.0.1:6153"
          @input="patch({ proxyUrl: val($event) || null })"
        />
      </label>
      <p class="panel__hint">
        填写后，跨境池每个上游都会写入 socks5 代理，查询经隧道出网，绝不直连泄漏。
      </p>
    </div>

    <div class="panel__group">
      <h3 class="panel__subtitle">过滤与防抢答</h3>
      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.blockPlainDns"
          @change="patch({ blockPlainDns: checked($event) })"
        />
        <span>
          <strong>禁止非加密上游作为最终解析</strong>
          <em>避免明文 DNS 泄漏</em>
        </span>
      </label>

      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.antiHijack"
          @change="patch({ antiHijack: checked($event) })"
        />
        <span>
          <strong>开启防抢答</strong>
          <em>丢弃未匹配到规则的应答</em>
        </span>
      </label>

      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.strictResponseSource"
          @change="patch({ strictResponseSource: checked($event) })"
        />
        <span>
          <strong>严格校验应答来源</strong>
          <em>丢弃来自非预期上游的应答</em>
        </span>
      </label>

      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.forceEncryptedOverseas"
          @change="patch({ forceEncryptedOverseas: checked($event) })"
        />
        <span>
          <strong>境外强制加密通道</strong>
          <em>命中境外规则的域名只走 DoH / DoT</em>
        </span>
      </label>

      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.blockAaaaForOverseas"
          @change="patch({ blockAaaaForOverseas: checked($event) })"
        />
        <span>
          <strong>屏蔽 AAAA（IPv6）记录</strong>
          <em>减少 IPv6 直连造成的泄漏</em>
        </span>
      </label>

      <label class="check">
        <input
          type="checkbox"
          :checked="modelValue.blockHttpsRecord"
          @change="patch({ blockHttpsRecord: checked($event) })"
        />
        <span>
          <strong>屏蔽 HTTPS/SVCB（TYPE65）</strong>
          <em>避免客户端拿到 IP 后绕过本地解析</em>
        </span>
      </label>
    </div>

    <div class="panel__group">
      <h3 class="panel__subtitle">附加国内直连域名</h3>
      <textarea
        class="textarea"
        rows="4"
        :value="modelValue.domesticDomains.join('\n')"
        placeholder="每行一条，按 domain-suffix 匹配，例如：cn / taobao.com"
        @input="patch({ domesticDomains: parseDomains(val($event)) })"
      />
      <p class="panel__hint">这些后缀会并入国内直连匹配，与境外池互斥。</p>
    </div>

    <RulesetCard
      :use-geosite-rules="modelValue.useGeositeRules"
      :ruleset-mirror="modelValue.rulesetMirror ?? ''"
      @update:use-geosite-rules="patch({ useGeositeRules: $event })"
      @update:ruleset-mirror="patch({ rulesetMirror: $event || null })"
      @save="emit('save')"
    />
  </section>
</template>

<style scoped>
.panel {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-5);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
}

.panel__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.panel__group {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
}

.panel__subtitle {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
  color: var(--dl-color-text-secondary);
  letter-spacing: 0.02em;
}

.panel__row {
  display: flex;
  gap: var(--dl-space-4);
  flex-wrap: wrap;
}

.panel__hint {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.field {
  display: inline-flex;
  flex-direction: column;
  gap: var(--dl-space-1);
  min-width: 0;
  flex: 1 1 220px;
}

.field--block {
  width: 100%;
}

.field__label {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}

.input,
.textarea {
  padding: var(--dl-space-1) var(--dl-space-2);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-inset);
  color: var(--dl-color-text);
  font-family: inherit;
  font-size: var(--dl-font-size-sm);
  min-width: 0;
  width: 100%;
}

.textarea {
  font-family: var(--dl-font-family-mono);
  resize: vertical;
}

.input:focus,
.textarea:focus {
  outline: 2px solid var(--dl-color-accent-border);
  outline-offset: 1px;
}

.input--num {
  flex: 0 0 auto;
  width: 96px;
}

.check {
  display: flex;
  align-items: flex-start;
  gap: var(--dl-space-2);
  padding: var(--dl-space-2);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-sm);
  background: var(--dl-color-bg-inset);
  cursor: pointer;
}

.check input {
  margin-top: 2px;
}

.check span {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.check strong {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
}

.check em {
  font-style: normal;
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
}
</style>
