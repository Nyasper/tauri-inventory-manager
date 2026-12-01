<script lang="ts">
  let {
    label,
    value = $bindable(""),
    placeholder = "",
    rows = 3,
    disabled = false,
  }: {
    label?: string;
    value?: string;
    placeholder?: string;
    rows?: number;
    disabled?: boolean;
  } = $props();

  const id = $props.id();
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}
<textarea {id} bind:value {placeholder} {rows} {disabled} class="textarea" autocomplete="off"
></textarea>

<style>
  .field-label {
    display: block;
    margin-bottom: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .textarea {
    width: 100%;
    padding: 0.55rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    outline: none;
    resize: vertical;
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .textarea:hover:not(:disabled) {
    border-color: var(--border-strong);
  }

  .textarea:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .textarea:disabled {
    background: var(--surface-2);
    opacity: 0.7;
    cursor: not-allowed;
  }

  .textarea::placeholder {
    color: var(--text-muted);
  }
</style>
