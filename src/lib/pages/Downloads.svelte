<script lang="ts">
  import { api, type DownloadItem } from "../api";
  import { downloads, formatBytes } from "../downloads.svelte";
  import Icon from "../components/Icon.svelte";

  let error = $state("");

  function status(d: DownloadItem) {
    switch (d.state) {
      case "in_progress":
        return d.total ? `${formatBytes(d.received)} of ${formatBytes(d.total)}` : formatBytes(d.received);
      case "completed":
        return d.total ? formatBytes(d.total) : "Done";
      case "cancelled":
        return "Cancelled";
      case "interrupted":
        return "Failed. Try downloading it again.";
    }
  }

  async function act(f: () => Promise<unknown>) {
    error = "";
    try {
      await f();
    } catch (e) {
      error = String(e);
    }
  }

  const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });
</script>

<section class="page">
  <header>
    <h1>Downloads</h1>
    <div class="actions">
      {#if downloads.items.some((d) => d.state !== "in_progress")}
        <button class="secondary" onclick={() => act(api.downloadsClear)}>Clear list</button>
      {/if}
      <button class="secondary" onclick={() => api.openInternal("settings")}>Change folder</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if downloads.items.length}
    <div class="group">
      {#each downloads.items as d (d.id)}
        <div class="row" class:dim={d.state === "cancelled" || d.state === "interrupted"}>
          <span class="file-icon"><Icon name="download" size={16} /></span>
          <div class="text-col grow">
            {#if d.state === "completed"}
              <button class="name ellipsis" onclick={() => act(() => api.downloadOpen(d.id))}>{d.file_name}</button>
            {:else}
              <strong class="ellipsis">{d.file_name}</strong>
            {/if}
            <small class="ellipsis">{status(d)} · {day.format(new Date(d.started_at))}</small>
            {#if d.state === "in_progress"}
              <div class="bar" class:unknown={!d.total}>
                <div style:width={d.total ? `${Math.min(100, (d.received / d.total) * 100)}%` : "35%"}></div>
              </div>
            {/if}
          </div>
          <div class="tools">
            {#if d.state === "in_progress"}
              <button class="secondary" onclick={() => act(() => api.downloadCancel(d.id))}>Cancel</button>
            {:else if d.state === "completed"}
              <button class="icon-btn" aria-label="Show in folder" title="Show in folder" onclick={() => act(() => api.downloadShow(d.id))}><Icon name="folder" size={15} /></button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
    {#if downloads.items.some((d) => d.window)}
      <p class="hint note">Downloads from this private window are kept on disk, but this list forgets them when the window closes.</p>
    {/if}
  {:else}
    <p class="empty">Files you download show up here.</p>
  {/if}
</section>

<style>
  .grow {
    flex: 1;
  }
  .dim {
    opacity: 0.65;
  }
  .file-icon {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .name {
    text-align: left;
    font-weight: 600;
    color: var(--accent);
  }
  .name:hover {
    text-decoration: underline;
  }
  .bar {
    height: 4px;
    margin-top: 6px;
    border-radius: 2px;
    background: var(--glacier);
    overflow: hidden;
  }
  .bar > div {
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transition: width var(--med) var(--ease);
  }
  .bar.unknown > div {
    animation: slide 1.2s var(--ease) infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(300%);
    }
  }
  .note {
    margin-top: 12px;
  }
  .tools {
    display: flex;
    gap: 4px;
  }
</style>
