<script lang="ts">
  import { onDestroy } from "svelte";
  import { fade } from "svelte/transition";
  import type { Snippet } from "svelte";
  import { X } from "@lucide/svelte";
  import { modalService } from "#lib/services/modal.service.svelte.js";

  let {
    title,
    children,
    footer,
    onClose,
    width = "md",
    hasUnsavedChanges = false,
    isBusy = false,
  }: {
    title: string;
    children: Snippet;
    footer?: Snippet;
    onClose?: () => void;
    width?: "sm" | "md" | "lg" | "xl";
    hasUnsavedChanges?: boolean;
    isBusy?: boolean;
  } = $props();

  let dialog: HTMLDivElement;
  let closing = $state(false);
  const titleId = $props.id();

  const modalId = modalService.topId;

  // El guardián bloquea el cierre mientras hay una operación en curso y pide
  // confirmación cuando el usuario tocó el formulario y hay cambios sin guardar.
  const unregisterGuard = modalService.registerCloseGuard(modalId, async () => {
    if (isBusy) return false;
    if (!hasUnsavedChanges) return true;
    return modalService.confirmDiscard();
  });
  onDestroy(unregisterGuard);

  function focusFirstField(node: HTMLElement) {
    const previous = document.activeElement as HTMLElement | null;
    const target =
      node.querySelector<HTMLElement>(
        ".body input:not([type='hidden']):not(:disabled), .body select:not(:disabled), .body textarea:not(:disabled), .body button:not(:disabled)",
      ) ?? node;
    target.focus();
    return () => previous?.focus();
  }

  async function attemptClose() {
    if (closing) return;
    closing = true;
    try {
      if (await modalService.canClose(modalId)) onClose?.();
    } finally {
      closing = false;
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    const dialogs = document.querySelectorAll('[role="dialog"]');
    if (dialogs[dialogs.length - 1] !== dialog) return;
    if (event.key === "Escape") {
      event.preventDefault();
      void attemptClose();
    }
    if (event.key === "Tab") {
      const items = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], summary, [tabindex="0"]',
        ),
      ).filter((el) => el.getClientRects().length);
      const first = items[0],
        last = items[items.length - 1];
      if (!first) {
        event.preventDefault();
        dialog.focus();
        return;
      }
      if (
        event.shiftKey &&
        (document.activeElement === first || !dialog.contains(document.activeElement))
      ) {
        event.preventDefault();
        last.focus();
      } else if (
        !event.shiftKey &&
        (document.activeElement === last || !dialog.contains(document.activeElement))
      ) {
        event.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div
  class="overlay"
  role="presentation"
  transition:fade={{ duration: 160 }}
  onclick={(event) => {
    if (event.target === event.currentTarget) void attemptClose();
  }}
>
  <div
    bind:this={dialog}
    class="modal modal-{width}"
    role="dialog"
    aria-modal="true"
    aria-labelledby={titleId}
    tabindex="-1"
    {@attach focusFirstField}
  >
    <header class="header">
      <h2 id={titleId}>{title}</h2>
      <button class="icon-btn" type="button" aria-label="Cerrar" onclick={attemptClose}>
        <X size={18} />
      </button>
    </header>
    <div class="body">
      {@render children()}
    </div>
    {#if footer}
      <footer class="footer">
        {@render footer()}
      </footer>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: var(--overlay-bg);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 5.5vh 1rem 1.5rem;
    z-index: 1000;
    overflow-y: auto;
  }

  .modal {
    width: 100%;
    background: var(--surface-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg);
    display: flex;
    flex-direction: column;
    max-height: 86vh;
    overflow: hidden;
    animation: modal-pop 0.16s var(--ease);
  }

  @keyframes modal-pop {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.985);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  .modal-sm {
    max-width: 430px;
  }
  .modal-md {
    max-width: 580px;
  }
  .modal-lg {
    max-width: 780px;
  }
  .modal-xl {
    max-width: 1100px;
    height: 86vh;
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 1rem 1.375rem;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .header h2 {
    font-size: 1.0625rem;
    font-weight: 600;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .body {
    padding: 1.375rem;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }

  .modal-xl .body {
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 0.5rem;
    padding: 0.875rem 1.375rem;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
    flex-shrink: 0;
  }
</style>
