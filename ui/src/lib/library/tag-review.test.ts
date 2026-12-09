// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { fakeTrack } from './fake-library';
import type { MatchCandidateSummary } from '../ipc/bindings/MatchCandidateSummary';
import type { PrepItem } from '../ipc/bindings/PrepItem';
import type { PrepStageName } from '../ipc/bindings/PrepStageName';
import type { StagedField } from '../ipc/bindings/StagedField';
import type { StoreSiteKind } from '../ipc/bindings/StoreSiteKind';
import type { TagName } from '../ipc/bindings/TagName';
import type { TrackCandidateArtwork } from '../ipc/bindings/TrackCandidateArtwork';
import LookUpStrip from './LookUpStrip.svelte';
import TagReview from './TagReview.svelte';
import { basisSentence, failuresText, lengthDifference } from './tag-review';
import { TagReviewState, type TagReviewClient } from './tag-review-state.svelte';

HTMLElement.prototype.showPopover ??= () => {};
HTMLElement.prototype.hidePopover ??= () => {};

const STAGED_ORDER: TagName[] = ['title', 'artist', 'mix', 'album', 'genre', 'label', 'year'];

function makeFields(overrides: Partial<Record<TagName, Partial<StagedField>>>): StagedField[] {
  return STAGED_ORDER.map((field) => {
    const custom = overrides[field] ?? {};
    return {
      field,
      current_value: custom.current_value ?? null,
      current_provenance: custom.current_provenance ?? null,
      proposed_value: custom.proposed_value ?? null,
      provider: custom.provider ?? null,
      confidence: custom.confidence ?? null,
      audio_matched: custom.audio_matched ?? false,
      status: custom.status ?? null,
      locked_by_user: custom.locked_by_user ?? false,
      changes: custom.changes ?? false,
      dirty_on_disk: custom.dirty_on_disk ?? false,
    };
  });
}

function proposal(value: string, provider = 'musicbrainz'): Partial<StagedField> {
  return {
    proposed_value: value,
    provider,
    confidence: 0.94,
    audio_matched: true,
    status: 'pending',
    changes: true,
  };
}

function candidate(index: number, over: Partial<MatchCandidateSummary> = {}) {
  const evidence = {
    basis: 'audio_fingerprint' as const,
    providers: ['acoustid', 'musicbrainz'],
    primary_provider: 'musicbrainz',
    duration_delta_ms: 400,
    preview_similarity: null,
    catno_matched: false,
    isrc_matched: false,
    url: null,
  };
  return {
    index,
    provider: 'musicbrainz',
    providers: ['musicbrainz'],
    confidence: 0.94,
    audio_matched: true,
    artist: 'Kaden',
    title: 'Horizon',
    mix: null,
    album: 'Horizon EP',
    label: 'Vector Recordings',
    catno: 'VEC001',
    year: 2024,
    genre: null,
    subgenre: null,
    track_number: null,
    duration_delta_ms: 400,
    url: null,
    has_artwork: false,
    artwork_provider: null,
    artwork_hash: null,
    evidence,
    ...over,
  } satisfies MatchCandidateSummary;
}

function makeItem(index: number, stage: PrepStageName = 'review'): PrepItem {
  const track = fakeTrack(index);
  const review = stage === 'review';
  return {
    track,
    missing: ['artist', 'title', 'genre', 'label', 'year'],
    review_token: 'review-' + track.id,
    fields: makeFields(
      review
        ? {
            title: proposal(`Track ${index + 1}`),
            artist: proposal('Kaden'),
            label: proposal('Vector Recordings'),
          }
        : {},
    ),
    artwork: { track_id: track.id, artwork: null, proposed: null, dirty_on_disk: false },
    quality: [],
    pending_fields: review ? 3 : 0,
    provider: review ? 'musicbrainz' : null,
    confidence: review ? 0.94 : 0,
    audio_matched: review,
    needs_url: false,
    changeable_confidences: [],
    release: null,
    evidence: review ? candidate(0).evidence : null,
    candidates: review ? [candidate(0), candidate(1, { confidence: 0.7, album: 'Remixes' })] : [],
    selected_candidate: 0,
    candidates_expanded: false,
    steps: [],
    has_unwritten: false,
    online_checked: stage !== 'not_searched',
    stage,
  };
}

function makeClient(items: PrepItem[]) {
  const find = (id: number) => items.find((item) => item.track.id === id)!;
  const client = {
    item: vi.fn(async (id: number) => items.find((item) => item.track.id === id) ?? null),
    acceptAndWrite: vi.fn(async (ids: number[]) => ({
      written: ids.length,
      library_fields: 0,
      reverted_fields: 0,
      operation_id: 45 as number | null,
      failed: [] as { track_id: number; path: string; reason: string }[],
    })),
    skip: vi.fn(async (ids: number[]) => ({ tracks: ids.length, fields: 1 })),
    selectCandidate: vi.fn(async (id: number) => find(id)),
    useCandidateArtwork: vi.fn(async (id: number) => find(id)),
    candidateArtwork: vi.fn(async (id: number): Promise<TrackCandidateArtwork> => ({
      track_id: id,
      candidates: [],
    })),
    skipArtwork: vi.fn(async (id: number) => find(id)),
    identifyWithUrl: vi.fn(async (id: number) => ({
      track_id: id,
      steps: [],
      best: null,
      needs_url: false,
    })),
    storeSearchPage: vi.fn(
      async (_id: number, site: StoreSiteKind) => `https://${site}.com/search?q=Night+Drive`,
    ),
    openStoreSearch: vi.fn(async () => {}),
  };
  return client satisfies TagReviewClient;
}

/** The review of the first item, shown as the Tags tab shows it. */
async function showReview(items: PrepItem[], searching = false) {
  const client = makeClient(items);
  const feedback = { say: vi.fn(), fail: vi.fn() };
  const review = new TagReviewState(client, feedback);
  await review.show(items[0]!.track.id);
  const onsearch = vi.fn();
  const onedit = vi.fn();
  const view = render(TagReview, { review, searching, onsearch, onedit });
  const region = await screen.findByRole('region', { name: 'Tag review' });
  return { client, feedback, review, onsearch, onedit, view, region };
}

describe('Tag review', () => {
  it('saves one suggested tag with its own button', async () => {
    const items = [makeItem(0)];
    const { client } = await showReview(items);
    await fireEvent.click(screen.getByRole('button', { name: 'Save Label' }));
    await waitFor(() =>
      expect(client.acceptAndWrite).toHaveBeenCalledWith(
        [items[0]!.track.id],
        ['label'],
        false,
        'review-' + items[0]!.track.id,
      ),
    );
    expect(client.skip).not.toHaveBeenCalled();
  });

  it('reads the track again after a save, so the saved suggestions go', async () => {
    const items = [makeItem(0)];
    const { client } = await showReview(items);
    client.acceptAndWrite.mockImplementationOnce(async (ids: number[]) => {
      items[0] = makeItem(0, 'done');
      return {
        written: ids.length,
        library_fields: 0,
        reverted_fields: 0,
        operation_id: 45,
        failed: [],
      };
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Save all' }));
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Save all' })).toBeNull());
    expect(client.item).toHaveBeenCalledTimes(2);
  });

  it('says why a save was refused or a file was not saved', async () => {
    const items = [makeItem(0)];
    const { client, feedback } = await showReview(items);
    client.acceptAndWrite.mockRejectedValueOnce(new Error('The suggestions changed'));
    await fireEvent.click(screen.getByRole('button', { name: 'Save all' }));
    await waitFor(() =>
      expect(feedback.fail).toHaveBeenCalledWith(new Error('The suggestions changed')),
    );
    const failed = [
      { track_id: items[0]!.track.id, path: 'D:/a.mp3', reason: 'File is read-only' },
    ];
    client.acceptAndWrite.mockResolvedValueOnce({
      written: 0,
      library_fields: 0,
      reverted_fields: 0,
      operation_id: null,
      failed,
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Save Title' }));
    await waitFor(() => expect(feedback.fail).toHaveBeenCalledWith(failuresText(failed)));
    expect(client.skip).not.toHaveBeenCalled();
  });

  it('shows the covers of the matches and keeps the file cover when chosen', async () => {
    const item = makeItem(0);
    item.artwork = { ...item.artwork, artwork: 'a'.repeat(64) };
    item.candidates = [
      candidate(0, { has_artwork: true, artwork_provider: 'Discogs' }),
      candidate(1, { has_artwork: true, artwork_provider: 'Bandcamp' }),
    ];
    const client = makeClient([item]);
    client.candidateArtwork.mockImplementation(async (id: number) => ({
      track_id: id,
      candidates: [0, 1].map((index) => ({
        index,
        has_artwork: true,
        artwork_provider: 'Discogs',
        artwork_hash: String(index).repeat(64),
      })),
    }));
    const review = new TagReviewState(client, { say: vi.fn(), fail: vi.fn() });
    await review.show(item.track.id);
    render(TagReview, { review, searching: false, onsearch: vi.fn(), onedit: vi.fn() });
    await waitFor(() => expect(client.candidateArtwork).toHaveBeenCalledWith(item.track.id, 0));
    expect(screen.getByText('3 to choose from')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /Use cover from Bandcamp/ }));
    await waitFor(() =>
      expect(client.useCandidateArtwork).toHaveBeenCalledWith(
        item.track.id,
        1,
        false,
        'review-' + item.track.id,
      ),
    );
    await fireEvent.click(screen.getByRole('button', { name: /In the file/ }));
    await waitFor(() => expect(client.skipArtwork).toHaveBeenCalledWith(item.track.id));
  });

  it('shows every tag, marking the missing ones', async () => {
    await showReview([makeItem(0)]);
    const table = screen.getByRole('table');
    expect(table.textContent).toContain('Genre');
    expect(table.textContent).toContain('Missing');
    expect(screen.getByText('3 suggested')).toBeTruthy();
  });

  it('saves every change with Enter, skips with S and chooses a match by number', async () => {
    const items = [makeItem(0)];
    const { client, region } = await showReview(items);
    await fireEvent.keyDown(region, { key: 'Enter' });
    await waitFor(() =>
      expect(client.acceptAndWrite).toHaveBeenCalledWith(
        [items[0]!.track.id],
        ['title', 'artist', 'label'],
        false,
        'review-' + items[0]!.track.id,
      ),
    );
    await waitFor(() =>
      expect(screen.getByRole('region', { name: 'Tag review' }).getAttribute('aria-busy')).toBe(
        'false',
      ),
    );
    await fireEvent.keyDown(screen.getByRole('region', { name: 'Tag review' }), { key: 's' });
    await waitFor(() => expect(client.skip).toHaveBeenCalledWith([items[0]!.track.id], []));
    await waitFor(() =>
      expect(screen.getByRole('region', { name: 'Tag review' }).getAttribute('aria-busy')).toBe(
        'false',
      ),
    );
    await fireEvent.keyDown(screen.getByRole('region', { name: 'Tag review' }), { key: '2' });
    await waitFor(() =>
      expect(client.selectCandidate).toHaveBeenCalledWith(
        items[0]!.track.id,
        1,
        'review-' + items[0]!.track.id,
      ),
    );
  });

  it('leaves the number keys alone outside the Tags tab', async () => {
    const { client } = await showReview([makeItem(0)]);
    await fireEvent.keyDown(window, { key: '2' });
    expect(client.selectCandidate).not.toHaveBeenCalled();
  });

  it('looks a track up with Enter when nothing waits, and saves fixes first', async () => {
    const { onsearch, region } = await showReview([makeItem(0, 'not_searched')]);
    await fireEvent.keyDown(region, { key: 'Enter' });
    expect(onsearch).toHaveBeenCalledOnce();

    document.body.innerHTML = '';
    const fixes = [{ ...makeItem(1), stage: 'not_searched' as const, candidates: [] }];
    const second = await showReview(fixes);
    await fireEvent.keyDown(second.region, { key: 'Enter' });
    await waitFor(() => expect(second.client.acceptAndWrite).toHaveBeenCalled());
    expect(second.onsearch).not.toHaveBeenCalled();
  });

  it('looks up a release link pasted anywhere outside a text box', async () => {
    const items = [makeItem(0)];
    const { client } = await showReview(items);
    const link = 'https://someone.bandcamp.com/track/night-drive';
    const paste = new Event('paste', { bubbles: true, cancelable: true });
    Object.defineProperty(paste, 'clipboardData', {
      value: { getData: (type: string) => (type === 'text/plain' ? link : '') },
    });
    window.dispatchEvent(paste);
    await waitFor(() =>
      expect(client.identifyWithUrl).toHaveBeenCalledWith(items[0]!.track.id, link),
    );
    expect(paste.defaultPrevented).toBe(true);

    const typed = new Event('paste', { bubbles: true, cancelable: true });
    Object.defineProperty(typed, 'clipboardData', {
      value: { getData: () => 'https://soundcloud.com/someone/night-drive' },
    });
    screen.getByRole('textbox', { name: 'Use a release link' }).dispatchEvent(typed);
    expect(client.identifyWithUrl).toHaveBeenCalledTimes(1);
  });

  it('looks up a release link dropped on the review', async () => {
    const items = [makeItem(0)];
    const { client, region } = await showReview(items);
    const link = 'https://soundcloud.com/someone/night-drive';
    const drop = new Event('drop', { bubbles: true, cancelable: true });
    Object.defineProperty(drop, 'dataTransfer', {
      value: {
        types: ['text/uri-list', 'text/plain'],
        getData: (type: string) => (type === 'text/uri-list' ? `# from a tab\r\n${link}` : ''),
      },
    });
    region.dispatchEvent(drop);
    await waitFor(() =>
      expect(client.identifyWithUrl).toHaveBeenCalledWith(items[0]!.track.id, link),
    );
  });

  it('opens the store search for the track', async () => {
    const items = [makeItem(0)];
    const { client } = await showReview(items);
    await fireEvent.click(screen.getByRole('button', { name: 'Find on Bandcamp' }));
    await waitFor(() =>
      expect(client.openStoreSearch).toHaveBeenCalledWith(
        'https://bandcamp.com/search?q=Night+Drive',
      ),
    );
    expect(client.storeSearchPage).toHaveBeenCalledWith(items[0]!.track.id, 'bandcamp');
  });

  it('offers a release page the store window shows, then uses it', async () => {
    const items = [makeItem(0)];
    const { client, review } = await showReview(items);
    await fireEvent.click(screen.getByRole('button', { name: 'Find on SoundCloud' }));
    await waitFor(() => expect(client.openStoreSearch).toHaveBeenCalled());
    review.storePageOpened('https://soundcloud.com/someone/night-drive');
    await fireEvent.click(await screen.findByRole('button', { name: 'Use this page' }));
    await waitFor(() =>
      expect(client.identifyWithUrl).toHaveBeenCalledWith(
        items[0]!.track.id,
        'https://soundcloud.com/someone/night-drive',
      ),
    );
  });
});

describe('Look-up strip', () => {
  it('shows how far a look-up has gone', () => {
    render(LookUpStrip, {
      job: {
        id: 10,
        kind: 'identify_online',
        done_items: 3,
        total_items: 8,
        paused: false,
      } as never,
      found: null,
      onshowfirst: vi.fn(),
    });
    expect(screen.getByText('3 of 8 tracks')).toBeTruthy();
  });

  it('says what a look-up found and offers to show the matches first', async () => {
    const onshowfirst = vi.fn();
    render(LookUpStrip, {
      job: null,
      found: { searched: 12, review: 9, noMatch: 3 },
      onshowfirst,
    });
    expect(screen.getByRole('status').textContent).toMatch(/Looked up tags for\s+12\s+tracks/);
    await fireEvent.click(screen.getByRole('button', { name: 'Show them first' }));
    expect(onshowfirst).toHaveBeenCalledOnce();
  });
});

describe('tag review words', () => {
  it('words the evidence for a DJ', () => {
    expect(basisSentence('tags_only')).toBe('Only the names match. Listen before saving');
    expect(lengthDifference(400)).toBe('Same length');
    expect(lengthDifference(-2500)).toBe('2.5 s shorter');
    expect(lengthDifference(null)).toBe('');
  });

  it('names the first file not saved and counts the rest', () => {
    expect(
      failuresText([
        { track_id: 1, path: 'D:/Music/a.mp3', reason: 'File is read-only' },
        { track_id: 2, path: 'D:/Music/b.mp3', reason: 'File is read-only' },
      ]),
    ).toBe('a.mp3 was not saved: File is read-only · 1 other file not saved');
  });
});
