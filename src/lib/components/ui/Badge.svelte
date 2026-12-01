<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    children,
    background,
    textColor,
    borderColor,
    fixedWidth = false,
    title,
  }: {
    children: Snippet;
    background?: string;
    textColor?: string;
    borderColor?: string;
    fixedWidth?: boolean;
    title?: string;
  } = $props();
</script>

<span
  class={["badge", { "fixed-width": fixedWidth }]}
  style:background={background ?? null}
  style:color={textColor ?? null}
  style:border-color={borderColor ?? null}
  {title}
>
  {@render children()}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    padding: 0.16rem 0.55rem;
    border: 1px solid transparent;
    border-radius: 999px;
    font-size: 0.75rem;
    font-weight: 600;
    line-height: 1.35;
    letter-spacing: 0.005em;
    white-space: nowrap;
    box-sizing: border-box;
    flex-shrink: 0;
  }

  .badge.fixed-width {
    width: 5.75rem;
  }
</style>
