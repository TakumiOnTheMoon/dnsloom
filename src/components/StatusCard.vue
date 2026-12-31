<script setup lang="ts">
interface Props {
  title: string;
  status?: 'neutral' | 'success' | 'warning' | 'danger' | 'info';
  value: string;
  hint?: string;
  /** 是否在加载中（显示占位） */
  loading?: boolean;
}

withDefaults(defineProps<Props>(), {
  status: 'neutral',
  hint: '',
  loading: false,
});
</script>

<template>
  <section class="status-card glass-panel" :data-status="status">
    <header class="status-card__header">
      <span class="status-card__dot" aria-hidden="true" />
      <h2 class="status-card__title">{{ title }}</h2>
    </header>

    <p class="status-card__value" :class="{ 'status-card__value--loading': loading }">
      {{ loading ? '…' : value }}
    </p>

    <p v-if="hint" class="status-card__hint">{{ hint }}</p>
  </section>
</template>

<style scoped>
.status-card {
  display: flex;
  flex-direction: column;
  gap: var(--dl-space-2);
  padding: var(--dl-space-4);
  border: 1px solid var(--dl-color-border);
  border-radius: var(--radius-panel);
  background: var(--dl-color-bg-elevated);
  box-shadow: var(--glass-shadow-sm), inset 0 1px 0 var(--glass-specular);
  transition: border-color var(--dl-transition-fast), box-shadow var(--dl-transition-fast),
    transform var(--dl-transition-fast);
  min-width: 0;
}

.status-card:hover {
  box-shadow: var(--glass-shadow-md), inset 0 1px 0 var(--glass-specular);
  transform: translateY(-1px);
}

.status-card__header {
  display: flex;
  align-items: center;
  gap: var(--dl-space-2);
}

.status-card__dot {
  width: 8px;
  height: 8px;
  border-radius: var(--dl-radius-pill);
  background: var(--dl-color-text-muted);
  flex: 0 0 auto;
}

/* 运行中 / 正常状态：指示点呼吸灯微效 */
.status-card[data-status='success'] .status-card__dot {
  background: var(--dl-color-success);
  animation: glass-breathe 2.6s ease-in-out infinite;
}

@keyframes glass-breathe {
  0%,
  100% {
    opacity: 1;
    box-shadow: 0 0 0 0 var(--dl-color-success-soft);
  }
  50% {
    opacity: 0.72;
    box-shadow: 0 0 0 4px var(--dl-color-success-soft);
  }
}

@media (prefers-reduced-motion: reduce) {
  .status-card[data-status='success'] .status-card__dot {
    animation: none;
  }
}

.status-card[data-status='warning'] .status-card__dot {
  background: var(--dl-color-warning);
}

.status-card[data-status='danger'] .status-card__dot {
  background: var(--dl-color-danger);
}

.status-card[data-status='info'] .status-card__dot {
  background: var(--dl-color-info);
}

.status-card__title {
  font-size: var(--dl-font-size-sm);
  font-weight: var(--dl-font-weight-medium);
  color: var(--dl-color-text-secondary);
  letter-spacing: 0.02em;
}

.status-card__value {
  font-size: var(--dl-font-size-xl);
  font-weight: var(--dl-font-weight-semibold);
  line-height: var(--dl-line-height-tight);
  color: var(--dl-color-text);
  word-break: break-all;
}

.status-card__value--loading {
  color: var(--dl-color-text-muted);
}

.status-card[data-status='success'] .status-card__value {
  color: var(--dl-color-success);
}

.status-card[data-status='warning'] .status-card__value {
  color: var(--dl-color-warning);
}

.status-card[data-status='danger'] .status-card__value {
  color: var(--dl-color-danger);
}

.status-card__hint {
  font-size: var(--dl-font-size-sm);
  color: var(--dl-color-text-muted);
  word-break: break-all;
}
</style>
