<script lang="ts">
  import { parseQuantityInput } from "#lib/utils/number.js";
  import { formatNumber } from "#lib/utils/format.js";

  let {
    label,
    value = $bindable(null),
    integer = false,
    min = undefined,
    max = undefined,
    placeholder = "",
    disabled = false,
  }: {
    label?: string;
    value?: number | null;
    integer?: boolean;
    min?: number;
    max?: number;
    placeholder?: string;
    disabled?: boolean;
  } = $props();

  const id = $props.id();
  const errorId = `${id}-error`;

  let draft = $state<string | null>(null);
  let inputError = $state("");

  // Último valor escrito por este input. Si `value` cambia a otro distinto es
  // un cambio externo y el borrador debe descartarse.
  let lastValue: number | null = value;

  // Mientras el usuario escribe se respeta el texto tal cual; fuera del campo se
  // muestra siempre el valor real, evitando que quede un "1.000" que vale 1.
  const text = $derived(draft ?? formatValue(value));

  function formatValue(next: number | null | undefined): string {
    return typeof next === "number" && Number.isFinite(next) ? String(next) : "";
  }

  function emit(next: number | null) {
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

  function rangeError(next: number): string {
    if (min !== undefined && next < min) {
      return `El valor mínimo es ${formatNumber(min)}.`;
    }
    if (max !== undefined && next > max) {
      return `El valor máximo es ${formatNumber(max)}.`;
    }
    return "";
  }

  function parse(raw: string): { value: number | null; error: string } {
    if (raw.trim() === "") return { value: null, error: "" };
    const parsed = parseQuantityInput(raw, { integer });
    if (parsed.value === null || parsed.error) {
      return { value: null, error: parsed.error || "Ingresa un número válido." };
    }
    const error = rangeError(parsed.value);
    return { value: error ? null : parsed.value, error };
  }

  function handleInput(event: Event) {
    const raw = (event.currentTarget as HTMLInputElement).value;
    draft = raw;
    const parsed = parse(raw);
    inputError = parsed.error;
    emit(parsed.value);
  }

  function handleFocus() {
    inputError = "";
  }

  function handleBlur() {
    if (draft === null) return;
    const parsed = parse(draft);
    inputError = parsed.error;
    emit(parsed.value);
    // Si el texto no es válido se conserva para que el usuario pueda corregirlo.
    if (!parsed.error) draft = null;
  }
</script>

{#if label}
  <label class="field-label" for={id}>{label}</label>
{/if}
<input
  {id}
  type="text"
  class={["input", { error: Boolean(inputError) }]}
  value={text}
  {placeholder}
  {disabled}
  inputmode={integer ? "numeric" : "decimal"}
  autocomplete="off"
  aria-invalid={inputError ? "true" : undefined}
  aria-describedby={inputError ? errorId : undefined}
  oninput={handleInput}
  onfocus={handleFocus}
  onblur={handleBlur}
/>
{#if inputError}
  <p class="input-error" id={errorId} role="alert">{inputError}</p>
{/if}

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
    font-variant-numeric: tabular-nums;
    outline: none;
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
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

  .input.error,
  .input.error:focus {
    border-color: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
  }

  .input::placeholder {
    color: var(--text-muted);
  }

  .input-error {
    margin-top: 0.375rem;
    font-size: 0.75rem;
    color: var(--danger);
  }
</style>
