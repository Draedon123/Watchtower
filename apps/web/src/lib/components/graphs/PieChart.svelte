<script lang="ts" module>
  type Sector = {
    weight: number;
    label: string;
    colour?: string;
    filler?: boolean;
  };

  export type { Sector };
</script>

<script lang="ts">
  import { untrack } from "svelte";

  import type { TextStyle } from "./Text.svelte";
  import Text from "./Text.svelte";

  type Props = {
    sectors: Sector[];
    title?: TextStyle & { text: string };
    percent?: boolean;
  };

  let { sectors: rawSectors, title, percent = true }: Props = $props();

  let hues: Record<string, number> = $state({});

  $effect(() => {
    const MIN_SECTOR_HUE_DELTA = 60;

    rawSectors.forEach((sector, i) => {
      untrack(() => {
        if (sector.label in hues) {
          return;
        }

        let hue: number;

        do {
          // https://martin.ankerl.com/2009/12/09/how-to-create-random-colors-programmatically/
          const goldenRatioReciprocal = (Math.sqrt(5) - 1) / 2;
          const random = (Math.random() + goldenRatioReciprocal) % 1;
          hue = random * 360;
        } while (
          (i > 0 &&
            Math.abs(hues[rawSectors[i - 1].label] - hue) <=
              MIN_SECTOR_HUE_DELTA) ||
          (i === sectors.length - 1 &&
            Math.abs(hues[rawSectors[0].label] - hue) <= MIN_SECTOR_HUE_DELTA)
        );

        hues[sector.label] = hue;
      });
    });
  });

  let sectors = $derived.by(() => {
    const totalWeight = rawSectors.reduce(
      (total, current) => total + current.weight,
      0
    );

    let angle_rad = -Math.PI / 2;

    const sectors = rawSectors
      .sort((a, b) => a.label.localeCompare(b.label, "en", { numeric: true }))
      .filter((sector) => !(sector.filler ?? false))
      .map((sector) => {
        const x1 = Math.cos(angle_rad);
        const y1 = Math.sin(angle_rad);

        // ensure this is not NaN
        const relativeWeight = sector.weight / totalWeight || 0;
        const dTheta_rad = 2 * Math.PI * relativeWeight;
        const startAngle_rad = angle_rad;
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
          startAngle_rad,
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

  const padding = 0.15;
  let radius = $derived(
    ((1 - padding) * (svgHeight_px - titleHeightEffective_px)) / 2
  );

  function getSectorColour(sector: { label: string; colour?: string }): string {
    return sector.colour ?? `oklch(60% 80% ${hues[sector.label]})`;
  }
</script>

<svg
  width={svgWidth_px}
  height={svgHeight_px}
  bind:clientWidth={svgWidth_px}
  bind:clientHeight={svgHeight_px}
>
  {#if title !== undefined}
    <Text {...title} x={svgWidth_px / 2} y={titleHeightEffective_px / 2}>
      {title.text}
    </Text>
  {/if}

  <g class="pie" transform="translate({pieX_px}, {pieY_px})">
    {#if rawSectors.length === 1}
      {@const sector = sectors[0]}

      <circle cx={0} cy={0} r={radius} fill={getSectorColour(sector)}>
        <title>{sector.label}</title>
      </circle>
    {:else}
      {#each sectors as sector (sector.label)}
        {@const x1 = sector.x1 * radius}
        {@const y1 = sector.y1 * radius}
        {@const x2 = sector.x2 * radius}
        {@const y2 = sector.y2 * radius}
        {@const fill = getSectorColour(sector)}
        {@const largeArc = Number(
          sector.dTheta_rad > Math.PI && sector.dTheta_rad < 2 * Math.PI
        )}
        <path
          d="M0 0 {x1} {y1} A{radius} {radius} 0 {largeArc} 1 {x2} {y2}"
          {fill}
        >
          <title>{sector.label}</title>
        </path>
      {/each}

      {#if percent}
        <!-- ensure text is drawn over the sectors -->
        {#each sectors as sector (sector.label)}
          {@const halfTheta = sector.dTheta_rad / 2}
          {@const r = (2 * radius * Math.sin(halfTheta)) / (3 * halfTheta) || 0}
          {@const centroidX =
            r * Math.cos(sector.startAngle_rad + 0.5 * sector.dTheta_rad)}
          {@const centroidY =
            r * Math.sin(sector.startAngle_rad + 0.5 * sector.dTheta_rad)}
          {@const percentage = (sector.dTheta_rad / (2 * Math.PI)) * 100}

          <g class="text">
            <Text x={centroidX} y={centroidY} size_px={12}>
              {percentage.toFixed(1)}%
            </Text>
          </g>
        {/each}
      {/if}
    {/if}
  </g>
</svg>

<style lang="scss">
  svg {
    width: 100%;
    height: 100%;
  }

  g.pie:hover {
    path:not(:hover) {
      filter: brightness(0.5);
    }
  }

  g.text {
    pointer-events: none;
  }
</style>
