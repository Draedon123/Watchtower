<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import MachineCard from "#lib/components/MachineCard.svelte";
  import type { MachineData } from "#lib/components/MachineCard.svelte";
  import {
    connectionStatus,
    getAllStatisticsByMachine,
    listDirectory,
    type DirectoryEntry,
  } from "#lib/request.svelte.ts";
  import { onDestroy, onMount, untrack } from "svelte";
  import PieChart from "#lib/components/graphs/PieChart.svelte";

  let machineName = $derived(page.url.searchParams.get("key"));
  let data: MachineData | null = $state(null);
  let loop: NodeJS.Timeout | null = null;
  let hasLoadedData = $state(false);
  let machineExists = $derived(
    machineName !== null &&
      Array.isArray(connectionStatus.connectedMachines) &&
      connectionStatus.connectedMachines.includes(machineName)
  );
  let current_directory = $state("/");
  let directory_contents: Promise<DirectoryEntry[]> | null = $derived(
    machineExists
      ? listDirectory(machineName as string, current_directory)
      : null
  );

  // hack to force a full and instant refresh of `data` and the `MachineCard`
  $effect(() => {
    /* eslint-disable-next-line @typescript-eslint/no-unused-expressions */
    machineName;

    untrack(() => {
      data = null;
      hasLoadedData = false;
      current_directory = "/";
    });
  });

  function setIntervalImmediately(
    callback: () => void,
    delay_ms?: number
  ): NodeJS.Timeout {
    callback();

    return setInterval(callback, delay_ms);
  }

  onMount(async () => {
    if (machineName === null || machineName === "") {
      goto(resolve("machines"));
      return;
    }

    loop = setIntervalImmediately(async () => {
      if (!machineExists) {
        return;
      }

      data = (await getAllStatisticsByMachine([machineName]))[0];

      hasLoadedData = true;
    }, 1000);
  });

  onDestroy(() => {
    if (loop !== null) {
      clearInterval(loop);
      loop = null;
    }
  });
</script>

<div class="container">
  {#if machineExists}
    <div class="card">
      {#if data === null}
        {#if !hasLoadedData}
          <p>Loading data...</p>
        {:else}
          <p>Failed to load data!</p>
        {/if}
      {:else}
        <MachineCard {...data} />
      {/if}
    </div>

    <div class="pie">
      <PieChart
        title={{ text: "Physical Memory Usage" }}
        sectors={[
          {
            label: "Used Physical Memory",
            weight:
              (data?.physicalMemory?.total_kib ?? 0) -
              (data?.physicalMemory?.available_kib ?? 0),
            layer: 3,
          },
          {
            label: "",
            weight: data?.physicalMemory?.available_kib ?? 0,
            filler: true,
            layer: 3,
          },
          {
            label: "Used Swap Memory",
            weight:
              (data?.swapMemory?.total_kib ?? 0) -
              (data?.swapMemory?.available_kib ?? 0),
            layer: 2,
          },
          {
            label: "",
            weight: data?.swapMemory?.available_kib ?? 0,
            filler: true,
            layer: 2,
          },
          {
            label: "CPU Usage",
            weight: data?.cpuUsage ?? 0,
            layer: 4,
          },
          {
            label: "",
            weight: 1 - (data?.cpuUsage ?? 0),
            filler: true,
            layer: 4,
          },
        ]}
      />
    </div>

    <h2>Files</h2>

    {#await directory_contents}
      <p>Loading files...</p>
    {:then contents}
      <ul>
        {#if current_directory !== "./" && current_directory !== "." && current_directory !== "/"}
          {@const onClick = (event: KeyboardEvent | MouseEvent) => {
            if (
              event instanceof KeyboardEvent &&
              event.key !== " " &&
              event.key !== "Enter"
            ) {
              return;
            }

            current_directory = current_directory
              .split("/")
              .slice(0, -1)
              .join("/");

            console.log(current_directory);
          }}
          <li>
            <span
              class="directory"
              tabindex="0"
              role="button"
              onkeyup={onClick}
              onclick={onClick}>../</span
            >
          </li>
        {/if}
        {#each contents as child (child)}
          {@const onClick = (event: MouseEvent | KeyboardEvent) => {
            if (child.type !== "dir") {
              return;
            }

            if (
              event instanceof KeyboardEvent &&
              event.key !== " " &&
              event.key !== "Enter"
            ) {
              return;
            }

            current_directory = `./${child.dirName}/${child.name}`;
          }}
          <li>
            {#if child.type === "dir"}
              <span
                class="directory"
                tabindex="0"
                role="button"
                onkeyup={onClick}
                onclick={onClick}>{child.name}</span
              >
            {:else}
              <span>{child.name}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {:catch error}
      <p>Failed to load files: {error}</p>
    {/await}
  {:else}
    <h1>{machineName}</h1>
    <p style="text-align: center">Machine not found!</p>
  {/if}
</div>

<style lang="scss">
  h1 {
    text-align: center;
    margin-bottom: 0;
  }

  .container {
    margin-top: 3em;
    padding-bottom: 5em;
  }

  .card {
    width: 100%;
    height: 70%;

    display: flex;
    justify-content: center;
    align-items: center;
  }

  .pie {
    height: 40vh;
    aspect-ratio: 1;
  }

  .directory {
    text-decoration: underline;
    cursor: pointer;
  }
</style>
