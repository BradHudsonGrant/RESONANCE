<script lang="ts">
  import MonoLabel from '../design/MonoLabel.svelte';
  import Sheet from '../design/Sheet.svelte';
  import TextInput from '../design/TextInput.svelte';
  import { shortcuts, type ShortcutGroup } from './shortcuts';

  interface Props {
    open?: boolean;
    groups: ShortcutGroup[];
  }

  let { open = $bindable(false), groups }: Props = $props();

  let search = $state('');
  const needle = $derived(search.trim().toLowerCase());
  const listed = $derived(
    groups
      .map((group) => ({
        group,
        entries: Object.values(shortcuts).filter(
          (entry) =>
            entry.group === group &&
            [group, entry.does, entry.shown ?? '', ...entry.keys].some((text) =>
              text.toLowerCase().includes(needle),
            ),
        ),
      }))
      .filter(({ entries }) => entries.length > 0),
  );

  $effect(() => {
    if (!open) search = '';
  });
</script>

<Sheet bind:open title="Keyboard shortcuts">
  <div class="shortcuts">
    <TextInput
      bind:value={search}
      type="search"
      leadingIcon="search"
      label="Find a shortcut"
      hideLabel
      placeholder="Find a shortcut"
    />
    <div class="groups">
      {#each listed as { group, entries } (group)}
        <section aria-label={group}>
          <MonoLabel text={group} />
          <dl>
            {#each entries as entry (entry.does)}
              <div class="entry">
                <dt>{entry.does}</dt>
                <dd>
                  {#each entry.shown ? [entry.shown] : entry.keys as key (key)}
                    <kbd>{key}</kbd>
                  {/each}
                </dd>
              </div>
            {/each}
          </dl>
        </section>
      {:else}
        <p class="empty">No shortcut matches</p>
      {/each}
    </div>
  </div>
</Sheet>

<style>
  .shortcuts {
    display: grid;
    gap: var(--space-4);
    min-width: 0;
  }

  /* A fixed height, so the sheet does not jump as the list narrows. */
  .groups {
    display: grid;
    align-content: start;
    gap: var(--space-5);
    height: min(480px, calc(100vh - 220px));
    overflow-y: auto;
    padding-inline-end: var(--space-2);
  }

  dl {
    margin: var(--space-1) 0 0;
  }

  .entry {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: var(--control-height-md);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  dt {
    min-width: 0;
    color: var(--color-text);
    font-size: var(--text-md);
  }

  dd {
    display: flex;
    flex: 0 0 auto;
    gap: var(--space-1-5);
    margin: 0;
  }

  kbd {
    padding: var(--space-0-5) var(--space-1-5);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-xs);
    color: var(--color-text-2);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    white-space: nowrap;
  }

  .empty {
    margin: 0;
    color: var(--color-text-2);
    font-size: var(--text-md);
  }
</style>
