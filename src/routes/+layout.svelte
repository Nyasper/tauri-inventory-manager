<script lang="ts">
  import "../app.css";
  import { fly } from "svelte/transition";
  import { CircleAlert, CircleCheck, X } from "@lucide/svelte";
  import { feedbackService } from "#lib/services/feedback.service.svelte.js";
  import { errorMessage } from "#lib/utils/errors.js";
  import { onMount } from "svelte";
  import { afterNavigate, beforeNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import type { Snippet } from "svelte";
  import Sidebar from "#lib/components/layout/Sidebar.svelte";
  import Header from "#lib/components/layout/Header.svelte";
  import ModalHost from "#lib/components/ui/ModalHost.svelte";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { categoriesService } from "#lib/services/categories.service.svelte.js";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { takeStartupNotice } from "#lib/services/db.service.js";
  import { keybindingsService } from "#lib/services/keybindings.service.js";
  import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
  import { VIEW_ROUTES } from "#lib/navigation.js";

  let { children }: { children: Snippet } = $props();

  beforeNavigate(navigationHistory.handleBeforeNavigate);
  afterNavigate(navigationHistory.handleAfterNavigate);

  categoriesService.load();
  suppliersService.load();

  function handleError(event: PromiseRejectionEvent) {
    event.preventDefault();
    feedbackService.error(errorMessage(event.reason));
  }

  function handleContextMenu(event: MouseEvent) {
    const target = event.target as HTMLElement | null;
    if (target?.closest("input, textarea, [contenteditable='true']")) return;
    event.preventDefault();
  }

  onMount(async () => {
    const notice = await takeStartupNotice().catch(() => null);
    if (notice) feedbackService.error(notice);
    try {
      await settingsService.load();
    } catch (e) {
      feedbackService.error(errorMessage(e));
      return;
    }
    const path = VIEW_ROUTES[settingsService.settings.default_view] ?? "/";
    if (page.url.pathname === "/" && !page.url.search && path !== "/") {
      void navigationHistory.replace(path);
    }
  });
</script>

<svelte:window
  onunhandledrejection={handleError}
  onkeydown={keybindingsService.handleKeydown}
  oncontextmenu={handleContextMenu}
/>

<div class="app" inert={modalService.modals.length > 0}>
  <Sidebar />
  <div class="main">
    <Header />
    <main class="content">
      {@render children()}
    </main>
  </div>
</div>

<ModalHost />
{#if feedbackService.message}
  <div
    class={["toast", { error: feedbackService.isError }]}
    role={feedbackService.isError ? "alert" : "status"}
    transition:fly={{ y: 12, duration: 180 }}
  >
    <span class="toast-icon" aria-hidden="true">
      {#if feedbackService.isError}
        <CircleAlert size={18} />
      {:else}
        <CircleCheck size={18} />
      {/if}
    </span>
    <span class="toast-message">{feedbackService.message}</span>
    <button type="button" aria-label="Cerrar aviso" onclick={() => (feedbackService.message = "")}>
      <X size={16} />
    </button>
  </div>
{/if}

<style>
  .app {
    display: flex;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
    background: var(--bg);
  }

  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--bg);
  }

  .content {
    flex: 1;
    overflow-y: auto;
    padding: 1.5rem 1.75rem;
  }

  @media (max-width: 1050px) {
    .content {
      padding: 1.125rem 1.25rem;
    }
  }
</style>
