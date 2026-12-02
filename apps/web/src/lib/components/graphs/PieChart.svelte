<script lang="ts" module>
  type Sector = {
    weight: number;
    label: string;
    colour?: string;
  };

  export type { Sector };
</script>

<script lang="ts">
  import type { TextStyle } from "./Text.svelte";
  import Text from "./Text.svelte";

  type Props = {
    sectors: Sector[];
    title?: TextStyle;
  };

  let { sectors: raw_sectors, title }: Props = $props();

  let sectors = $derived.by(() => {
    const totalWeight = raw_sectors.reduce(
      (total, current) => total + current.weight,
      0
    );

    let angle_rad = -Math.PI / 2;

    const sectors = raw_sectors
      .sort((a, b) => b.weight - a.weight)
      .map((sector) => {
        const x1 = Math.cos(angle_rad);
        const y1 = Math.sin(angle_rad);

        const dTheta_rad = 2 * Math.PI * (sector.weight / totalWeight);
        angle_rad += dTheta_rad;

        // overlapping helps hide floating point errors
        const x2 = Math.cos(angle_rad + 0.001);
        const y2 = Math.sin(angle_rad + 0.001);

        return {
          label: sector.label,
          colour: sector.colour,
          x1,
          y1,
          x2,
          y2,
          dTheta_rad,
        };
      });

    return sectors;
  });

  let titleHeight_px: number = $derived(title?.size_px ?? 20);
  let titlePadding_px: number = $derived(titleHeight_px * 1);
  let titleHeightEffective_px: number = $derived(
    title === undefined ? 0 : titleHeight_px + titlePadding_px
  );

  let svgWidth_px: number = $state(1);
  let svgHeight_px: number = $state(1);

  let pieX_px = $derived(svgWidth_px / 2);
  let pieY_px = $derived((svgHeight_px + titleHeightEffective_px) / 2);
</script>

<svg
  width={svgWidth_px}
  height={svgHeight_px}
  bind:clientWidth={svgWidth_px}
  bind:clientHeight={svgHeight_px}
>
  {#if title !== undefined}
    <Text {...title} x={svgWidth_px / 2} y={titleHeightEffective_px / 2} />
  {/if}

  <g transform="translate({pieX_px}, {pieY_px})">
    {#each sectors as sector, i (sector.label)}
      {@const radius = 150}
      {@const x1 = sector.x1 * radius}
      {@const y1 = sector.y1 * radius}
      {@const x2 = sector.x2 * radius}
      {@const y2 = sector.y2 * radius}
      {@const fill =
        sector.colour ?? `hsl(${(i * 360) / sectors.length}, 75%, 50%)`}
      {@const largeArc = Number(sector.dTheta_rad > Math.PI)}
      <path
        d="M0 0 {x1} {y1} A{radius} {radius} 0 {largeArc} 1 {x2} {y2}"
        {fill}
      >
        <title>{sector.label}</title>
      </path>
    {/each}
  </g>
</svg>

<style lang="scss">
  svg {
    width: 100%;
    height: 100%;
  }

  g:hover {
    path:not(:hover) {
      filter: brightness(0.5);
    }
  }
</style>
