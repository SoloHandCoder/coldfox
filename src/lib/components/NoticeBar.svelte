<script lang="ts">
  import type { PasswordOffer, UpdateInfo } from "../api";
  import { api } from "../api";
  import Icon from "./Icon.svelte";

  let {
    offer,
    update,
    onDone,
  }: {
    offer: PasswordOffer | null;
    update: UpdateInfo | null;
    onDone: (which: "offer" | "update") => void;
  } = $props();

  let installing = $state(false);
  let updateError = $state("");

  async function answer(save: boolean) {
    if (!offer) return;
    await api.passwordOfferAnswer(offer.id, save);
    onDone("offer");
  }

  async function install() {
    installing = true;
    updateError = "";
    try {
      await api.updateInstall();
    } catch (e) {
      updateError = String(e);
      installing = false;
    }
  }
</script>

{#if offer}
  <div class="notice" role="alertdialog" aria-label="Save password">
    <Icon name="key" size={16} />
    <span class="msg">
      {offer.update ? "Update the saved password" : "Save the password"} for
      <strong>{offer.username || "this login"}</strong> on <strong>{offer.origin.replace(/^https?:\/\//, "")}</strong>?
    </span>
    <button class="go" onclick={() => answer(true)}>{offer.update ? "Update" : "Save"}</button>
    <button class="quiet" onclick={() => answer(false)}>Not now</button>
  </div>
{/if}
{#if update}
  <div class="notice" role="status">
    <Icon name="download" size={16} />
    <span class="msg">
      {#if updateError}
        Couldn't update: {updateError}
      {:else}
        Coldfox {update.version} is available.
      {/if}
    </span>
    <button class="go" disabled={installing} onclick={install}>{installing ? "Updating…" : "Update and restart"}</button>
    <button class="quiet" onclick={() => onDone("update")}>Later</button>
  </div>
{/if}

<style>
  .notice {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 10px 0 14px;
    background: var(--snow);
    border-bottom: 1px solid var(--edge);
    color: var(--ice-text);
    animation: drop var(--med) var(--ease);
  }
  .notice :global(svg) {
    color: var(--accent);
    flex: none;
  }
  .msg {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button {
    height: 28px;
    padding: 0 14px;
    border-radius: 14px;
    flex: none;
  }
  .go {
    background: var(--accent);
    color: #fff;
    font-weight: 600;
  }
  .go:disabled {
    opacity: 0.6;
  }
  .quiet {
    background: var(--glacier);
  }
  .quiet:hover {
    background: var(--glacier-strong);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
