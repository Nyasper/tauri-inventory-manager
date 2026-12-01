<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Component } from "svelte";
  import type { LucideProps } from "@lucide/svelte";

  let {
    children,
    variant = "primary",
    size = "md",
    type = "button",
    icon,
    disabled = false,
    onclick,
    ariaLabel,
    title,
    form,
  }: {
    children?: Snippet;
    variant?: "primary" | "secondary" | "ghost" | "danger";
    size?: "sm" | "md";
    type?: "button" | "submit";
    icon?: Component<LucideProps>;
    disabled?: boolean;
    onclick?: (event: MouseEvent) => void;
    ariaLabel?: string;
    title?: string;
    form?: string;
  } = $props();
</script>

<button
  {type}
  {form}
  {disabled}
  class={["btn", `btn-${variant}`, `btn-${size}`, { "icon-only": !children }]}
  {onclick}
  aria-label={ariaLabel}
  {title}
>
  {#if icon}
    {@const Icon = icon}
    <Icon size={size === "sm" ? 14 : 16} />
  {/if}
  {#if children}
    <span>{@render children()}</span>
  {/if}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.45rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-weight: 500;
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      border-color 0.15s var(--ease),
      color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
    white-space: nowrap;
    user-select: none;
  }

  .btn:disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }

  .btn-md {
    height: 36px;
    padding: 0 0.875rem;
    font-size: 0.875rem;
  }

  .btn-sm {
    height: 30px;
    padding: 0 0.65rem;
    font-size: 0.8125rem;
  }

  .btn.icon-only {
    width: 36px;
    padding: 0;
  }

  .btn-sm.icon-only {
    width: 30px;
    padding: 0;
  }

  .btn-primary {
    background: var(--primary);
    color: var(--primary-foreground);
    box-shadow:
      var(--shadow-xs),
      inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }

  .btn-primary:hover:not(:disabled) {
    background: var(--primary-hover);
    box-shadow: var(--shadow-sm);
  }

  .btn-secondary {
    background: var(--surface);
    color: var(--text);
    border-color: var(--border);
    box-shadow: var(--shadow-xs);
  }

  .btn-secondary:hover:not(:disabled) {
    background: var(--surface-2);
    border-color: var(--border-strong);
  }

  .btn-ghost {
    background: transparent;
    color: var(--text-muted);
  }

  .btn-ghost:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  .btn-danger {
    background: var(--danger-bg);
    color: #ffffff;
    box-shadow:
      var(--shadow-xs),
      inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }

  .btn-danger:hover:not(:disabled) {
    background: var(--danger-bg-hover);
    box-shadow: var(--shadow-sm);
  }
</style>
