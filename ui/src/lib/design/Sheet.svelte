<script lang="ts">
  import { tick, untrack, type Snippet } from 'svelte';

  import Button from './Button.svelte';
  import { dismissable, type DismissReason } from './dismiss';
  import Icon from './Icon.svelte';

  interface Props {
    open?: boolean;
    title: string;
    variant?: 'modal' | 'drawer';
    /** Work is under way that closing would hide, so only the work ending closes the sheet. */
    busy?: boolean;
    /** The sheet holds text the user typed that closing would lose. */
    unsaved?: boolean;
    children: Snippet;
    /** The buttons that answer the sheet, on its bottom edge. */
    actions?: Snippet;
  }

  let {
    open = $bindable(false),
    title,
    variant = 'modal',
    busy = false,
    unsaved = false,
    children,
    actions,
  }: Props = $props();
  const CONTROLS =
    'button:not(:disabled, [tabindex="-1"]), input:not(:disabled), select:not(:disabled), [tabindex="0"]';

  let dialog: HTMLDialogElement;
  let body: HTMLDivElement;
  let asking = $state(false);
  let keepButton = $state<HTMLDivElement>();
  let typedIn: Element | null = null;
  const titleId = $props.id();

  $effect(() => {
    if (!open) {
      if (dialog.open) dialog.close();
      return;
    }
    untrack(() => (asking = false));
    if (!dialog.open) {
      dialog.showModal();
      // The browser picks the first control, which in a drawer is Close, so Space would shut it.
      if (variant === 'drawer') body.querySelector<HTMLElement>(CONTROLS)?.focus();
    }
    return dismissable(dialog, { close: dismiss });
  });

  function dismiss(reason: DismissReason) {
    if (busy) return;
    if (!unsaved) open = false;
    else if (asking) keepEditing();
    else if (reason === 'escape') void ask();
  }

  async function ask() {
    typedIn = document.activeElement;
    asking = true;
    await tick();
    keepButton?.querySelector('button')?.focus();
  }

  function keepEditing() {
    asking = false;
    if (typedIn instanceof HTMLElement) typedIn.focus();
  }
</script>

<dialog
  bind:this={dialog}
  class={['sheet', variant]}
  aria-labelledby={titleId}
  onclose={() => (open = false)}
>
  <div class="head">
    <h2 id={titleId} class="title">{title}</h2>
    {#if variant === 'drawer'}
      <Button variant="icon" size="sm" ariaLabel="Close" onclick={() => (open = false)}>
        <Icon name="close" size="sm" />
      </Button>
    {/if}
  </div>
  <div bind:this={body} class="body">{@render children()}</div>
  {#if asking}
    <div class="actions" role="alert">
      <span class="question">Discard what you typed?</span>
      <div bind:this={keepButton}><Button onclick={keepEditing}>Keep editing</Button></div>
      <Button variant="danger" onclick={() => (open = false)}>Discard</Button>
    </div>
  {:else if actions}
    <div class="actions">{@render actions()}</div>
  {/if}
</dialog>

<style>
  .sheet {
    width: min(var(--sheet-max-width), calc(100vw - var(--space-8)));
    margin-top: 12vh;
    padding: 0;
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-xl);
    background: var(--color-raised);
    color: var(--color-text);
  }

  .drawer[open] {
    display: flex;
    flex-direction: column;
    width: min(var(--sheet-drawer-width), 100vw);
    height: 100vh;
    max-height: 100vh;
    margin: 0 0 0 auto;
    border-top: 0;
    border-right: 0;
    border-bottom: 0;
    border-radius: 0;
  }

  .sheet::backdrop {
    background: rgb(0 0 0 / 50%);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-4) 0;
  }

  .title {
    min-width: 0;
    font-size: var(--text-lg);
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-3) var(--space-4) var(--space-4);
    color: var(--color-text-2);
  }

  .question {
    margin-right: auto;
    color: var(--color-text-2);
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: var(--border-width) solid var(--color-border);
  }
</style>
