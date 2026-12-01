<script lang="ts">
  import { Search, X } from "@lucide/svelte";

  let {
    value = $bindable(""),
    placeholder = "Buscar...",
    ariaLabel,
    id,
    compact = false,
    oninput,
    onClear,
  }: {
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    id?: string;
    compact?: boolean;
    oninput?: (value: string) => void;
    onClear?: () => void;
  } = $props();

  let inputEl: HTMLInputElement | null = $state(null);

  function handleInput(event: Event) {
    const next = (event.currentTarget as HTMLInputElement).value;
    value = next;
    oninput?.(next);
  }

  function clear() {
    value = "";
    oninput?.("");
    onClear?.();
    inputEl?.focus();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && value !== "") {
      event.preventDefault();
      event.stopPropagation();
      clear();
    }
  }
</script>

<div class={["search-box", { compact }]}>
  <Search size={compact ? 15 : 16} />
  <input
    bind:this={inputEl}
    {id}
    type="text"
    class="search-input"
    {placeholder}
    aria-label={ariaLabel ?? placeholder}
    autocomplete="off"
    {value}
    oninput={handleInput}
    onkeydown={handleKeydown}
  />
  {#if value !== ""}
    <button
      type="button"
      class="clear-btn"
      title="Limpiar búsqueda"
      aria-label="Limpiar búsqueda"
      onclick={clear}
    >
      <X size={14} />
    </button>
  {/if}
</div>

<style>
  .search-box {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    height: 36px;
    padding: 0 0.5rem 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    width: 100%;
    box-shadow: var(--shadow-xs);
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease),
      background-color 0.15s var(--ease);
  }

  .search-box:hover {
    border-color: var(--border-strong);
  }

  .search-box:focus-within {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .search-box.compact {
    height: 32px;
    padding: 0 0.45rem 0 0.625rem;
    background: var(--surface-2);
    box-shadow: none;
  }

  .search-input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: none;
    outline: none;
    background: transparent;
    padding: 0;
    color: var(--text);
  }

  .search-input::placeholder {
    color: var(--text-muted);
  }

  .search-box.compact .search-input {
    font-size: 0.8125rem;
  }

  .clear-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    flex-shrink: 0;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .clear-btn:hover {
    background: var(--surface-3);
    color: var(--text);
  }
</style>
