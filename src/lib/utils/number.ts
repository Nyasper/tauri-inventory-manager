/** Límite numérico compartido con las validaciones del backend. */
export const MAX_QUANTITY = 1_000_000_000;

export const MAX_DECIMALS = 6;

export interface ParsedQuantityInput {
  /** Valor numérico interpretado, o `null` si el texto no es válido o está vacío. */
  value: number | null;
  /** Mensaje para mostrar al usuario; vacío cuando el texto es válido o está vacío. */
  error: string;
}

const INTEGER_PATTERN = /^\d+$/;
const DECIMAL_PATTERN = /^\d*(?:[.,]\d*)?$/;

/** Redondea a entero o a la precisión decimal admitida por el backend. */
export function roundQuantity(value: number, integer = false): number {
  return integer ? Math.round(value) : Math.round(value * 1e6) / 1e6;
}

/**
 * Interpreta el texto de un input numérico sin depender de la configuración regional
 * del navegador. En modo entero rechaza separadores decimales y de miles (por ejemplo
 * `1.000`), en lugar de convertirlos silenciosamente en `1`.
 */
export function parseQuantityInput(
  raw: string,
  { integer = false }: { integer?: boolean } = {},
): ParsedQuantityInput {
  const text = raw.trim();
  if (text === "") return { value: null, error: "" };

  if (integer) {
    if (!INTEGER_PATTERN.test(text)) {
      return {
        value: null,
        error: "Solo se admiten números enteros, sin separadores de miles (por ejemplo, 1000).",
      };
    }
  } else if (!DECIMAL_PATTERN.test(text) || !/\d/.test(text)) {
    return { value: null, error: "Ingresa un número válido." };
  }

  const normalized = integer ? text : text.replace(",", ".");
  const value = Number(normalized);
  if (!Number.isFinite(value)) return { value: null, error: "Ingresa un número válido." };

  if (!integer) {
    const decimals = normalized.split(".")[1]?.length ?? 0;
    if (decimals > MAX_DECIMALS) {
      return { value: null, error: `Se admiten hasta ${MAX_DECIMALS} decimales.` };
    }
  }

  if (value > MAX_QUANTITY) {
    return { value: null, error: "La cantidad máxima es 1.000.000.000." };
  }

  return { value: roundQuantity(value, integer), error: "" };
}
