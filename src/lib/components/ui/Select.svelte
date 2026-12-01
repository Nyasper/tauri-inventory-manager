<script lang="ts">
  import { ChevronDown } from "@lucide/svelte";
  import type { SelectOption } from "#lib/components/ui/select-option.js";

  let {
    label,
    value = $bindable(""),
    options = [],
    placeholder,
    onchange,
    ariaLabel,
    disabled = false,
  }: {
    label?: string;
    value?: string;
    options?: SelectOption[];
    placeholder?: string;
    onchange?: (event: Event) => void;
    ariaLabel?: string;
    disabled?: boolean;
  } = $props();

  const id = $props.id();
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}
<div class="wrap">
  <select
    {id}
    bind:value
    {onchange}
    class="select"
    autocomplete="off"
    aria-label={ariaLabel}
    {disabled}
  >
    {#if placeholder}
      <option value="" disabled>{placeholder}</option>
    {/if}
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
  <ChevronDown class="chevron" size={16} />
</div>

<style>
  .field-label {
    display: block;
    margin-bottom: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .select {
    width: 100%;
    height: 36px;
    padding: 0 2rem 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    outline: none;
    cursor: pointer;
    appearance: none;
    box-shadow: var(--shadow-xs);
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease),
      background-color 0.15s var(--ease);
  }

  .select:hover:not(:disabled) {
    border-color: var(--border-strong);
  }

  .select:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .select:disabled {
    background: var(--surface-2);
    opacity: 0.65;
    cursor: not-allowed;
  }

  .wrap :global(.chevron) {
    position: absolute;
    right: 0.625rem;
    pointer-events: none;
    color: var(--text-muted);
  }
</style>
