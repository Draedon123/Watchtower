<script lang="ts" module>
  type Sector = {
    weight: number;
    label: string;
    colour?: string;
    filler?: boolean;
    layer?: number;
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
    sectorOutlineColour?: string;
  };

  let {
    sectors: rawSectors,
    title,
    percent = true,
    sectorOutlineColour = "#fff",
  }: Props = $props();

  let highestLayer = $derived(
    rawSectors.reduce(
      (highest, current) => Math.max(highest, current.layer ?? 1),
      1
    )
  );

  let layers = $derived(
    new Array(highestLayer)
      .fill(undefined)
      .map((_, i) =>
        rawSectors.filter((sector) => (sector.layer ?? 1) === i + 1)
      )
  );

  let hues: Record<string, number> = $state({});

  $effect(() => {
    const MIN_SECTOR_HUE_DELTA = 60;

    layers.forEach((layer) => {
      layer.forEach((sector, i) => {
        untrack(() => {
          const key = getSectorKey(sector);

          if (key in hues) {
            return;
          }

          let hue: number;

          // debugger;
          while (true) {
            const goldenRatioReciprocal = (Math.sqrt(5) - 1) / 2;
            const random = (Math.random() + goldenRatioReciprocal) % 1;
            hue = random * 360;

            const lastHue =
              i === 0
                ? (hue + MIN_SECTOR_HUE_DELTA) % 360
                : hues[getSectorKey(layer[i - 1])];
            // only used for the last sector...
            const nextHue =
              i !== layer.length - 1
                ? (hue + MIN_SECTOR_HUE_DELTA) % 360
                : hues[getSectorKey(layer[0])];

            const hueDelta1 = Math.abs(lastHue - hue);
            const hueDelta2 = Math.abs(nextHue - hue);

            hues[key] = hue;

            if (
              i === 0 ||
              (hueDelta1 >= MIN_SECTOR_HUE_DELTA &&
                360 - hueDelta1 >= MIN_SECTOR_HUE_DELTA &&
                hueDelta2 >= MIN_SECTOR_HUE_DELTA &&
                360 - hueDelta2 >= MIN_SECTOR_HUE_DELTA)
            ) {
              break;
            }
          }
        });
      });
    });
  });

  let sectors = $derived.by(() => {
    const totalLayerWeights: number[] = new Array(highestLayer).fill(0);
    rawSectors.forEach((sector) => {
      totalLayerWeights[(sector.layer ?? 1) - 1] += sector.weight;
    });

    const layerAngles: number[] = new Array(highestLayer).fill(-Math.PI / 2);

    const sectors = rawSectors
      .sort((a, b) => a.label.localeCompare(b.label, "en", { numeric: true }))
      .filter((sector) => !(sector.filler ?? false))
      .map((sector) => {
        const layer = sector.layer ?? 1;

        const x1 = Math.cos(layerAngles[layer - 1]);
        const y1 = Math.sin(layerAngles[layer - 1]);

        let relativeWeight = Math.min(
          sector.weight / totalLayerWeights[layer - 1] || 0,
          // ensure 100% renders as a (nearly) full pie and not as an empty sector
          1 - 1e-4
        );

        const dTheta_rad = 2 * Math.PI * relativeWeight;
        const startAngle_rad = layerAngles[layer - 1];
        layerAngles[layer - 1] += dTheta_rad;

        const x2 = Math.cos(layerAngles[layer - 1]);
        const y2 = Math.sin(layerAngles[layer - 1]);

        return {
          label: sector.label,
          colour: sector.colour,
          layer: sector.layer ?? 1,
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

  function getSectorColour(sector: {
    label: string;
    colour?: string;
    layer?: number;
  }): string {
    return sector.colour ?? `oklch(60% 80% ${hues[getSectorKey(sector)]})`;
  }

  function getSectorKey(sector: { label: string }): string {
    return sector.label;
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
      {#each sectors as sector (getSectorKey(sector))}
        {@const innerRadius = (radius * (sector.layer - 1)) / highestLayer}
        {@const outerRadius = (radius * sector.layer) / highestLayer}
        {@const x1 = innerRadius * sector.x1}
        {@const y1 = innerRadius * sector.y1}
        {@const x2 = sector.x1 * outerRadius}
        {@const y2 = sector.y1 * outerRadius}
        {@const x3 = sector.x2 * outerRadius}
        {@const y3 = sector.y2 * outerRadius}
        {@const x4 = innerRadius * sector.x2}
        {@const y4 = innerRadius * sector.y2}
        {@const fill = getSectorColour(sector)}
        {@const largeArc = Number(
          sector.dTheta_rad > Math.PI && sector.dTheta_rad < 2 * Math.PI
        )}
        <!-- TODO: fix outline layer problems. maybe some dynamic reording of the sectors list depending on what layer's being hovered over? -->
        <path
          d="M {x1} {y1} {x2} {y2} A{outerRadius} {outerRadius} 0 {largeArc} 1 {x3} {y3} L {x4} {y4} A {innerRadius} {innerRadius} 0 {largeArc} 0 {x1} {y1}"
          {fill}
          stroke={sectorOutlineColour}
        >
          <title>{sector.label}</title>
        </path>
      {/each}

      {#if percent}
        <!-- ensure text is drawn over the sectors -->
        {#each sectors as sector (getSectorKey(sector))}
          {#if sector.dTheta_rad > 0.005}
            {@const r1 =
              highestLayer === 1
                ? 0
                : (radius * (sector.layer - 1)) / highestLayer}
            {@const r2 = (radius * sector.layer) / highestLayer}
            {@const r = (r2 + r1) / 2}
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
          {/if}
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
