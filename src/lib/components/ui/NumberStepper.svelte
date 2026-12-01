<script lang="ts">
  import { Minus, Plus } from "@lucide/svelte";
  import { parseQuantityInput, roundQuantity } from "#lib/utils/number.js";

  let {
    value = $bindable(1),
    min = 1,
    max = undefined,
    step = "any",
    label,
    disabled = false,
    showBoundaryButtons = false,
    integer = false,
    requireValue = false,
  }: {
    value?: number;
    min?: number;
    max?: number;
    step?: number | "any";
    label?: string;
    disabled?: boolean;
    showBoundaryButtons?: boolean;
    integer?: boolean;
    requireValue?: boolean;
  } = $props();

  const id = $props.id();
  const errorId = `${id}-error`;

  const atMin = $derived(disabled || !Number.isFinite(value) || value <= min);
  const atMax = $derived(disabled || (max !== undefined && Number.isFinite(value) && value >= max));

  let draft = $state<string | null>(null);
  let inputError = $state("");

  // Último valor escrito por este input. Si `value` cambia a otro distinto es
  // un cambio externo y el borrador debe descartarse.
  let lastValue: number = value;

  // Mientras el usuario escribe se respeta el texto tal cual; fuera del campo se
  // muestra siempre el valor real, evitando que quede un "1.000" que vale 1.
  const text = $derived(draft ?? formatValue(value));

  function formatValue(next: number | null | undefined): string {
    return typeof next === "number" && Number.isFinite(next) ? String(next) : "";
  }

  function emit(next: number) {
    lastValue = next;
    value = next;
  }

  $effect(() => {
    const next = value;
    if (next === lastValue) return;
    lastValue = next;
    draft = null;
    inputError = "";
  });

  function clamp(next: number): number {
    const rounded = roundQuantity(next, integer);
    if (rounded < min) return min;
    if (max !== undefined && rounded > max) return max;
    return rounded;
  }

  function commit(next: number) {
    emit(next);
    draft = null;
    inputError = "";
  }

  function handleInput(event: Event) {
    const raw = (event.currentTarget as HTMLInputElement).value;
    draft = raw;

    if (raw.trim() === "") {
      inputError = "";
      emit(0);
      return;
    }

    const parsed = parseQuantityInput(raw, { integer });
    if (parsed.value === null || parsed.error) {
      inputError = parsed.error || "Ingresa una cantidad válida.";
      // Mantiene el formulario inválido hasta que se corrija el texto.
      emit(0);
      return;
    }

    inputError = "";
    emit(parsed.value);
  }

  function handleFocus() {
    inputError = "";
  }

  function handleBlur() {
    if (text.trim() === "") {
      if (requireValue) {
        inputError = "Ingresa un valor.";
        emit(0);
        return;
      }
      commit(clamp(min));
      return;
    }

    const parsed = parseQuantityInput(text, { integer });
    if (parsed.value === null || parsed.error) {
      inputError = parsed.error || "Ingresa una cantidad válida.";
      emit(0);
      return;
    }

    commit(clamp(parsed.value));
  }

  function adjustBy(delta: number) {
    if (disabled) return;
    const current = Number.isFinite(value) ? value : min;
    const stepDelta = typeof step === "number" ? delta * step : delta;
    commit(clamp(current + stepDelta));
  }

  function jumpToBoundary(bound: number) {
    if (disabled) return;
    commit(clamp(bound));
  }
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}
<div class={["stepper", { disabled, error: Boolean(inputError) }]}>
  {#if showBoundaryButtons}
    <button
      class="bound-btn"
      type="button"
      title="Ir al mínimo"
      aria-label="Ir al mínimo"
      disabled={atMin}
      onclick={() => jumpToBoundary(min)}
    >
      Mín
    </button>
  {/if}
  <button
    class="step-btn"
    type="button"
    aria-label="Disminuir"
    disabled={atMin}
    onclick={() => adjustBy(-1)}
  >
    <Minus size={14} />
  </button>
  <input
    {id}
    type="text"
    class="step-input"
    value={text}
    {disabled}
    inputmode={integer ? "numeric" : "decimal"}
    autocomplete="off"
    aria-invalid={inputError ? "true" : undefined}
    aria-describedby={inputError ? errorId : undefined}
    oninput={handleInput}
    onfocus={handleFocus}
    onblur={handleBlur}
  />
  <button
    class="step-btn"
    type="button"
    aria-label="Aumentar"
    disabled={atMax}
    onclick={() => adjustBy(1)}
  >
    <Plus size={14} />
  </button>
  {#if showBoundaryButtons && max !== undefined}
    <button
      class="bound-btn"
      type="button"
      title="Ir al máximo"
      aria-label="Ir al máximo"
      disabled={atMax}
      onclick={() => jumpToBoundary(max ?? min)}
    >
      Máx
    </button>
  {/if}
</div>
{#if inputError}
  <p class="stepper-error" id={errorId} role="alert">{inputError}</p>
{/if}

<style>
  .field-label {
    display: block;
    margin-bottom: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .stepper {
    display: flex;
    align-items: stretch;
    height: 36px;
    width: max-content;
    max-width: 100%;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    overflow: hidden;
    box-shadow: var(--shadow-xs);
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .stepper:hover:not(.disabled) {
    border-color: var(--border-strong);
  }

  .stepper:focus-within {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .stepper.error,
  .stepper.error:focus-within {
    border-color: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
  }

  .step-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 2.125rem;
    flex-shrink: 0;
    border: none;
    background: var(--surface-2);
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .bound-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 0.55rem;
    flex-shrink: 0;
    border: none;
    background: var(--surface-2);
    color: var(--text-muted);
    font-size: 0.6875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .step-btn:hover:not(:disabled),
  .bound-btn:hover:not(:disabled) {
    background: var(--surface-3);
    color: var(--text);
  }

  .step-btn:disabled,
  .bound-btn:disabled {
    opacity: 0.38;
    cursor: not-allowed;
  }

  .step-input {
    flex: none;
    width: 3.5rem;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    text-align: center;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    padding: 0 0.25rem;
  }

  .stepper-error {
    margin-top: 0.375rem;
    font-size: 0.75rem;
    color: var(--danger);
  }
</style>
