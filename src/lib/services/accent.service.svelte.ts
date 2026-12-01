import type { AccentColor } from "#lib/types.js";

interface Accent {
  id: AccentColor;
  label: string;
  light: { primary: string };
  dark: { primary: string };
}

export const ACCENTS: Accent[] = [
  { id: "blue", label: "Azul", light: { primary: "#2563eb" }, dark: { primary: "#3b82f6" } },
  { id: "violet", label: "Violeta", light: { primary: "#7c3aed" }, dark: { primary: "#8b5cf6" } },
  {
    id: "emerald",
    label: "Esmeralda",
    light: { primary: "#059669" },
    dark: { primary: "#10b981" },
  },
  { id: "amber", label: "Ámbar", light: { primary: "#d97706" }, dark: { primary: "#f59e0b" } },
  { id: "rose", label: "Rosa", light: { primary: "#e11d48" }, dark: { primary: "#f43f5e" } },
  { id: "teal", label: "Teal", light: { primary: "#0d9488" }, dark: { primary: "#14b8a6" } },
  { id: "slate", label: "Gris", light: { primary: "#475569" }, dark: { primary: "#94a3b8" } },
];

const STORAGE_KEY = "accent";

class AccentService {
  accent = $state<AccentColor>("blue");

  constructor() {
    this.accent = this.load();
    this.persistAndApply();
  }

  setAccent(accent: AccentColor): void {
    this.accent = accent;
    this.persistAndApply();
  }

  private load(): AccentColor {
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      return ACCENTS.some((a) => a.id === stored) ? (stored as AccentColor) : "blue";
    } catch {
      return "blue";
    }
  }

  private persistAndApply(): void {
    try {
      localStorage.setItem(STORAGE_KEY, this.accent);
    } catch {
      /* ignore */
    }
    if (typeof document !== "undefined") {
      document.documentElement.setAttribute("data-accent", this.accent);
    }
  }
}

export const accentService = new AccentService();
