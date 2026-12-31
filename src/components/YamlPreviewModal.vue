<script setup lang="ts">
import { computed, ref } from 'vue';

const props = defineProps<{
  open: boolean;
  yaml: string;
  loading?: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'refresh'): void;
}>();

const copied = ref(false);

const lineCount = computed(() => (props.yaml ? props.yaml.split('\n').length : 0));

async function copy() {
  try {
    await navigator.clipboard.writeText(props.yaml);
    copied.value = true;
    setTimeout(() => (copied.value = false), 1600);
  } catch {
    // 剪贴板不可用时退化为选中文本
    const el = document.querySelector<HTMLTextAreaElement>('.yaml-modal__code');
    el?.select();
  }
}
</script>

<template>
  <div v-if="open" class="yaml-modal" role="dialog" aria-modal="true">
    <div class="yaml-modal__backdrop" @click="emit('close')" />

    <div class="yaml-modal__dialog glass-elevated">
      <header class="yaml-modal__head">
        <div class="yaml-modal__title-wrap">
          <h2 class="yaml-modal__title">mosdns.yaml 预览</h2>
          <span class="yaml-modal__meta">{{ lineCount }} 行</span>
        </div>
        <div class="yaml-modal__actions">
          <button class="btn" type="button" :disabled="loading" @click="emit('refresh')">
            {{ loading ? '生成中…' : '重新生成' }}
          </button>
          <button class="btn btn--primary" type="button" :disabled="!yaml" @click="copy">
            {{ copied ? '已复制 ✓' : '复制 YAML' }}
          </button>
          <button class="btn" type="button" @click="emit('close')">关闭</button>
        </div>
      </header>

      <textarea
        class="yaml-modal__code"
        readonly
        spellcheck="false"
        :value="yaml"
        :placeholder="loading ? '正在生成…' : '（暂无内容）'"
      />
    </div>
  </div>
</template>

<style scoped>
.yaml-modal {
  position: fixed;
  inset: 0;
  z-index: var(--dl-z-modal);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--dl-space-6);
}

.yaml-modal__backdrop {
  position: absolute;
  inset: 0;
  background: var(--dl-color-bg);
  opacity: 0.72;
}

.yaml-modal__dialog {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-3);
  width: min(920px, 100%);
  max-height: 86vh;
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border-strong);
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
  box-shadow: var(--dl-shadow-lg);
}

.yaml-modal__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--dl-space-3);
  flex-wrap: wrap;
}

.yaml-modal__title-wrap {
  display: flex;
  align-items: baseline;
  gap: var(--dl-space-2);
}

.yaml-modal__title {
  font-size: var(--dl-font-size-lg);
  font-weight: var(--dl-font-weight-semibold);
}

.yaml-modal__meta {
  font-size: var(--dl-font-size-xs);
  color: var(--dl-color-text-muted);
  font-family: var(--dl-font-family-mono);
}

.yaml-modal__actions {
  display: flex;
  gap: var(--dl-space-2);
}

.yaml-modal__code {
  flex: 1 1 auto;
  min-height: 320px;
  padding: var(--dl-space-3);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--dl-radius-md);
  background: var(--glass-bg-code);
  color: var(--dl-color-text);
  font-family: var(--dl-font-family-mono);
  font-size: var(--dl-font-size-xs);
  line-height: var(--dl-line-height-base);
  resize: vertical;
  white-space: pre;
  overflow: auto;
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
