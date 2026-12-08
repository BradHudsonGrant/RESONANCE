<script lang="ts" module>
  /**
   * A command runs now, names the milestone that builds it, or is a note that cannot be chosen,
   * such as why the text is not a filter. `detail` says what the command acts on.
   */
  export type Command = { name: string; detail?: string; shortcut?: string } & (
    | { run: () => void; arrives?: undefined; note?: undefined }
    | { arrives: string; run?: undefined; note?: undefined }
    | { note: true; run?: undefined; arrives?: undefined }
  );
</script>

<script lang="ts">
  import { untrack } from 'svelte';

  import Button from '../design/Button.svelte';
  import DataTag from '../design/DataTag.svelte';
  import SlashChip from '../design/SlashChip.svelte';
  import TextInput from '../design/TextInput.svelte';
  import type { DescribedFilter } from '../ipc/bindings/DescribedFilter';
  import type { SlashExample } from '../ipc/bindings/SlashExample';

  interface Props {
    commands: Command[];
    /** The id of the field, so Ctrl+K anywhere can put the cursor in it. */
    inputId: string;
    search?: string;
    /** Filters to start from, most used first. */
    examples?: SlashExample[];
    onfocus?: () => void;
    onblur?: () => void;
    /** Given while the search covers one collection: searches the whole library instead. */
    onsearcheverywhere?: () => void;
    /** Moves on to the tracks the text found. */
    onresults?: () => void;
    /** Reads a `/` filter in the core. */
    parseFilter?: (text: string) => Promise<DescribedFilter>;
    onsearch?: (text: string) => void;
    onfilter?: (filter: DescribedFilter) => void;
  }

  let {
    commands,
    inputId,
    search = '',
    examples = [],
    onfocus,
    onblur,
    onsearcheverywhere,
    onresults,
    parseFilter,
    onsearch,
    onfilter,
  }: Props = $props();

  const shortcutBadge = /Mac/.test(navigator.userAgent) ? '⌘ K' : 'Ctrl K';
  const listId = $props.id();
  let query = $state('');
  let lastSearchProp = '';
  let focused = $state(false);
  /** Escape closed the suggestions. Typing opens them again. */
  let dismissed = $state(false);
  let active = $state(0);

  $effect(() => {
    if (search !== lastSearchProp) {
      lastSearchProp = search;
      if (!query.trim().startsWith('/')) query = search;
    }
  });

  // The filter the slash text makes, read by the core. One read is on the wire at a time and
  // only the newest text waits behind it, with no timer.
  let parsed = $state<{ text: string; filter: DescribedFilter | null; error: string | null }>({
    text: '',
    filter: null,
    error: null,
  });
  let parsing = false;
  let parseWaiting: string | null = null;
  /** Enter came before the core had read this text, so it runs once the answer is here. */
  let enterWaiting: string | null = null;

  async function readFilter(text: string) {
    if (!parseFilter) return;
    if (parsing) {
      parseWaiting = text;
      return;
    }
    parsing = true;
    let next: string | null = text;
    while (next !== null) {
      const asked = next;
      parseWaiting = null;
      try {
        const filter = await parseFilter(asked);
        parsed = { text: asked, filter, error: null };
      } catch (error) {
        parsed = {
          text: asked,
          filter: null,
          error: error instanceof Error ? error.message : String(error),
        };
      }
      next = parseWaiting;
    }
    parsing = false;
    if (enterWaiting !== null && enterWaiting === parsed.text && open) {
      enterWaiting = null;
      choose(matching[nextRunnable(0, 1)]);
    }
  }

  /** Fewer letters than this are a search, so Enter on a short name never runs a command. */
  const COMMAND_LETTERS = 3;

  /** The commands with a word that starts with `text`. */
  function named(text: string): Command[] {
    const start = ` ${text.toLowerCase()}`;
    return commands.filter((command) => ` ${command.name.toLowerCase()}`.includes(start));
  }

  const slashMode = $derived(query.trim().startsWith('/'));
  const slashText = $derived(query.trim().replace(/^\/\s*/, ''));
  const matching = $derived.by((): Command[] => {
    if (slashMode) {
      if (slashText === '') {
        return [
          ...examples.map((example): Command => ({
            name: `/ ${example.text}`,
            detail: example.description,
            run: () => startExample(example.text),
          })),
          ...commands.filter((command) => !command.note),
        ];
      }
      const current = parsed.text === slashText ? parsed : null;
      if (current?.filter) {
        const filter = current.filter;
        return [
          { name: `Filter: ${filter.label}`, run: () => onfilter?.(filter) },
          ...named(slashText),
        ];
      }
      const found = current ? named(slashText) : [];
      if (found.length > 0) return found;
      return [{ name: current?.error ?? 'Reading the filter…', note: true }];
    }
    const text = query.trim();
    if (!text) return commands.filter((command) => !command.note);
    return text.length < COMMAND_LETTERS ? [] : named(text);
  });
  const open = $derived(
    focused && !dismissed && (slashMode || query.trim() === '' || matching.length > 0),
  );

  // A filter read after the text was typed turns the list's note into a command, so the
  // highlight moves onto it.
  $effect(() => {
    void matching;
    untrack(() => {
      if (!matching[active]?.run) active = nextRunnable(0, 1);
    });
  });

  /** The nearest command that can run, from `from` in the direction of `step`. */
  function nextRunnable(from: number, step: 1 | -1): number {
    const count = matching.length;
    for (let tried = 0; tried < count; tried++) {
      const index = (((from + step * tried) % count) + count) % count;
      if (matching[index]?.run) return index;
    }
    return -1;
  }

  function reset() {
    enterWaiting = null;
    focused = true;
    dismissed = false;
    active = nextRunnable(0, 1);
  }

  function oninput() {
    reset();
    if (!query.trim().startsWith('/')) {
      onsearch?.(query);
    } else if (slashText !== '') {
      void readFilter(slashText);
    }
  }

  function clearAndBlur() {
    focused = false;
    if (query.trim().startsWith('/')) {
      query = search;
    } else if (query !== '') {
      query = '';
      onsearch?.('');
    }
    document.getElementById(inputId)?.blur();
  }

  function choose(command: Command | undefined) {
    if (!command?.run) return;
    const wasSlash = slashMode;
    focused = false;
    if (wasSlash) {
      query = search;
    } else {
      query = '';
      onsearch?.('');
    }
    document.getElementById(inputId)?.blur();
    command.run();
  }

  /** Puts an example in the field with its value selected, ready to be typed over. */
  function startExample(text: string) {
    query = `/ ${text}`;
    focused = true;
    dismissed = false;
    active = 0;
    void readFilter(text);
    const el = document.getElementById(inputId) as HTMLInputElement | null;
    el?.focus();
    const space = text.lastIndexOf(' ');
    el?.setSelectionRange(space >= 0 ? space + 3 : 2, query.length);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      if (!open || (active < 0 && !slashMode)) {
        if (event.key === 'ArrowUp' || slashMode || !onresults) return;
        event.preventDefault();
        onresults();
        return;
      }
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      active = nextRunnable(active + step, step);
      document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: 'nearest' });
    } else if (event.key === 'Enter') {
      if (open && active >= 0) {
        event.preventDefault();
        choose(matching[active]);
      } else if (open && slashMode && parsed.text !== slashText) {
        event.preventDefault();
        enterWaiting = slashText;
      } else if (!slashMode && query.trim() !== '' && onresults) {
        event.preventDefault();
        onresults();
      }
    } else if (event.key === 'Escape') {
      event.preventDefault();
      if (open && query.trim() !== '') dismissed = true;
      else clearAndBlur();
    }
  }
</script>

<header class="command-bar">
  <div class="palette">
    <TextInput
      id={inputId}
      label="Commands"
      hideLabel
      size="lg"
      leadingIcon="search"
      {shortcutBadge}
      placeholder="Search tracks, or type / for filters and commands"
      autocomplete="off"
      role="combobox"
      aria-expanded={open}
      aria-controls={listId}
      aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
      bind:value={query}
      onfocus={() => {
        onfocus?.();
        reset();
      }}
      onblur={() => {
        focused = false;
        onblur?.();
      }}
      {oninput}
      {onkeydown}
    />
    {#if open}
      <div class="panel">
        {#if query.trim() === '' && examples.length > 0}
          <!-- For the mouse. Typing / lists the same filters for the keyboard. -->
          <div class="chips">
            {#each examples as example (example.text)}
              <span role="presentation" onmousedown={(event) => event.preventDefault()}>
                <SlashChip
                  command="/ {example.text}"
                  description={example.description}
                  tabindex={-1}
                  onclick={() => startExample(example.text)}
                />
              </span>
            {/each}
          </div>
        {/if}
        <ul class="list" id={listId} role="listbox" aria-label="Commands">
          <!-- mousemove, because rows scrolled under a still mouse send mouseenter. -->
          {#each matching as command, index (command.name)}
            <li
              id="{listId}-{index}"
              class={['option', { active: index === active }]}
              role="option"
              aria-selected={index === active}
              aria-disabled={command.run ? undefined : 'true'}
              onmousedown={(event) => {
                event.preventDefault();
                choose(command);
              }}
              onmousemove={() => {
                if (command.run) active = index;
              }}
            >
              <span class={['name', { code: command.name.startsWith('/ ') }]}>{command.name}</span>
              {#if command.arrives}
                <DataTag variant="rect" label="Arrives in {command.arrives}" />
              {:else if command.detail}
                <span class="detail">{command.detail}</span>
              {:else if command.shortcut}
                <kbd class="numeric">{command.shortcut}</kbd>
              {/if}
            </li>
          {:else}
            <li class="none">No command matches.</li>
          {/each}
        </ul>
      </div>
    {/if}
  </div>
  {#if onsearcheverywhere && !slashMode && query.trim() !== ''}
    <Button
      size="lg"
      onclick={() => {
        onsearcheverywhere();
        document.getElementById(inputId)?.focus();
      }}>Search everywhere</Button
    >
  {/if}
</header>

<style>
  .command-bar {
    display: flex;
    align-items: center;
    gap: var(--space-2-5);
    padding: var(--space-3) var(--space-5) var(--space-3-5);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .palette {
    position: relative;
    flex: 1;
    min-width: 0;
    max-width: var(--command-bar-max-width);
  }

  .command-bar > :global(.button) {
    height: var(--control-height-lg);
  }

  .panel {
    position: absolute;
    top: calc(100% + var(--space-1));
    right: 0;
    left: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    max-height: 60vh;
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-lg);
    background: var(--color-raised);
  }

  /* One row high: a chip that does not fit wraps onto the hidden second row. */
  .chips {
    display: flex;
    flex-shrink: 0;
    flex-wrap: wrap;
    gap: var(--space-2-5) var(--space-4);
    height: calc(var(--control-height-xs) + 2 * var(--space-2-5));
    padding: var(--space-2-5) var(--space-3);
    overflow: hidden;
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .list {
    min-height: 0;
    margin: 0;
    padding: var(--space-1);
    overflow-y: auto;
    list-style: none;
  }

  .option,
  .none {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: var(--row-height);
    padding: 0 var(--space-2-5);
    border-radius: var(--radius-sm);
  }

  .option {
    cursor: default;
  }

  .option.active {
    background: var(--color-surface-2);
  }

  .option[aria-disabled='true'],
  .none {
    color: var(--color-muted);
  }

  .name {
    flex-shrink: 0;
  }

  .code {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }

  .detail {
    min-width: 0;
    overflow: hidden;
    color: var(--color-text-2);
    font-size: var(--text-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .option[aria-disabled='true'] .detail {
    color: var(--color-muted);
  }

  kbd {
    color: var(--color-text-2);
    font-size: var(--text-xs);
  }
</style>
