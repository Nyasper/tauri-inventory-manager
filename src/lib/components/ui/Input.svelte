<script lang="ts">
  let {
    label,
    ariaLabel,
    value = $bindable(""),
    placeholder = "",
    type = "text",
    disabled = false,
  }: {
    label?: string;
    ariaLabel?: string;
    value?: string;
    placeholder?: string;
    type?: string;
    disabled?: boolean;
  } = $props();

  const id = $props.id();
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}
<input
  {id}
  {type}
  bind:value
  {placeholder}
  {disabled}
  aria-label={ariaLabel}
  class="input"
  autocomplete="off"
/>

<style>
  .field-label {
    display: block;
    margin-bottom: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .input {
    width: 100%;
    height: 36px;
    padding: 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    outline: none;
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease),
      background-color 0.15s var(--ease);
  }

  .input:hover:not(:disabled) {
    border-color: var(--border-strong);
  }

  .input:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .input:disabled {
    background: var(--surface-2);
    opacity: 0.7;
    cursor: not-allowed;
  }

  .input::placeholder {
    color: var(--text-muted);
  }
</style>
