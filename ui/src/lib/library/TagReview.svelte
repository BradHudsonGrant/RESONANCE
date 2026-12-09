<script lang="ts">
  import Button from '../design/Button.svelte';
  import Icon from '../design/Icon.svelte';
  import Provenance from '../design/Provenance.svelte';
  import Thumb from '../design/Thumb.svelte';
  import { artworkUrl } from '../ipc/artwork';
  import type { MatchCandidateSummary } from '../ipc/bindings/MatchCandidateSummary';
  import type { StagedField } from '../ipc/bindings/StagedField';
  import { linkIn } from '../ipc/store-window';
  import { pressed } from '../shell/shortcuts';
  import MatchEvidenceHeader, { formatProviderName } from './MatchEvidenceHeader.svelte';
  import {
    TAG_LABELS,
    basisSentence,
    candidateTitle,
    lengthDifference,
    localSource,
    percent,
    releaseLine,
    resolveActiveCoverIndex,
    reviewableFields,
    selectedCandidate,
  } from './tag-review';
  import type { TagReviewState } from './tag-review-state.svelte';

  interface Props {
    review: TagReviewState;
    /** A look-up is running, so another waits. */
    searching: boolean;
    onsearch: () => void;
    onedit: () => void;
    onrename?: () => void;
    onopenproviders?: () => void;
  }
  let { review, searching, onsearch, onedit, onrename, onopenproviders }: Props = $props();

  const linkId = $props.id();
  let url = $state('');
  let urlFor = -1;
  $effect.pre(() => {
    const id = review.item?.track.id ?? -1;
    if (id !== urlFor) {
      urlFor = id;
      url = '';
    }
  });

  const busy = $derived(review.busy);
  const match = $derived(review.item ? selectedCandidate(review.item) : null);
  const suggested = $derived(review.item ? reviewableFields(review.item) : []);
  const cover = $derived(review.item?.artwork.proposed ?? null);
  const covers = $derived(
    review.item?.candidates.filter((candidate) => candidate.has_artwork) ?? [],
  );
  const activeCover = $derived(
    review.item ? resolveActiveCoverIndex(review.item, review.chosenCover, covers) : null,
  );
  const keepingFileCover = $derived(!cover && !!review.item?.artwork.artwork);
  const total = $derived(suggested.length + (cover ? 1 : 0));
  const source = $derived(match || !review.item ? null : localSource(review.item));
  const needsKey = $derived(
    review.item?.steps.some((step) => step.outcome.kind === 'skipped_missing_key') ?? false,
  );
  const evidence = $derived(match?.evidence ?? review.item?.evidence ?? null);

  const verdict = $derived.by(() => {
    const item = review.item;
    if (!item) return '';
    if (match && evidence) {
      return [
        basisSentence(evidence.basis),
        lengthDifference(evidence.duration_delta_ms),
        [...new Set(evidence.providers.map(formatProviderName))].join(', '),
      ]
        .filter(Boolean)
        .join(' · ');
    }
    if (source) {
      return (
        'Suggested from the ' +
        source.toLowerCase() +
        (item.online_checked ? '. Nothing found online' : '. Not looked up yet')
      );
    }
    if (item.stage === 'not_searched') return 'Not looked up yet';
    if (item.stage === 'no_match') {
      return needsKey
        ? 'No online match. Some providers were skipped because they need a key'
        : 'No online match. Use a release link below, or edit the tags';
    }
    return total ? '' : 'Every tag is up to date';
  });

  function isSuggested(field: StagedField) {
    return field.changes && !field.locked_by_user;
  }

  async function lookup(event: SubmitEvent) {
    event.preventDefault();
    const link = url.trim();
    if (!link || review.linkBusy) return;
    if (await review.lookupLink(link)) url = '';
  }

  function matchArt(candidate: MatchCandidateSummary) {
    return candidate.artwork_hash ?? review.artFor(candidate.index);
  }

  function coverLabel(candidate: MatchCandidateSummary) {
    return (
      'Use cover from ' +
      formatProviderName(candidate.artwork_provider ?? candidate.provider) +
      (candidate.album ? ', ' + candidate.album : '')
    );
  }

  function typingIn(target: EventTarget | null) {
    return (
      target instanceof HTMLElement &&
      (target.matches(
        'input:not([type=checkbox]),textarea,select,[role="slider"],[role="combobox"],[role="listbox"]',
      ) ||
        target.isContentEditable)
    );
  }

  /** Enter and S act on the track unless a control has focus and Enter is its own. */
  function onkeydown(event: KeyboardEvent) {
    const item = review.item;
    if (event.defaultPrevented || !item || typingIn(event.target)) return;
    const onControl =
      event.target instanceof HTMLElement &&
      !!event.target.closest('button,a[href],[role="button"],[role="tab"],summary');
    const number = pressed(event, 'chooseMatch');
    if (number && item.candidates.length > 1) {
      const candidate = item.candidates[Number(number) - 1];
      if (candidate) {
        event.preventDefault();
        void review.choose(candidate.index);
      }
    } else if (pressed(event, 'saveTrack') && !onControl) {
      event.preventDefault();
      if (review.waiting) void review.acceptAll();
      else if (item.stage !== 'done' && !searching) onsearch();
    } else if (pressed(event, 'skipTrack') && review.waiting) {
      event.preventDefault();
      void review.skip();
    } else if (pressed(event, 'lookUpTags') && !searching) {
      event.preventDefault();
      onsearch();
    }
  }

  // A release link pasted anywhere outside a text box is looked up for this track.
  function onpaste(event: ClipboardEvent) {
    if (event.defaultPrevented || !review.item || typingIn(event.target)) return;
    if (document.querySelector('dialog[open], [role="menu"]')) return;
    const link = linkIn(event.clipboardData?.getData('text/plain') ?? '');
    if (!link) return;
    event.preventDefault();
    void review.lookupLink(link);
  }

  function droppedLink(transfer: DataTransfer | null) {
    if (!transfer || transfer.types.includes('Files')) return false;
    return transfer.types.includes('text/uri-list') || transfer.types.includes('text/plain');
  }

  function ondragover(event: DragEvent) {
    if (!review.item || !droppedLink(event.dataTransfer)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
  }

  function ondrop(event: DragEvent) {
    const transfer = event.dataTransfer;
    if (!review.item || !droppedLink(transfer)) return;
    const link = linkIn(
      transfer?.getData('text/uri-list') || transfer?.getData('text/plain') || '',
    );
    if (!link) return;
    event.preventDefault();
    void review.lookupLink(link);
  }
</script>

<svelte:window {onpaste} />

{#if review.item}
  {@const item = review.item}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section
    class="review"
    aria-label="Tag review"
    aria-busy={busy}
    {onkeydown}
    {ondragover}
    {ondrop}
  >
    <div class="verdict-row">
      {#if verdict}
        <p class="verdict">
          {#if match}<span class="numeric confidence">{percent(match.confidence)}</span>{/if}
          <span>{verdict}</span>
        </p>
      {/if}
      <div class="verdict-actions">
        {#if item.stage === 'not_searched' || item.stage === 'no_match' || source}
          <Button size="sm" disabled={searching} title="Look up tags (F)" onclick={onsearch}>
            <Icon name="search" size="xs" />{item.stage === 'no_match'
              ? 'Look up again'
              : 'Look up tags'}
          </Button>
        {/if}
        {#if needsKey && onopenproviders}
          <Button size="sm" onclick={onopenproviders}>Provider settings</Button>
        {/if}
      </div>
    </div>

    {#if item.candidates.length}
      <section class="group" aria-labelledby="{linkId}-matches">
        <h3 id="{linkId}-matches">
          Matches found <span class="numeric">{item.candidates.length.toLocaleString('en-GB')}</span
          >
        </h3>
        <ol class="matches">
          {#each item.candidates as candidate, position (candidate.index)}
            {@const active = candidate.index === item.selected_candidate}
            <li>
              <button
                type="button"
                class="match"
                aria-pressed={active}
                disabled={busy}
                title={position < 9 ? 'Use this match (' + (position + 1) + ')' : 'Use this match'}
                onclick={() => void review.choose(candidate.index)}
              >
                <span class="keycap numeric" aria-hidden="true"
                  >{position < 9 ? position + 1 : ''}</span
                >
                <Thumb
                  seed={candidate.index + item.track.id}
                  size="sm"
                  src={matchArt(candidate) ? artworkUrl(matchArt(candidate)!) : null}
                  alt=""
                />
                <span class="match-text">
                  <span class="name">{candidateTitle(candidate)}</span>
                  <span class="meta"
                    >{[releaseLine(candidate), formatProviderName(candidate.provider)]
                      .filter(Boolean)
                      .join(' · ')}</span
                  >
                </span>
                <span class="match-side">
                  <span class="numeric">{percent(candidate.confidence)}</span>
                  <span class="in-use" class:shown={active}>{active ? 'In use' : 'Use'}</span>
                </span>
              </button>
            </li>
          {/each}
        </ol>
      </section>
    {/if}

    <section class="group" aria-labelledby="{linkId}-tags">
      <div class="group-head">
        <h3 id="{linkId}-tags">
          Tags
          {#if total}<span class="numeric">{total.toLocaleString('en-GB')} suggested</span>{/if}
        </h3>
        {#if total}
          <Button
            size="sm"
            disabled={busy}
            title="Save all (Enter)"
            onclick={() => void review.acceptAll()}>Save all</Button
          >
        {/if}
      </div>
      <table class="tags">
        <thead>
          <tr>
            <th scope="col">Tag</th>
            <th scope="col">In the file</th>
            <th scope="col"
              ><span class="wide-only">Suggested</span><span class="narrow-only">Value</span></th
            >
            <th scope="col" aria-label="Action"></th>
          </tr>
        </thead>
        <tbody>
          <tr class:suggested={!!cover}>
            <th scope="row">Cover</th>
            <td>
              {#if item.artwork.artwork}
                <Thumb
                  seed={item.track.id}
                  size="sm"
                  src={artworkUrl(item.artwork.artwork)}
                  alt="Cover in the file"
                />
              {:else}<span class="missing">Missing</span>{/if}
            </td>
            <td>
              {#if cover}
                <Thumb
                  seed={item.track.id + 1}
                  size="sm"
                  src={artworkUrl(cover.artwork)}
                  alt="Suggested cover"
                />
              {:else}
                <span class={['in-file', { missing: !item.artwork.artwork }]}>
                  {#if item.artwork.artwork}<Thumb
                      seed={item.track.id}
                      size="sm"
                      src={artworkUrl(item.artwork.artwork)}
                      alt="Cover in the file"
                    />{:else}Missing{/if}
                </span>
              {/if}
            </td>
            <td class="action">
              {#if cover}
                <Button
                  size="sm"
                  disabled={busy}
                  aria-label="Save cover"
                  onclick={() => void review.accept([], true)}>Save</Button
                >
              {/if}
            </td>
          </tr>
          {#each item.fields as field (field.field)}
            {@const offered = isSuggested(field)}
            <tr class:suggested={offered}>
              <th scope="row">{TAG_LABELS[field.field]}</th>
              <td class:old={offered} title={field.current_value ?? ''}>
                {#if field.current_value && field.current_provenance === 'user'}<Provenance
                    origin={{ kind: 'confirmed' }}>{field.current_value}</Provenance
                  >{:else if field.current_value}{field.current_value}{:else}<span class="missing"
                    >Missing</span
                  >{/if}
              </td>
              <td title={field.proposed_value ?? ''}>
                {#if offered}{field.proposed_value || 'Clear'}{:else if field.changes}<span
                    class="kept">{field.proposed_value}</span
                  >{:else}<span class={['in-file', { missing: !field.current_value }]}
                    >{field.current_value || 'Missing'}</span
                  >{/if}
                {#if field.changes && field.provider === 'analysis' && field.confidence !== null}<span
                    class="source"
                    >{formatProviderName(field.provider)}
                    <span class="numeric">{percent(field.confidence)}</span></span
                  >{/if}
              </td>
              <td class="action">
                {#if offered}
                  <Button
                    size="sm"
                    disabled={busy}
                    aria-label={'Save ' + TAG_LABELS[field.field]}
                    onclick={() => void review.accept([field.field], false)}>Save</Button
                  >
                {:else if field.changes}
                  <span class="kept" title="You set this tag, so suggestions never change it"
                    >Yours</span
                  >
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>

    {#if covers.length}
      <section class="group" aria-labelledby="{linkId}-covers">
        <h3 id="{linkId}-covers">
          Cover <span class="numeric"
            >{(covers.length + (item.artwork.artwork ? 1 : 0)).toLocaleString('en-GB')} to choose from</span
          >
        </h3>
        <div class="cover-grid" role="group" aria-labelledby="{linkId}-covers">
          {#if item.artwork.artwork}
            <button
              type="button"
              class="cover-tile"
              aria-pressed={keepingFileCover}
              disabled={busy}
              onclick={() => void review.keepFileCover()}
            >
              <Thumb seed={item.track.id} size="lg" src={artworkUrl(item.artwork.artwork)} alt="" />
              <span class="cover-name">In the file</span>
              <span class="cover-state">{keepingFileCover ? 'Kept' : 'Keep'}</span>
            </button>
          {/if}
          {#each covers as candidate (candidate.index)}
            {@const chosen = !!cover && candidate.index === activeCover}
            {@const art = matchArt(candidate)}
            <button
              type="button"
              class="cover-tile"
              aria-pressed={chosen}
              aria-label={coverLabel(candidate)}
              title={coverLabel(candidate)}
              disabled={busy}
              onclick={() => void review.useCover(candidate.index)}
            >
              <Thumb
                seed={candidate.index + item.track.id}
                size="lg"
                src={art ? artworkUrl(art) : null}
                alt=""
              />
              <span class="cover-name"
                >{formatProviderName(candidate.artwork_provider ?? candidate.provider)}</span
              >
              <span class="cover-state">{chosen ? 'Suggested' : 'Use'}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <form class="link" onsubmit={lookup}>
      <label for="{linkId}-link">Use a release link</label>
      <input
        id="{linkId}-link"
        type="url"
        bind:value={url}
        placeholder="Address of the release page"
        autocomplete="off"
      />
      <Button type="submit" size="sm" disabled={busy || review.linkBusy || !url.trim()}
        >{review.linkBusy ? 'Looking up' : 'Look up'}</Button
      >
      <div class="stores">
        <Button size="sm" disabled={busy} onclick={() => void review.findOnStore('bandcamp')}
          >Find on Bandcamp</Button
        >
        <Button size="sm" disabled={busy} onclick={() => void review.findOnStore('soundcloud')}
          >Find on SoundCloud</Button
        >
      </div>
      {#if review.storePage}
        <div class="store-page" role="status">
          <span class="page-address" title={review.storePage}>{review.storePage}</span>
          <Button
            variant="primary"
            size="sm"
            disabled={busy || review.linkBusy}
            onclick={() => void review.useStorePage()}>Use this page</Button
          >
        </div>
      {/if}
    </form>

    <div class="details">
      <MatchEvidenceHeader evidence={item.evidence} steps={item.steps} {onopenproviders} />
    </div>

    <footer class="actions">
      {#if total}
        <Button
          variant="primary"
          size="sm"
          disabled={busy}
          title="Save all (Enter)"
          onclick={() => void review.acceptAll()}
        >
          {total === 1 ? 'Save 1 change' : 'Save ' + total.toLocaleString('en-GB') + ' changes'}
        </Button>
        <Button
          size="sm"
          disabled={busy}
          title="Skip the suggestions (S)"
          onclick={() => void review.skip()}>Skip</Button
        >
      {/if}
      <span class="spacer"></span>
      <Button size="sm" title="Edit tags (E)" onclick={onedit}>Edit tags</Button>
      {#if onrename}
        <Button size="sm" onclick={onrename}>Rename file</Button>
      {/if}
    </footer>
  </section>
{/if}

<style>
  .review {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    container-type: inline-size;
  }
  p {
    margin: 0;
  }
  .meta {
    min-width: 0;
    font-size: var(--text-sm);
    color: var(--color-text-2);
    overflow-wrap: anywhere;
  }
  .verdict-row {
    display: grid;
    gap: var(--space-3);
  }
  .verdict {
    display: flex;
    align-items: baseline;
    gap: var(--space-2-5);
    font-size: var(--text-sm);
    color: var(--color-text-2);
  }
  .confidence {
    font-size: var(--text-lg);
    color: var(--color-text);
  }
  .verdict-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2-5);
  }
  .verdict-actions:empty {
    display: none;
  }
  .source {
    margin-inline-start: var(--space-2);
    font-size: var(--text-sm);
    color: var(--color-text-2);
  }
  .verdict-actions :global(button),
  .actions :global(button) {
    gap: var(--space-1-5);
  }
  .group {
    display: grid;
    gap: var(--space-2);
    min-width: 0;
  }
  .group-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  h3 {
    margin: 0;
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--color-text-2);
  }
  h3 .numeric {
    color: var(--color-muted);
    font-weight: var(--weight-regular);
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    min-width: 0;
  }
  .matches li + li {
    border-top: var(--border-width) solid var(--color-border);
  }
  .match {
    width: 100%;
    min-width: 0;
    display: grid;
    grid-template-columns: var(--control-height-keybadge) var(--thumb-sm) minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2);
    font: inherit;
    text-align: left;
    color: var(--color-text);
    background: transparent;
    border: 0;
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-out);
  }
  .match:hover:not(:disabled) {
    background: var(--color-surface);
  }
  .match[aria-pressed='true'] {
    background: var(--color-surface-2);
  }
  .match:focus-visible,
  .keycap {
    display: inline-grid;
    place-items: center;
    height: var(--control-height-keybadge);
    font-size: var(--text-xs);
    color: var(--color-text-2);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-xs);
  }
  .keycap:empty {
    border-color: transparent;
  }
  .match-text {
    min-width: 0;
    display: grid;
    gap: var(--space-1);
  }
  .match-text .name,
  .match-text .meta {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font-size: var(--text-md);
  }
  .match-side {
    display: grid;
    justify-items: end;
    gap: var(--space-1);
    font-size: var(--text-sm);
    color: var(--color-text-2);
  }
  .in-use {
    font-size: var(--text-xs);
    color: var(--color-muted);
  }
  .in-use.shown {
    color: var(--color-text);
  }
  .match:hover:not(:disabled) .in-use {
    color: var(--color-text);
  }
  .link {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-2-5);
    font-size: var(--text-sm);
  }
  .link label {
    color: var(--color-text-2);
  }
  .stores,
  .store-page {
    grid-column: 2 / -1;
    display: flex;
    align-items: center;
    gap: var(--space-2-5);
    min-width: 0;
  }
  .page-address {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text-2);
  }
  input[type='url'] {
    min-width: 0;
    height: var(--control-height-sm);
    font: inherit;
    color: var(--color-text);
    background: var(--color-surface-2);
    border: var(--border-width) solid var(--color-border-control);
    border-radius: var(--radius-sm);
    padding-inline: var(--space-2-5);
  }
  .tags {
    width: 100%;
    border-spacing: 0;
    table-layout: fixed;
    font-size: var(--text-sm);
  }
  .tags th,
  .tags td {
    height: var(--row-height);
    padding: var(--space-1) var(--space-2-5);
    text-align: left;
    vertical-align: middle;
    border-bottom: var(--border-width) solid var(--color-border);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tags thead th {
    height: var(--table-header-height);
    font-weight: var(--weight-regular);
    color: var(--color-muted);
  }
  .tags thead th:first-child {
    width: 9rem;
  }
  .tags thead th:last-child {
    width: 6rem;
  }
  .tags tbody th {
    font-weight: var(--weight-regular);
    color: var(--color-text-2);
  }
  .tags tr.suggested {
    background: var(--color-surface);
  }
  .tags tr.suggested td:nth-child(3) {
    color: var(--color-text);
    font-weight: var(--weight-medium);
  }
  .old,
  .missing,
  .kept {
    color: var(--color-muted);
  }
  .action {
    text-align: right;
  }
  .cover-grid {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .cover-tile {
    display: grid;
    justify-items: start;
    gap: var(--space-1);
    width: calc(var(--thumb-lg) + 2 * var(--space-2));
    padding: var(--space-2);
    font: inherit;
    text-align: left;
    color: inherit;
    background: transparent;
    border: var(--border-width) solid transparent;
    border-radius: var(--radius-md);
    cursor: pointer;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out);
  }
  .cover-tile:hover:not(:disabled) {
    background: var(--color-surface-2);
  }
  .cover-tile[aria-pressed='true'] {
    border-color: var(--color-text);
  }
  .cover-tile:focus-visible {
    outline: var(--focus-ring-width) solid var(--color-focus);
    outline-offset: 1px;
  }
  .cover-name {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-sm);
  }
  .cover-state {
    font-size: var(--text-xs);
    color: var(--color-muted);
  }
  .cover-tile[aria-pressed='true'] .cover-state {
    color: var(--color-text);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2-5);
    padding-top: var(--space-3);
    border-top: var(--border-width) solid var(--color-border);
  }
  .spacer {
    flex: 1;
  }
  /* With room for one value, a tag with nothing suggested shows what the file holds. */
  .in-file,
  .narrow-only {
    display: none;
  }
  .in-file:not(.missing) {
    color: var(--color-text-2);
  }
  @container (max-width: 520px) {
    .tags th:nth-child(2),
    .tags td:nth-child(2),
    .wide-only {
      display: none;
    }
    .in-file,
    .narrow-only {
      display: inline;
    }
    .link {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .link label,
    .stores,
    .store-page {
      grid-column: 1 / -1;
    }
  }
  @media (forced-colors: active) {
    .match[aria-pressed='true'],
    .cover-tile[aria-pressed='true'] {
      outline: 2px solid Highlight;
    }
    .tags tr.suggested {
      outline: 1px solid CanvasText;
    }
  }
</style>
