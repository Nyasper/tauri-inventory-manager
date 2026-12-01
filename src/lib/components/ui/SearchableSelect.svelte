<script lang="ts">
  import { tick, untrack } from "svelte";
  import { ChevronDown, Search, Check, X } from "@lucide/svelte";
  import type { SelectOption } from "#lib/components/ui/select-option.js";
  import { normalizeSearch } from "#lib/utils/search.js";

  let {
    label,
    value = $bindable(""),
    options = [],
    placeholder = "Seleccionar...",
    searchPlaceholder = "Buscar...",
    disabled = false,
    clearable = false,
    onchange,
    ariaLabel,
  }: {
    label?: string;
    value?: string;
    options?: SelectOption[];
    placeholder?: string;
    searchPlaceholder?: string;
    disabled?: boolean;
    clearable?: boolean;
    onchange?: (value: string) => void;
    ariaLabel?: string;
  } = $props();

  const id = $props.id();
  const listId = `${id}-list`;

  let isOpen = $state(false);
  let searchQuery = $state("");
  let highlightedIndex = $state(0);
  let container: HTMLDivElement | null = $state(null);
  let triggerElement: HTMLButtonElement | null = $state(null);
  let searchInput: HTMLInputElement | null = $state(null);
  let listElement: HTMLUListElement | null = $state(null);
  let dropdownStyle = $state<{
    left: string;
    width: string;
    top?: string;
    bottom?: string;
    maxHeight: string;
  } | null>(null);

  function positionDropdown() {
    if (!triggerElement) return;
    const rect = triggerElement.getBoundingClientRect();
    const gap = 4;
    const viewportPadding = 12;
    const spaceBelow = window.innerHeight - rect.bottom - gap - viewportPadding;
    const spaceAbove = rect.top - gap - viewportPadding;
    const openUp = spaceBelow < 220 && spaceAbove > spaceBelow;
    const available = Math.max(120, openUp ? spaceAbove : spaceBelow);
    dropdownStyle = {
      left: `${rect.left}px`,
      width: `${rect.width}px`,
      maxHeight: `${Math.min(320, available)}px`,
      ...(openUp
        ? { bottom: `${window.innerHeight - rect.top + gap}px` }
        : { top: `${rect.bottom + gap}px` }),
    };
  }

  const selectedOption = $derived(options.find((opt) => opt.value === value));

  const filteredOptions = $derived.by(() => {
    const normQuery = normalizeSearch(searchQuery);
    if (!normQuery) return options;
    return options.filter((opt) => {
      const normLabel = normalizeSearch(opt.label);
      const normSub = opt.sublabel ? normalizeSearch(opt.sublabel) : "";
      return normLabel.includes(normQuery) || normSub.includes(normQuery);
    });
  });

  $effect(() => {
    // Escuchar cambios en la búsqueda para resetear el índice resaltado
    void searchQuery;
    highlightedIndex = 0;
  });

  $effect(() => {
    if (!isOpen) {
      searchQuery = "";
      return;
    }

    let cancelled = false;
    void tick().then(() => {
      if (!cancelled) searchInput?.focus();
    });

    untrack(() => {
      const idx = filteredOptions.findIndex((opt) => opt.value === value);
      highlightedIndex = idx >= 0 ? idx : 0;
    });

    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    if (!isOpen) return;

    function handleMouseDown(e: MouseEvent) {
      if (container && !container.contains(e.target as Node)) {
        isOpen = false;
      }
    }

    window.addEventListener("mousedown", handleMouseDown);
    return () => {
      window.removeEventListener("mousedown", handleMouseDown);
    };
  });

  $effect(() => {
    if (!isOpen) {
      dropdownStyle = null;
      return;
    }

    let cancelled = false;
    void tick().then(() => {
      if (cancelled) return;
      positionDropdown();
    });

    function handleScroll(event: Event) {
      // El scroll interno se resuelve con el `max-height` del panel; solo los
      // desplazamientos externos obligan a recalcular su posición.
      if (listElement && event.target instanceof Node && listElement.contains(event.target)) return;
      positionDropdown();
    }

    window.addEventListener("scroll", handleScroll, true);
    window.addEventListener("resize", positionDropdown);
    return () => {
      cancelled = true;
      window.removeEventListener("scroll", handleScroll, true);
      window.removeEventListener("resize", positionDropdown);
    };
  });

  function selectOption(opt: SelectOption) {
    value = opt.value;
    isOpen = false;
    onchange?.(opt.value);
  }

  function handleClear(e: MouseEvent) {
    e.stopPropagation();
    value = "";
    onchange?.("");
  }

  function toggleOpen() {
    if (disabled) return;
    isOpen = !isOpen;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (disabled) return;

    if (!isOpen) {
      if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") {
        e.preventDefault();
        isOpen = true;
      }
      return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      isOpen = false;
      triggerElement?.focus();
      return;
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (filteredOptions.length > 0) {
        highlightedIndex = (highlightedIndex + 1) % filteredOptions.length;
        scrollHighlighted();
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (filteredOptions.length > 0) {
        highlightedIndex = (highlightedIndex - 1 + filteredOptions.length) % filteredOptions.length;
        scrollHighlighted();
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (
        filteredOptions.length > 0 &&
        highlightedIndex >= 0 &&
        highlightedIndex < filteredOptions.length
      ) {
        selectOption(filteredOptions[highlightedIndex]);
      }
    }
  }

  function scrollHighlighted() {
    if (!listElement) return;
    const item = listElement.children[highlightedIndex] as HTMLElement | undefined;
    item?.scrollIntoView({ block: "nearest" });
  }
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}

<div
  class={["searchable-select", { disabled, open: isOpen }]}
  bind:this={container}
  onkeydown={handleKeydown}
  role="presentation"
>
  <div class="trigger-wrap">
    <button
      {id}
      bind:this={triggerElement}
      type="button"
      class="trigger"
      onclick={toggleOpen}
      {disabled}
      aria-haspopup="listbox"
      aria-expanded={isOpen}
      aria-controls={listId}
      aria-label={ariaLabel ?? label}
    >
      <span
        class={[
          "value-text",
          {
            placeholder: !selectedOption || !selectedOption.label,
            "has-clear": clearable && Boolean(value) && !disabled,
          },
        ]}
      >
        {selectedOption ? selectedOption.label : placeholder}
      </span>
      <ChevronDown class="chevron" size={16} />
    </button>
    {#if clearable && value && !disabled}
      <button
        type="button"
        class="clear-btn"
        title="Limpiar selección"
        aria-label="Limpiar selección"
        onclick={handleClear}
      >
        <X size={14} />
      </button>
    {/if}
  </div>

  {#if isOpen}
    <div
      class={["dropdown", { positioned: dropdownStyle !== null }]}
      style:left={dropdownStyle?.left}
      style:width={dropdownStyle?.width}
      style:top={dropdownStyle?.top}
      style:bottom={dropdownStyle?.bottom}
      style:max-height={dropdownStyle?.maxHeight}
    >
      <div class="search-wrap">
        <Search size={14} class="search-icon" />
        <input
          bind:this={searchInput}
          type="text"
          class="search-input"
          placeholder={searchPlaceholder}
          bind:value={searchQuery}
          autocomplete="off"
        />
        {#if searchQuery}
          <button
            type="button"
            class="search-clear"
            title="Borrar búsqueda"
            aria-label="Borrar búsqueda"
            onclick={() => (searchQuery = "")}
          >
            <X size={12} />
          </button>
        {/if}
      </div>

      <ul id={listId} class="options-list" role="listbox" bind:this={listElement}>
        {#if filteredOptions.length === 0}
          <li class="no-options">No se encontraron resultados</li>
        {:else}
          {#each filteredOptions as option, index (option.value)}
            {@const isSelected = option.value === value}
            {@const isHighlighted = index === highlightedIndex}
            <li role="none">
              <button
                type="button"
                role="option"
                aria-selected={isSelected}
                class={["option-item", { selected: isSelected, highlighted: isHighlighted }]}
                onclick={() => selectOption(option)}
                onmouseenter={() => (highlightedIndex = index)}
              >
                <div class="option-content">
                  <span class="option-label">{option.label}</span>
                  {#if option.sublabel}
                    <span class="option-sublabel">{option.sublabel}</span>
                  {/if}
                </div>
                {#if isSelected}
                  <Check size={14} class="check-icon" />
                {/if}
              </button>
            </li>
          {/each}
        {/if}
      </ul>
    </div>
  {/if}
</div>

<style>
  .field-label {
    display: block;
    margin-bottom: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .searchable-select {
    position: relative;
    width: 100%;
  }

  .trigger-wrap {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
  }

  .trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    height: 36px;
    padding: 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    font-size: 0.875rem;
    text-align: left;
    outline: none;
    cursor: pointer;
    user-select: none;
    box-shadow: var(--shadow-xs);
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .trigger:hover:not(:disabled) {
    border-color: var(--border-strong);
  }

  .searchable-select.open .trigger,
  .trigger:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .searchable-select.disabled .trigger {
    background: var(--surface-2);
    opacity: 0.65;
    cursor: not-allowed;
  }

  .value-text {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .value-text.has-clear {
    padding-right: 1.5rem;
  }

  .value-text.placeholder {
    color: var(--text-muted);
  }

  .clear-btn {
    position: absolute;
    right: 2.25rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.12s var(--ease),
      color 0.12s var(--ease);
  }

  .clear-btn:hover {
    color: var(--text);
    background: var(--surface-3);
  }

  .searchable-select :global(.chevron) {
    color: var(--text-muted);
    transition: transform 0.15s var(--ease);
  }

  .searchable-select.open :global(.chevron) {
    transform: rotate(180deg);
  }

  .dropdown {
    position: fixed;
    display: flex;
    flex-direction: column;
    z-index: 60;
    background: var(--surface-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    animation: fadeIn 0.12s var(--ease);
  }

  .dropdown:not(.positioned) {
    visibility: hidden;
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .search-wrap {
    position: relative;
    display: flex;
    align-items: center;
    padding: 0.45rem 0.5rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
    flex-shrink: 0;
  }

  .search-wrap :global(.search-icon) {
    position: absolute;
    left: 0.9rem;
    color: var(--text-muted);
    pointer-events: none;
  }

  .search-input {
    width: 100%;
    height: 30px;
    padding: 0 1.75rem 0 1.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-xs);
    background: var(--surface);
    color: var(--text);
    font-size: 0.8125rem;
    outline: none;
    transition: border-color 0.15s var(--ease);
  }

  .search-input:focus {
    border-color: var(--primary);
  }

  .search-clear {
    position: absolute;
    right: 0.8rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 2px;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
  }

  .search-clear:hover {
    color: var(--text);
    background: var(--surface-3);
  }

  .options-list {
    list-style: none;
    margin: 0;
    padding: 0.3rem;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .option-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 0.45rem 0.625rem;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 0.8125rem;
    font-family: inherit;
    text-align: left;
    color: var(--text);
    cursor: pointer;
    user-select: none;
    transition: background-color 0.1s var(--ease);
  }

  .option-item.highlighted {
    background: var(--surface-2);
  }

  .option-item.selected {
    background: var(--primary-soft);
    color: var(--primary);
    font-weight: 600;
  }

  .option-content {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .option-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .option-sublabel {
    font-size: 0.6875rem;
    color: var(--text-muted);
  }

  .option-item :global(.check-icon) {
    color: var(--primary);
    flex-shrink: 0;
    margin-left: 0.5rem;
  }

  .no-options {
    padding: 1rem 0.75rem;
    font-size: 0.8125rem;
    color: var(--text-muted);
    text-align: center;
  }
</style>
