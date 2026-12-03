<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import ConnectionFailure from "#lib/components/ConnectionFailure.svelte";
  import type { MemoryData } from "#lib/components/MachineCard.svelte";
  import { F32Value, Vec2U64Value } from "#lib/DataTypes.ts";
  import {
    connectionStatus,
    getAllStatisticsByKey,
  } from "#lib/request.svelte.ts";
  import { onDestroy, onMount } from "svelte";
  import PieChart from "#lib/components/graphs/PieChart.svelte";

  let redirect = $derived(page.url.searchParams.get("redirect"));
  let averageCpuUsage: number = $state(0);
  let physicalMemory: (MemoryData & { machineName: string })[] = $state([]);
  let swapMemory: (MemoryData & { machineName: string })[] = $state([]);

  let totalPhysicalUsed_gib: number = $derived(
    physicalMemory.reduce(
      (sum, current) => sum + current.total_kib - current.available_kib,
      0
    ) /
      1024 /
      1024
  );
  let totalPhysical_gib: number = $derived(
    physicalMemory.reduce((sum, current) => sum + current.total_kib, 0) /
      1024 /
      1024
  );
  let physicalUsedPercent: number = $derived(
    totalPhysical_gib === 0
      ? 0
      : 100 * (totalPhysicalUsed_gib / totalPhysical_gib)
  );

  let totalSwapUsed_gib: number = $derived(
    swapMemory.reduce(
      (sum, current) => sum + current.total_kib - current.available_kib,
      0
    ) /
      1024 /
      1024
  );
  let totalSwap_gib: number = $derived(
    swapMemory.reduce((sum, current) => sum + current.total_kib, 0) /
      1024 /
      1024
  );
  let swapUsedPercent: number = $derived(
    totalPhysical_gib === 0 ? 0 : 100 * (totalSwapUsed_gib / totalSwap_gib)
  );

  let loop: NodeJS.Timeout | null = null;

  function setIntervalImmediately(
    callback: () => void,
    delay_ms?: number
  ): NodeJS.Timeout {
    callback();

    return setInterval(callback, delay_ms);
  }

  onMount(() => {
    if (redirect !== null) {
      // @ts-expect-error redirect is an arbitrary string, but should be
      // correct given how it's generated from scripts/addRedirects.cjs
      const resolved = resolve(decodeURIComponent(redirect));

      console.log(`Redirecting to ${resolved}`);

      goto(resolved);
    }

    loop = setIntervalImmediately(async () => {
      if (
        Array.isArray(connectionStatus.connectedMachines) &&
        connectionStatus.connectedMachines.length === 0
      ) {
        return;
      }

      const [cpuUsages, _physicalMemory, _swapMemory] = await Promise.all([
        getAllStatisticsByKey("cpu_usage"),
        getAllStatisticsByKey("memory_physical"),
        getAllStatisticsByKey("memory_swap"),
      ]);

      physicalMemory = _physicalMemory.map((memory) => {
        if (!(memory.data instanceof Vec2U64Value)) {
          throw new Error(
            `Expected memory_physical to have ${Vec2U64Value.stringName}. Instead received ${memory.data.stringName}`
          );
        }

        return {
          available_kib: memory.data.value[0],
          total_kib: memory.data.value[1],
          machineName: memory.machine,
        };
      });

      swapMemory = _swapMemory.map((memory) => {
        if (!(memory.data instanceof Vec2U64Value)) {
          throw new Error(
            `Expected memory_swap to have ${Vec2U64Value.stringName}. Instead received ${memory.data.stringName}`
          );
        }

        return {
          available_kib: memory.data.value[0],
          total_kib: memory.data.value[1],
          machineName: memory.machine,
        };
      });

      const sum = cpuUsages.reduce((sum, current) => {
        if (!(current.data instanceof F32Value)) {
          throw new Error(
            `Expected cpu_usage to have ${F32Value.stringName}. Instead received ${current.data.stringName}`
          );
        }

        return sum + current.data.value;
      }, 0);

      averageCpuUsage = cpuUsages.length === 0 ? 0 : sum / cpuUsages.length;
    }, 1000);
  });

  onDestroy(() => {
    if (loop !== null) {
      clearInterval(loop);
      loop = null;
    }
  });
</script>

<h1>Watchtower</h1>

{#if connectionStatus.connectedMachines instanceof Error}
  <ConnectionFailure />
{:else if connectionStatus.connectedMachines === null}
  <p class="center">Loading data...</p>
{:else if connectionStatus.connectedMachines.length === 0}
  <p>No machines monitored!</p>
{:else}
  <p>
    Average cpu usage across all machines:
    {(averageCpuUsage * 100).toFixed(2)}%
  </p>

  <p>
    Total physical memory usage across all machines: {totalPhysicalUsed_gib.toFixed(
      2
    )}/{totalPhysical_gib.toFixed(2)}GiB ({physicalUsedPercent.toFixed(2)}%)
  </p>

  <p>
    Total swap memory usage across all machines: {totalSwapUsed_gib.toFixed(
      2
    )}/{totalSwap_gib.toFixed(2)}GiB ({swapUsedPercent.toFixed(2)}%)
  </p>

  <div class="pie-container">
    <PieChart
      sectors={[
        ...swapMemory.map((memory) => ({
          weight: memory.available_kib / memory.total_kib,
          label: memory.machineName + " Swap",
          layer: 2,
        })),
        ...physicalMemory.map((memory) => ({
          weight: memory.available_kib / memory.total_kib,
          label: memory.machineName + " Physical",
          layer: 3,
        })),
      ]}
      title={{ text: "Memory Usage" }}
    />
  </div>
{/if}

<style lang="scss">
  h1 {
    text-align: center;
    margin-bottom: 0;
  }

  .pie-container {
    max-height: 50vh;
    aspect-ratio: 1;
    border: 1px solid white;
  }
</style>
