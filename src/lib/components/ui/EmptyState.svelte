<script lang="ts">
  import type { Component } from "svelte";
  import type { LucideProps } from "@lucide/svelte";
  import { Box, Plus } from "@lucide/svelte";
  import Button from "./Button.svelte";

  let {
    icon: Icon = Box,
    title,
    description,
    actionLabel,
    onAction,
  }: {
    icon?: Component<LucideProps>;
    title: string;
    description?: string;
    actionLabel?: string;
    onAction?: () => void;
  } = $props();
</script>

<div class="empty">
  <div class="empty-icon">
    <Icon size={28} />
  </div>
  <h3>{title}</h3>
  {#if description}
    <p>{description}</p>
  {/if}
  {#if actionLabel && onAction}
    <div class="empty-action">
      <Button icon={Plus} onclick={onAction}>{actionLabel}</Button>
    </div>
  {/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.55rem;
    padding: 3.5rem 1.5rem;
    text-align: center;
    background: var(--surface);
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius);
  }

  .empty-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 58px;
    height: 58px;
    border-radius: var(--radius);
    background: var(--primary-soft);
    color: var(--primary);
    border: 1px solid var(--primary-border);
    box-shadow: var(--shadow-xs);
    margin-bottom: 0.35rem;
  }

  h3 {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text);
  }

  p {
    color: var(--text-muted);
    font-size: 0.875rem;
    max-width: 360px;
    line-height: 1.5;
  }

  .empty-action {
    margin-top: 0.625rem;
  }
</style>
