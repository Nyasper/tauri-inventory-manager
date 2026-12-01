<script lang="ts">
  import { page } from "$app/state";
  import { CircleHelp, Settings } from "@lucide/svelte";
  import { openHelp, openSettings } from "#lib/services/keybindings.service.js";
  import { NAVIGATION } from "#lib/navigation.js";

  const NAV_ITEMS = NAVIGATION;
  const currentPath = $derived(page.url.pathname);

  function isRouteActive(href: string, path: string): boolean {
    return href === "/" ? path === "/" : path.startsWith(href);
  }
</script>

<aside class="sidebar">
  <div class="brand">
    <span class="brand-icon" aria-hidden="true">
      <svg
        width="24"
        height="24"
        viewBox="0 0 24 24"
        fill="none"
        shape-rendering="geometricPrecision"
      >
        <path
          d="M15.5777 3.38197L17.5777 4.43152C19.7294 5.56066 20.8052 6.12523 21.4026 7.13974C22 8.15425 22 9.41667 22 11.9415V12.0585C22 14.5833 22 15.8458 21.4026 16.8603C20.8052 17.8748 19.7294 18.4393 17.5777 19.5685L15.5777 20.618C13.8221 21.5393 12.9443 22 12 22C11.0557 22 10.1779 21.5393 8.42229 20.618L6.42229 19.5685C4.27063 18.4393 3.19479 17.8748 2.5974 16.8603C2 15.8458 2 14.5833 2 12.0585V11.9415C2 9.41667 2 8.15425 2.5974 7.13974C3.19479 6.12523 4.27063 5.56066 6.42229 4.43152L8.42229 3.38197C10.1779 2.46066 11.0557 2 12 2C12.9443 2 13.8221 2.46066 15.5777 3.38197Z"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <path
          d="M21 7.5L17 9.5M12 12L3 7.5M12 12V21.5M12 12C12 12 14.7426 10.6287 16.5 9.75C16.6953 9.65237 17 9.5 17 9.5M17 9.5V13M17 9.5L7.5 4.5"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </span>
    <div class="brand-text">
      <span class="brand-name">Inventario</span>
      <span class="brand-sub">Gestión de stock</span>
    </div>
  </div>

  <div class="nav-section">
    <span class="nav-heading">Navegación</span>
    <nav class="nav" aria-label="Navegación principal">
      {#each NAV_ITEMS as item, idx (item.href)}
        {@const Icon = item.icon}
        <a
          href={item.href}
          draggable="false"
          data-sveltekit-preload-data="off"
          class={["nav-item", { active: isRouteActive(item.href, currentPath) }]}
          aria-current={isRouteActive(item.href, currentPath) ? "page" : undefined}
          title={`${item.label} (Ctrl + ${idx + 1})`}
        >
          <span class="nav-icon" aria-hidden="true">
            <Icon size={18} />
          </span>
          <span class="nav-label">{item.label}</span>
        </a>
      {/each}
    </nav>
  </div>

  <div class="spacer"></div>

  <div class="footer">
    <button
      class="footer-btn"
      type="button"
      aria-label="Configuración"
      title="Configuración (Ctrl + O)"
      onclick={openSettings}
    >
      <Settings size={18} />
      <span>Ajustes</span>
    </button>
    <button
      class="footer-btn"
      type="button"
      aria-label="Manual de usuario y ayuda"
      title="Manual de usuario y ayuda (F1)"
      onclick={openHelp}
    >
      <CircleHelp size={18} />
      <span>Ayuda</span>
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    flex-shrink: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border);
    padding: 1.125rem 0.875rem 0.875rem;
    user-select: none;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.25rem 0.375rem 1.25rem;
  }

  .brand-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 38px;
    border-radius: var(--radius-sm);
    background: var(--primary-soft);
    border: 1px solid var(--primary-border);
    color: var(--primary);
    flex-shrink: 0;
    box-shadow: var(--shadow-xs);
  }

  .brand-icon svg {
    display: block;
    width: 24px;
    height: 24px;
  }

  .brand-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .brand-name {
    font-weight: 600;
    font-size: 0.96875rem;
    line-height: 1.2;
    letter-spacing: -0.02em;
    color: var(--text);
  }

  .brand-sub {
    font-size: 0.71875rem;
    color: var(--text-muted);
    line-height: 1.25;
  }

  .nav-section {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }

  .nav-heading {
    padding: 0 0.625rem;
    font-size: 0.6875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    opacity: 0.8;
  }

  .nav {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.5625rem 0.75rem;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    -webkit-user-drag: none;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .nav-item:hover:not(.active) {
    background: var(--surface-hover);
    color: var(--text);
  }

  .nav-item.active {
    background: var(--primary-soft);
    color: var(--primary);
    font-weight: 600;
    box-shadow: inset 0 0 0 1px var(--primary-border);
  }

  .nav-item.active::before {
    content: "";
    position: absolute;
    left: 0;
    top: 22%;
    bottom: 22%;
    width: 3px;
    border-radius: 0 999px 999px 0;
    background: var(--primary);
    pointer-events: none;
  }

  .nav-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    pointer-events: none;
  }

  .nav-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  .spacer {
    flex: 1;
  }

  .footer {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--border);
  }

  .footer-btn {
    display: flex;
    width: 100%;
    align-items: center;
    gap: 0.65rem;
    padding: 0.525rem 0.75rem;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-weight: 500;
    font-size: 0.875rem;
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
    text-align: left;
  }

  .footer-btn:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
</style>
