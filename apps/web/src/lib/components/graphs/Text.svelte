<script lang="ts" module>
  type TextStyle = Partial<{
    size_px: number;
    colour: string;
    rotation_deg: number;
  }> & { message: string };

  type Position = {
    x: number;
    y: number;
  };

  export type { TextStyle };
</script>

<script lang="ts">
  let { size_px, colour, message, x, y, rotation_deg }: TextStyle & Position =
    $props();
</script>

<text
  class="title"
  style="font-size: {size_px}; stroke: {colour ?? '#fff'}; fill: {colour ??
    '#fff'}; transform: rotate({rotation_deg ?? '0'}deg)"
  {x}
  {y}>{message}</text
>

<style lang="scss">
  text {
    text-anchor: middle;
    alignment-baseline: middle;

    transform-origin: center;
    transform-box: fill-box;
  }
</style>
