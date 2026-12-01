import { afterNavigate, beforeNavigate, goto } from "$app/navigation";
import { modalService } from "#lib/services/modal.service.svelte.js";

type GotoOptions = NonNullable<Parameters<typeof goto>[1]>;
type BeforeNavigate = Parameters<Parameters<typeof beforeNavigate>[0]>[0];
type AfterNavigate = Parameters<Parameters<typeof afterNavigate>[0]>[0];

/**
 * Historial de navegación determinista y multiplataforma (Windows WebView2,
 * macOS WKWebView y Linux WebKitGTK).
 *
 * No depende de `window.navigation` (solo Chromium) ni de `window.history.length`
 * (que no permite conocer `canGoForward` ni detectar el inicio en WebKit).
 * Se sincroniza con los hooks `beforeNavigate` y `afterNavigate` de SvelteKit y
 * bloquea navegaciones `popstate` mientras haya algún modal abierto.
 */
class NavigationHistoryService {
  #cursor = $state(0);
  #maxIndex = $state(0);
  #pendingReplaces = 0;

  readonly canGoBack = $derived(this.#cursor > 0);
  readonly canGoForward = $derived(this.#cursor < this.#maxIndex);

  /**
   * Intercepta navegaciones `popstate` (botones laterales del ratón, gestos de
   * trackpad o historial nativo del WebView) si hay algún modal abierto.
   */
  handleBeforeNavigate = (navigation: BeforeNavigate): void => {
    if (navigation.type === "popstate" && modalService.modals.length > 0) {
      navigation.cancel();
    }
  };

  /** Actualiza el cursor de historial tras cada navegación completada. */
  handleAfterNavigate = (navigation: AfterNavigate): void => {
    if (navigation.type === "enter") {
      this.#cursor = 0;
      this.#maxIndex = 0;
      this.#pendingReplaces = 0;
      return;
    }

    if (navigation.type === "popstate") {
      this.#pendingReplaces = 0;
      const delta = navigation.delta ?? 0;
      const next = this.#cursor + delta;
      this.#cursor = Math.max(0, Math.min(this.#maxIndex, next));
      return;
    }

    const wasReplace = this.#pendingReplaces > 0;
    if (wasReplace) {
      this.#pendingReplaces -= 1;
    }

    if (wasReplace || (navigation.shallow && navigation.type === "goto")) {
      return;
    }

    if (
      navigation.from?.url.href &&
      navigation.to?.url.href &&
      navigation.from.url.href === navigation.to.url.href
    ) {
      return;
    }

    this.#cursor += 1;
    this.#maxIndex = this.#cursor;
  };

  /**
   * Reemplaza la entrada actual del historial sin alterar el cursor ni la rama
   * de navegación adelante (usado para redirección inicial y sincronización de filtros).
   */
  replace(url: string | URL, opts?: Omit<GotoOptions, "replace">): Promise<void> {
    this.#pendingReplaces += 1;
    return goto(url, { ...opts, replace: true }).catch((err) => {
      this.#pendingReplaces = Math.max(0, this.#pendingReplaces - 1);
      throw err;
    });
  }

  /** Retrocede una entrada en el historial si es posible y no hay modales abiertos. */
  back(): void {
    if (typeof window === "undefined") return;
    if (!this.canGoBack || modalService.modals.length > 0) return;
    window.history.back();
  }

  /** Avanza una entrada en el historial si es posible y no hay modales abiertos. */
  forward(): void {
    if (typeof window === "undefined") return;
    if (!this.canGoForward || modalService.modals.length > 0) return;
    window.history.forward();
  }
}

export const navigationHistory = new NavigationHistoryService();
