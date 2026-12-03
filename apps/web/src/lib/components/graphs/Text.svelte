<script lang="ts" module>
  type TextStyle = Partial<{
    size_px: number;
    colour: string;
    rotation_deg: number;
  }>;

  type Position = {
    x: number;
    y: number;
  };

  export type { TextStyle };
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    size_px,
    colour,
    x,
    y,
    rotation_deg,
    children,
  }: TextStyle & Position & { children: Snippet } = $props();
</script>

<text
  class="title"
  style="font-size: {size_px}; stroke: {colour ?? '#fff'}; fill: {colour ??
    '#fff'}; transform: rotate({rotation_deg ?? '0'}deg)"
  {x}
  {y}>{@render children()}</text
>

<style lang="scss">
  text {
    text-anchor: middle;
    alignment-baseline: middle;

    transform-origin: center;
    transform-box: fill-box;
  }
</style>
