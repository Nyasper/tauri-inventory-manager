import { goto } from "$app/navigation";
import { page } from "$app/state";
import HelpModal from "#lib/components/help/HelpModal.svelte";
import SettingsModal from "#lib/components/settings/SettingsModal.svelte";
import CommandPaletteModal from "#lib/components/ui/CommandPaletteModal.svelte";
import ProductFormModal from "#lib/components/products/ProductFormModal.svelte";
import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
import SupplierFormModal from "#lib/components/suppliers/SupplierFormModal.svelte";
import { modalService } from "#lib/services/modal.service.svelte.js";
import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
import { themeService } from "#lib/services/theme.service.svelte.js";
import type { AnyComponent } from "#lib/types.js";

export const IS_MAC = typeof navigator !== "undefined" && /mac/i.test(navigator.platform);
const PRIMARY_MOD_LABEL = IS_MAC ? "⌘" : "Ctrl";

export const NAV_BACK_KEYS = IS_MAC ? "⌘ + ←" : "Alt + ←";
export const NAV_FORWARD_KEYS = IS_MAC ? "⌘ + →" : "Alt + →";
export const PALETTE_KEYS = `${PRIMARY_MOD_LABEL} + K`;
export const PALETTE_KEYS_COMPACT = IS_MAC ? "⌘K" : "Ctrl+K";

type ShortcutId =
  | "palette"
  | "new-record"
  | "help"
  | "settings"
  | "theme"
  | "nav-back"
  | "nav-forward"
  | "view-dashboard"
  | "view-products"
  | "view-movements"
  | "view-suppliers";

interface KeyCombo {
  key: string;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  /** Si es `true`, no se dispara cuando el foco está dentro de un campo editable. */
  ignoreInEditable?: boolean;
}

export interface Shortcut {
  id: ShortcutId;
  keys: string;
  description: string;
  combo: KeyCombo;
  aliases?: KeyCombo[];
  requiresNoOpenModals: boolean;
  /** Si es `true`, evita el comportamiento nativo del WebView aunque haya un modal abierto. */
  preventWhenBlocked?: boolean;
}

const SHORTCUTS: Shortcut[] = [
  {
    id: "palette",
    keys: PALETTE_KEYS,
    description: "Abrir o cerrar la búsqueda rápida global",
    combo: { key: "k", ctrl: true },
    requiresNoOpenModals: false,
  },
  {
    id: "new-record",
    keys: `${PRIMARY_MOD_LABEL} + N`,
    description: "Nuevo registro según la vista activa (producto, movimiento o proveedor)",
    combo: { key: "n", ctrl: true },
    requiresNoOpenModals: true,
  },
  {
    id: "help",
    keys: "F1",
    description: "Abrir o cerrar el manual de ayuda",
    combo: { key: "F1" },
    requiresNoOpenModals: false,
  },
  {
    id: "settings",
    keys: `${PRIMARY_MOD_LABEL} + O`,
    description: "Abrir o cerrar la configuración",
    combo: { key: "o", ctrl: true },
    requiresNoOpenModals: false,
  },
  {
    id: "theme",
    keys: `${PRIMARY_MOD_LABEL} + T`,
    description: "Alternar entre modo claro y oscuro",
    combo: { key: "t", ctrl: true },
    requiresNoOpenModals: false,
  },
  {
    id: "nav-back",
    keys: NAV_BACK_KEYS,
    description: "Ir atrás en el historial de navegación",
    combo: IS_MAC
      ? { key: "ArrowLeft", ctrl: true, ignoreInEditable: true }
      : { key: "ArrowLeft", alt: true, ignoreInEditable: true },
    aliases: [
      ...(IS_MAC ? [{ key: "ArrowLeft", alt: true, ignoreInEditable: true }] : []),
      { key: "BrowserBack" },
    ],
    requiresNoOpenModals: true,
    preventWhenBlocked: true,
  },
  {
    id: "nav-forward",
    keys: NAV_FORWARD_KEYS,
    description: "Ir adelante en el historial de navegación",
    combo: IS_MAC
      ? { key: "ArrowRight", ctrl: true, ignoreInEditable: true }
      : { key: "ArrowRight", alt: true, ignoreInEditable: true },
    aliases: [
      ...(IS_MAC ? [{ key: "ArrowRight", alt: true, ignoreInEditable: true }] : []),
      { key: "BrowserForward" },
    ],
    requiresNoOpenModals: true,
    preventWhenBlocked: true,
  },
  {
    id: "view-dashboard",
    keys: `${PRIMARY_MOD_LABEL} + 1`,
    description: "Ir al Dashboard",
    combo: { key: "1", ctrl: true },
    requiresNoOpenModals: true,
  },
  {
    id: "view-products",
    keys: `${PRIMARY_MOD_LABEL} + 2`,
    description: "Ir a Productos",
    combo: { key: "2", ctrl: true },
    requiresNoOpenModals: true,
  },
  {
    id: "view-movements",
    keys: `${PRIMARY_MOD_LABEL} + 3`,
    description: "Ir a Movimientos",
    combo: { key: "3", ctrl: true },
    requiresNoOpenModals: true,
  },
  {
    id: "view-suppliers",
    keys: `${PRIMARY_MOD_LABEL} + 4`,
    description: "Ir a Proveedores",
    combo: { key: "4", ctrl: true },
    requiresNoOpenModals: true,
  },
];

const VIEW_ROUTES: Partial<Record<ShortcutId, string>> = {
  "view-dashboard": "/",
  "view-products": "/products",
  "view-movements": "/movements",
  "view-suppliers": "/suppliers",
};

function findOpenModalId(component: AnyComponent): number | null {
  const entry = modalService.modals.find((modal) => modal.component === component);
  return entry ? entry.id : null;
}

export function openPalette(): void {
  if (findOpenModalId(CommandPaletteModal) === null) {
    modalService.open(CommandPaletteModal);
  }
}

export function openHelp(): void {
  if (findOpenModalId(HelpModal) === null) {
    modalService.open(HelpModal, { shortcuts: SHORTCUTS });
  }
}

export function openSettings(): void {
  if (findOpenModalId(SettingsModal) === null) {
    modalService.open(SettingsModal);
  }
}

function togglePalette(): void {
  const id = findOpenModalId(CommandPaletteModal);
  if (id === null) openPalette();
  else void modalService.requestClose(id);
}

function openContextualNew(): void {
  const path = page.url.pathname;
  if (path.startsWith("/products")) {
    modalService.open(ProductFormModal);
  } else if (path.startsWith("/suppliers")) {
    modalService.open(SupplierFormModal);
  } else {
    modalService.open(MovementFormModal);
  }
}

function toggleHelp(): void {
  const id = findOpenModalId(HelpModal);
  if (id === null) openHelp();
  else void modalService.requestClose(id);
}

function toggleSettings(): void {
  const id = findOpenModalId(SettingsModal);
  if (id === null) openSettings();
  else void modalService.requestClose(id);
}

function toggleTheme(): void {
  themeService.toggle();
}

function navigateToView(id: ShortcutId): void {
  const path = VIEW_ROUTES[id];
  if (path) void goto(path);
}

const ACTIONS: Record<ShortcutId, () => void> = {
  palette: togglePalette,
  "new-record": openContextualNew,
  help: toggleHelp,
  settings: toggleSettings,
  theme: toggleTheme,
  "nav-back": () => navigationHistory.back(),
  "nav-forward": () => navigationHistory.forward(),
  "view-dashboard": () => navigateToView("view-dashboard"),
  "view-products": () => navigateToView("view-products"),
  "view-movements": () => navigateToView("view-movements"),
  "view-suppliers": () => navigateToView("view-suppliers"),
};

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLInputElement) {
    return !["checkbox", "radio", "button", "submit", "reset"].includes(target.type);
  }
  const tag = target.tagName;
  return tag === "TEXTAREA" || tag === "SELECT";
}

function matchesCombo(event: KeyboardEvent, combo: KeyCombo): boolean {
  if (combo.ignoreInEditable && isEditableTarget(event.target)) return false;
  const primaryMod = IS_MAC ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return (
    event.key.toLowerCase() === combo.key.toLowerCase() &&
    (combo.ctrl ? primaryMod : !event.ctrlKey && !event.metaKey) &&
    event.shiftKey === !!combo.shift &&
    event.altKey === !!combo.alt
  );
}

function matchesShortcut(event: KeyboardEvent, shortcut: Shortcut): boolean {
  if (matchesCombo(event, shortcut.combo)) return true;
  return shortcut.aliases?.some((alias) => matchesCombo(event, alias)) ?? false;
}

class KeybindingsService {
  readonly shortcuts = SHORTCUTS;

  handleKeydown = (event: KeyboardEvent): void => {
    if (event.repeat || event.defaultPrevented) return;
    const shortcut = this.shortcuts.find((item) => matchesShortcut(event, item));
    if (!shortcut) return;

    const blockedByModal = shortcut.requiresNoOpenModals && modalService.modals.length > 0;
    if (blockedByModal) {
      if (shortcut.preventWhenBlocked) event.preventDefault();
      return;
    }

    event.preventDefault();
    ACTIONS[shortcut.id]();
  };
}

export const keybindingsService = new KeybindingsService();
