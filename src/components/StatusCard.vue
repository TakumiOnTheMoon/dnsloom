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
  <section class="status-card" :data-status="status">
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
  border-radius: var(--dl-radius-lg);
  background: var(--dl-color-bg-elevated);
  box-shadow: var(--dl-shadow-sm);
  transition: border-color var(--dl-transition-fast), box-shadow var(--dl-transition-fast);
  min-width: 0;
}

.status-card:hover {
  box-shadow: var(--dl-shadow-md);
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

.status-card[data-status='success'] .status-card__dot {
  background: var(--dl-color-success);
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
