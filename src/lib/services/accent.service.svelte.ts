import type { AccentColor } from "#lib/types.js";

export interface Accent {
  id: AccentColor;
  label: string;
  light: { primary: string; hover: string; soft: string };
  dark: { primary: string; hover: string; soft: string };
}

export const ACCENTS: Accent[] = [
  {
    id: "blue",
    label: "Azul",
    light: { primary: "#2563eb", hover: "#1d4ed8", soft: "rgba(37, 99, 235, 0.1)" },
    dark: { primary: "#3b82f6", hover: "#60a5fa", soft: "rgba(59, 130, 246, 0.16)" },
  },
  {
    id: "violet",
    label: "Violeta",
    light: { primary: "#7c3aed", hover: "#6d28d9", soft: "rgba(124, 58, 237, 0.1)" },
    dark: { primary: "#8b5cf6", hover: "#a78bfa", soft: "rgba(139, 92, 246, 0.18)" },
  },
  {
    id: "emerald",
    label: "Esmeralda",
    light: { primary: "#059669", hover: "#047857", soft: "rgba(5, 150, 105, 0.1)" },
    dark: { primary: "#10b981", hover: "#34d399", soft: "rgba(16, 185, 129, 0.16)" },
  },
  {
    id: "amber",
    label: "Ámbar",
    light: { primary: "#d97706", hover: "#b45309", soft: "rgba(217, 119, 6, 0.11)" },
    dark: { primary: "#f59e0b", hover: "#fbbf24", soft: "rgba(245, 158, 11, 0.16)" },
  },
  {
    id: "rose",
    label: "Rosa",
    light: { primary: "#e11d48", hover: "#be123c", soft: "rgba(225, 29, 72, 0.1)" },
    dark: { primary: "#f43f5e", hover: "#fb7185", soft: "rgba(244, 63, 94, 0.16)" },
  },
  {
    id: "teal",
    label: "Teal",
    light: { primary: "#0d9488", hover: "#0f766e", soft: "rgba(13, 148, 136, 0.1)" },
    dark: { primary: "#14b8a6", hover: "#2dd4bf", soft: "rgba(20, 184, 166, 0.16)" },
  },
  {
    id: "slate",
    label: "Gris",
    light: { primary: "#475569", hover: "#334155", soft: "rgba(71, 85, 105, 0.11)" },
    dark: { primary: "#94a3b8", hover: "#cbd5e1", soft: "rgba(148, 163, 184, 0.16)" },
  },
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
    document.documentElement.setAttribute("data-accent", this.accent);
  }
}

export const accentService = new AccentService();
