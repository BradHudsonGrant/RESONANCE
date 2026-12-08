// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import { fakeTrack } from '../library/fake-library';
import type { CopyFile } from '../ipc/bindings/CopyFile';
import type { MatchCandidateSummary } from '../ipc/bindings/MatchCandidateSummary';
import type { PrepItem } from '../ipc/bindings/PrepItem';
import type { StoreSiteKind } from '../ipc/bindings/StoreSiteKind';
import type { PrepStageName } from '../ipc/bindings/PrepStageName';
import type { StagedField } from '../ipc/bindings/StagedField';
import type { TagName } from '../ipc/bindings/TagName';
import type { TrackCandidateArtwork } from '../ipc/bindings/TrackCandidateArtwork';
import type { TrackCopies } from '../ipc/bindings/TrackCopies';
import Prep, { type PrepClient } from './Prep.svelte';
import { keepPlaces, nextActive, rowsToFetch } from './prep-order';
import {
  basisSentence,
  formatSaveNotice,
  lengthDifference,
  missingNow,
  rowStatus,
  stageSummary,
} from './prep-view';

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
  const inStage = (stage: PrepStageName | null) =>
    items.filter((item) => stage === null || item.stage === stage);
  const stageRank: PrepStageName[] = ['review', 'not_searched', 'no_match', 'done'];
  const client = {
    trackIds: vi.fn(async (_query, _ids, stage: PrepStageName | null) =>
      inStage(stage).map((item) => item.track.id),
    ),
    prepOrder: vi.fn(async (_query, ids: number[] | null, byStage: 'asc' | 'desc' | null) => {
      let shown = ids ? items.filter((item) => ids.includes(item.track.id)) : [...items];
      if (byStage) {
        const rank = (item: PrepItem) => stageRank.indexOf(item.stage);
        shown = shown.sort((a, b) => (byStage === 'asc' ? rank(a) - rank(b) : rank(b) - rank(a)));
      }
      const count = (stage: PrepStageName) => shown.filter((item) => item.stage === stage).length;
      return {
        ids: shown.map((item) => item.track.id),
        stages: {
          review: count('review'),
          not_searched: count('not_searched'),
          no_match: count('no_match'),
          done: count('done'),
        },
      };
    }),
    prepItems: vi.fn(async (ids: number[]) =>
      ids.flatMap((id) => items.filter((item) => item.track.id === id)),
    ),
    acceptAndWrite: vi.fn(async (ids: number[]) => ({
      written: ids.length,
      library_fields: 0,
      reverted_fields: 0,
      operation_id: 45 as number | null,
      failed: [] as { track_id: number; path: string; reason: string }[],
    })),
    skipItems: vi.fn(async (ids: number[]) => ({ tracks: ids.length, fields: 1 })),
    selectCandidate: vi.fn(async (id: number) => items.find((item) => item.track.id === id)!),
    useCandidateArtwork: vi.fn(async (id: number) => items.find((item) => item.track.id === id)!),
    candidateArtwork: vi.fn(async (id: number): Promise<TrackCandidateArtwork> => ({
      track_id: id,
      candidates: [],
    })),
    skipArtwork: vi.fn(async (id: number) => items.find((item) => item.track.id === id)!),
    identifyOnline: vi.fn(async () => ({
      active: [],
      recent: [],
      mix_backoff_active: false,
      last_change: null,
    })),
    identifyWithUrl: vi.fn(async (id: number) => ({
      track_id: id,
      steps: [],
      best: null,
      needs_url: false,
    })),
    storeSearchPage: vi.fn(
      async (_id: number, site: StoreSiteKind) => `https://${site}.com/search?q=Night+Drive`,
    ),
    previewBatchTag: vi.fn(async () => ({ tracks: 0, fields: 0 })),
    applyBatchTag: vi.fn(async () => ({ tracks: 0, fields: 0 })),
    previewTagWrites: vi.fn(async () => []),
    applyTagWrites: vi.fn(async () => ({ written: 0, operation_id: null, failed: [] })),
    undoOperation: vi.fn(async (id: number) => ({
      restored: 1,
      operation: {
        id,
        kind: 'write_tags' as const,
        state: 'undone' as const,
        summary: 'Restored file',
        can_undo: false,
        created_ms: 0,
        applied_ms: 1,
        undone_ms: 2,
        recovery: null,
      },
    })),
    trackCopies: vi.fn(async (id: number) => copiesOf(id)),
    keepCopy: vi.fn(async (id: number) => ({ ...copiesOf(id), copies: [], removed: 1 })),
  };
  return client satisfies PrepClient;
}

function copyFile(assetId: number, overrides: Partial<CopyFile> = {}): CopyFile {
  return {
    asset_id: assetId,
    track_id: assetId,
    kind: 'this_file',
    relation: 'This file',
    similarity: null,
    title: 'First Light',
    artist: 'Ada Marsh',
    format: 'mp3',
    location: `D:/Music/First Light ${assetId}.mp3`,
    audio: {
      duration_ms: 301_000,
      sample_rate: 44_100,
      channels: null,
      bit_depth: null,
      bitrate_kbps: 320,
    },
    flagged: false,
    missing: false,
    ...overrides,
  };
}

/** The first track has a FLAC copy on another track and a radio edit; the others have none. */
function copiesOf(trackId: number): TrackCopies {
  const files = [copyFile(trackId, { track_id: trackId })];
  if (trackId !== 1) {
    return { track_id: trackId, files, copies: [], versions: [], keep_asset_id: null, removed: 0 };
  }
  return {
    track_id: trackId,
    files,
    copies: [
      copyFile(90, {
        kind: 'same_recording',
        relation: 'Another encode',
        similarity: 0.97,
        format: 'flac',
        location: 'D:/Music/First Light.flac',
        audio: {
          duration_ms: 301_000,
          sample_rate: 44_100,
          channels: null,
          bit_depth: 16,
          bitrate_kbps: null,
        },
      }),
    ],
    versions: [
      copyFile(91, {
        kind: 'version',
        relation: 'Different mix',
        title: 'First Light (Radio Edit)',
        audio: {
          duration_ms: 180_000,
          sample_rate: 44_100,
          channels: null,
          bit_depth: null,
          bitrate_kbps: 320,
        },
      }),
    ],
    keep_asset_id: 90,
    removed: 0,
  };
}

describe('Prep', () => {
  it('lists every track in one list with a summary of where they stand', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1), makeItem(2, 'no_match')];
    const client = makeClient(items);
    render(Prep, { client });
    await waitFor(() =>
      expect(document.querySelector('.summary')?.textContent).toBe(
        '1 to review · 1 not looked up · 1 with no match',
      ),
    );
    expect(screen.queryByRole('tab')).toBeNull();
    expect(document.querySelectorAll('.row')).toHaveLength(3);
    expect(screen.getByText('Not looked up yet')).toBeTruthy();
  });

  it('shows copies and versions and keeps one copy only once confirmed', async () => {
    const items = [makeItem(0), makeItem(1)];
    const client = makeClient(items);
    render(Prep, { client });
    await waitFor(() => expect(document.querySelectorAll('.track-name')).toHaveLength(2));
    await fireEvent.click(document.querySelectorAll<HTMLButtonElement>('.track-name')[0]!);
    const section = await screen.findByRole('region', { name: 'Copies and versions' });
    expect(section.textContent).toContain('Another encode · 97% match');
    expect(section.textContent).toContain('Best copy');
    expect(section.textContent).toContain('First Light (Radio Edit)');
    expect(section.textContent).toContain('Different mix');

    const keeps = screen.getAllByRole('button', { name: 'Keep this copy' });
    expect(keeps).toHaveLength(2);
    await fireEvent.click(keeps[1]!);
    expect(client.keepCopy).not.toHaveBeenCalled();
    expect(section.textContent).toContain('move 1 other to the Recycle Bin');
    await fireEvent.click(screen.getByRole('button', { name: 'Move to the bin' }));
    await waitFor(() => expect(client.keepCopy).toHaveBeenCalledWith(1, 90));
    await screen.findByText('Moved 1 copy to the Recycle Bin');
  });

  it('keeps every track in its place when a save changes its status', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1), makeItem(2, 'not_searched')];
    const client = makeClient(items);
    render(Prep, { client });
    const titles = () =>
      [...document.querySelectorAll('.row .title')].map((node) => node.textContent);
    await screen.findByText('Not looked up yet');
    const before = titles();
    await fireEvent.click(document.querySelectorAll<HTMLButtonElement>('.track-name')[1]!);
    items[1] = { ...items[1]!, stage: 'done', fields: makeFields({}), pending_fields: 0 };
    await fireEvent.click(await screen.findByRole('button', { name: 'Save all' }));
    await waitFor(() => expect(client.acceptAndWrite).toHaveBeenCalled());
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Save all' })).toBeNull());
    expect(titles()).toEqual(before);
  });

  it('focuses the open track once loaded, unless focus has moved meanwhile', async () => {
    const items = [makeItem(0), makeItem(1)];
    const first = render(Prep, {
      client: makeClient(items),
      takeFocus: true,
      resumeTrackId: items[1]!.track.id,
    });
    await waitFor(() =>
      expect(document.activeElement).toBe(document.querySelectorAll('.track-name')[1]),
    );
    first.unmount();

    const client = makeClient(items);
    const order = await client.prepOrder({}, null, null);
    let loaded: (value: typeof order) => void = () => {};
    client.prepOrder.mockImplementationOnce(() => new Promise((resolve) => (loaded = resolve)));
    render(Prep, { client, takeFocus: true });
    const filter = screen.getByRole('combobox', { name: 'Filter tracks' });
    filter.focus();
    loaded(order);
    await waitFor(() => expect(document.querySelectorAll('.track-name')).toHaveLength(2));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(document.activeElement).toBe(filter);
  });

  it('sorts by status with work first, then the other way', async () => {
    const items = [makeItem(0, 'done'), makeItem(1, 'not_searched'), makeItem(2)];
    const client = makeClient(items);
    render(Prep, { client });
    await waitFor(() => expect(document.querySelectorAll('.row')).toHaveLength(3));
    await fireEvent.click(screen.getByRole('button', { name: 'Sort by status' }));
    await waitFor(() =>
      expect(document.querySelector('.row .status')?.getAttribute('data-stage')).toBe('review'),
    );
    await fireEvent.click(screen.getByRole('button', { name: /Sort by status/ }));
    await waitFor(() =>
      expect(document.querySelector('.row .status')?.getAttribute('data-stage')).toBe('done'),
    );
  });

  it('finds matches for every track in the tab without ticking any', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1, 'not_searched'), makeItem(2, 'done')];
    const client = makeClient(items);
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Look up tags (2)' }));
    await waitFor(() =>
      expect(client.identifyOnline).toHaveBeenCalledWith(
        [items[0]!.track.id, items[1]!.track.id],
        true,
      ),
    );
    expect(client.trackIds).toHaveBeenCalledWith(null, null, 'not_searched');
  });

  it('looks up tags for the ticked tracks only', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1, 'not_searched')];
    const client = makeClient(items);
    render(Prep, { client });
    await fireEvent.click(
      await screen.findByRole('checkbox', { name: 'Tick ' + items[1]!.track.title }),
    );
    expect(screen.getByText('1 ticked')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Look up tags (1)' }));
    await waitFor(() =>
      expect(client.identifyOnline).toHaveBeenCalledWith([items[1]!.track.id], true),
    );
  });

  it('accepts one suggested tag with its own button', async () => {
    const items = [makeItem(0), makeItem(1)];
    const client = makeClient(items);
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Save Label' }));
    await waitFor(() =>
      expect(client.acceptAndWrite).toHaveBeenCalledWith(
        [items[0]!.track.id],
        ['label'],
        false,
        'review-' + items[0]!.track.id,
      ),
    );
    expect(client.skipItems).not.toHaveBeenCalled();
    expect(await screen.findByText('Saved to 1 file')).toBeTruthy();
  });

  it('says it is saving until the file is written', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    let finish = () => {};
    client.acceptAndWrite.mockImplementationOnce(
      (ids) =>
        new Promise((resolve) => {
          finish = () => {
            items[0] = makeItem(0, 'done');
            resolve({
              written: ids.length,
              library_fields: 0,
              reverted_fields: 0,
              operation_id: 45,
              failed: [],
            });
          };
        }),
    );
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Save all' }));
    expect(await screen.findByText('Saving ' + items[0]!.track.title)).toBeTruthy();
    finish();
    expect(await screen.findByText('Saved to 1 file')).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Save all' })).toBeNull());
  });

  it('saves while another library change is still being read', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    const view = render(Prep, { client, revision: 0 });
    await screen.findByRole('button', { name: 'Save all' });
    client.prepOrder.mockImplementationOnce(() => new Promise(() => {}));
    await view.rerender({ client, revision: 1 });
    await fireEvent.click(screen.getByRole('button', { name: 'Save all' }));
    expect(await screen.findByText('Saved to 1 file')).toBeTruthy();
    expect(client.acceptAndWrite).toHaveBeenCalledOnce();
  });

  it('says why a save was refused', async () => {
    const client = makeClient([makeItem(0)]);
    client.acceptAndWrite.mockRejectedValueOnce(new Error('The suggestions changed'));
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Save all' }));
    expect(await screen.findByText('The suggestions changed')).toBeTruthy();
  });

  it('keeps the save notice when a search finishes afterwards', async () => {
    const items = [makeItem(0), makeItem(1, 'not_searched')];
    const client = makeClient(items);
    client.identifyOnline.mockResolvedValueOnce({
      active: [{ id: 12, kind: 'identify_online', status: 'running' }],
      recent: [],
      mix_backoff_active: false,
      last_change: null,
    } as never);
    const view = render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Look up tags (1)' }));
    await waitFor(() => expect(client.identifyOnline).toHaveBeenCalled());
    await fireEvent.click(await screen.findByRole('button', { name: 'Save Label' }));
    expect(await screen.findByText('Saved to 1 file')).toBeTruthy();
    await view.rerender({
      client,
      recentOnlineJob: { id: 12, kind: 'identify_online', status: 'completed' } as never,
    });
    expect(await screen.findByText(/Looked up tags for/)).toBeTruthy();
    expect(screen.getByText('Saved to 1 file')).toBeTruthy();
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
    render(Prep, { client });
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
    const client = makeClient([makeItem(0)]);
    render(Prep, { client });
    const table = await screen.findByRole('table');
    expect(table.textContent).toContain('Genre');
    expect(table.textContent).toContain('Missing');
    expect(screen.getByText('3 suggested')).toBeTruthy();
  });

  it('shows search progress in Prep and what the search found', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1, 'not_searched')];
    const client = makeClient(items);
    client.identifyOnline.mockResolvedValueOnce({
      active: [],
      recent: [{ id: 9, kind: 'identify_online', status: 'done' }],
      mix_backoff_active: false,
      last_change: null,
    } as never);
    const view = render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Look up tags (2)' }));
    expect(await screen.findByText(/Looked up tags for/)).toBeTruthy();
    expect(client.prepOrder).toHaveBeenCalledWith(
      null,
      [items[0]!.track.id, items[1]!.track.id],
      null,
    );
    await view.rerender({
      client,
      activeOnlineJob: {
        id: 10,
        kind: 'identify_online',
        done_items: 3,
        total_items: 8,
        paused: false,
      } as never,
    });
    expect(await screen.findByText('3 of 8 tracks')).toBeTruthy();
  });
  it('saves every change with Enter and leaves nothing to skip', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
    await fireEvent.keyDown(window, { key: 'Enter' });
    await waitFor(() =>
      expect(client.acceptAndWrite).toHaveBeenCalledWith(
        [items[0]!.track.id],
        ['title', 'artist', 'label'],
        false,
        'review-' + items[0]!.track.id,
      ),
    );
    expect(client.skipItems).not.toHaveBeenCalled();
  });

  it('keeps the rest of a failed save waiting and lists the file', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    client.acceptAndWrite.mockResolvedValueOnce({
      written: 0,
      library_fields: 0,
      reverted_fields: 0,
      operation_id: null,
      failed: [{ track_id: items[0]!.track.id, path: 'a.mp3', reason: 'File is read-only' }],
    });
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Save Title' }));
    expect(await screen.findByText('1 file needs attention')).toBeTruthy();
    expect(client.skipItems).not.toHaveBeenCalled();
    expect(screen.queryByRole('button', { name: 'Undo save' })).toBeNull();
  });

  it('skips a track with S and undoes a save with Ctrl+Z', async () => {
    const items = [makeItem(0), makeItem(1)];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
    await fireEvent.keyDown(window, { key: 's' });
    await waitFor(() => expect(client.skipItems).toHaveBeenCalledWith([items[0]!.track.id], []));
    await fireEvent.click(await screen.findByRole('button', { name: 'Save 3 changes' }));
    await screen.findByText('Saved to 1 file');
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(client.undoOperation).toHaveBeenCalledWith(45));
    expect(await screen.findByText('Restored 1 file')).toBeTruthy();
  });

  it('chooses another match with its number key', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
    await fireEvent.keyDown(window, { key: '2' });
    await waitFor(() =>
      expect(client.selectCandidate).toHaveBeenCalledWith(
        items[0]!.track.id,
        1,
        'review-' + items[0]!.track.id,
      ),
    );
  });

  it('looks up a release link pasted anywhere outside a text box', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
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
    document.getElementById('prep-release-link')!.dispatchEvent(typed);
    expect(client.identifyWithUrl).toHaveBeenCalledTimes(1);
  });

  it('looks up a release link dropped on Prep', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
    const link = 'https://soundcloud.com/someone/night-drive';
    const drop = new Event('drop', { bubbles: true, cancelable: true });
    Object.defineProperty(drop, 'dataTransfer', {
      value: {
        types: ['text/uri-list', 'text/plain'],
        getData: (type: string) => (type === 'text/uri-list' ? `# from a tab\r\n${link}` : ''),
      },
    });
    screen.getByRole('region', { name: 'Prep' }).dispatchEvent(drop);
    await waitFor(() =>
      expect(client.identifyWithUrl).toHaveBeenCalledWith(items[0]!.track.id, link),
    );
  });

  it('opens the store search for the track in a new tab in a browser', async () => {
    const items = [makeItem(0)];
    const client = makeClient(items);
    const open = vi.spyOn(window, 'open').mockReturnValue(null);
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Find on Bandcamp' }));
    await waitFor(() =>
      expect(client.storeSearchPage).toHaveBeenCalledWith(items[0]!.track.id, 'bandcamp'),
    );
    await waitFor(() =>
      expect(open).toHaveBeenCalledWith(
        'https://bandcamp.com/search?q=Night+Drive',
        '_blank',
        'noopener,noreferrer',
      ),
    );
    expect(
      await screen.findByText('Open the release, copy its address and paste it here'),
    ).toBeTruthy();
    open.mockRestore();
  });

  it('searches the focused track with Enter when it has not been searched', async () => {
    const items = [makeItem(0, 'not_searched')];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByText('Not looked up yet');
    await fireEvent.keyDown(window, { key: 'Enter' });
    await waitFor(() =>
      expect(client.identifyOnline).toHaveBeenCalledWith([items[0]!.track.id], true),
    );
  });

  it('ticks every track in the view, drawn or not', async () => {
    const items = Array.from({ length: 120 }, (_, i) => makeItem(i));
    const client = makeClient(items);
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('checkbox', { name: 'Select all tracks' }));
    expect(await screen.findByText('120 ticked')).toBeTruthy();
    expect(document.querySelectorAll('.row').length).toBeLessThan(120);
    await fireEvent.click(screen.getByRole('button', { name: 'Save ticked' }));
    await waitFor(() =>
      expect(client.acceptAndWrite).toHaveBeenCalledWith(
        items.map((item) => item.track.id),
        null,
        true,
      ),
    );
  });

  it('keeps Library filters when filtering for a missing tag', async () => {
    const client = makeClient([makeItem(0)]);
    render(Prep, { client, batchQuery: { text: 'crate' }, batchTrackIds: [1, 2] });
    await fireEvent.change(await screen.findByRole('combobox', { name: 'Filter tracks' }), {
      target: { value: 'artwork' },
    });
    await waitFor(() =>
      expect(client.prepOrder).toHaveBeenCalledWith(
        {
          text: 'crate',
          filters: [{ any_of: [{ column: 'artwork', condition: { op: 'missing' } }] }],
        },
        [1, 2],
        null,
      ),
    );
  });

  it('accepts the fixes with Enter before it searches a track not yet searched', async () => {
    const items = [{ ...makeItem(0), stage: 'not_searched' as const, candidates: [] }];
    const client = makeClient(items);
    render(Prep, { client });
    await screen.findByRole('button', { name: 'Save 3 changes' });
    await fireEvent.keyDown(window, { key: 'Enter' });
    await waitFor(() => expect(client.acceptAndWrite).toHaveBeenCalled());
    expect(client.identifyOnline).not.toHaveBeenCalled();
  });

  it('moves new matches to the top even when already sorted by status', async () => {
    const items = [makeItem(0, 'not_searched'), makeItem(1, 'not_searched')];
    const client = makeClient(items);
    client.identifyOnline.mockImplementationOnce(async () => {
      items[1] = { ...items[1]!, stage: 'review' };
      return {
        active: [],
        recent: [{ id: 9, kind: 'identify_online', status: 'done' }],
        mix_backoff_active: false,
        last_change: null,
      } as never;
    });
    render(Prep, { client });
    await fireEvent.click(await screen.findByRole('button', { name: 'Sort by status' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Look up tags (2)' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Show them first' }));
    await waitFor(() =>
      expect(document.querySelector('.row .title')?.textContent).toBe(items[1]!.track.title),
    );
  });

  it('drops a track the core no longer has instead of asking for it again', async () => {
    const items = [makeItem(0), makeItem(1)];
    const client = makeClient(items);
    client.prepItems.mockImplementation(async (ids: number[]) =>
      ids.flatMap((id) => items.filter((item) => item.track.id === id && item !== items[1])),
    );
    render(Prep, { client });
    await waitFor(() => expect(document.querySelectorAll('.row')).toHaveLength(1));
    const calls = client.prepItems.mock.calls.length;
    await new Promise((resolve) => setTimeout(resolve, 200));
    expect(client.prepItems.mock.calls.length).toBe(calls);
  });
});

describe('prep order', () => {
  it('keeps every place and adds new tracks at the end', () => {
    expect(keepPlaces([3, 1, 2], [1, 2, 4, 3])).toEqual([3, 1, 2, 4]);
    expect(keepPlaces([3, 1, 2], [2, 3])).toEqual([3, 2]);
  });

  it('opens the track that took the place of one that left', () => {
    expect(nextActive([5, 6, 7], [5, 7], 6)).toBe(7);
    expect(nextActive([5, 6, 7], [5, 6], 7)).toBe(6);
    expect(nextActive([5, 6], [5, 6], 6)).toBe(6);
    expect(nextActive([5], [], 5)).toBeNull();
    expect(nextActive([], [8, 9], null)).toBe(8);
  });

  it('fetches the window and the open track', () => {
    expect(rowsToFetch([1, 2, 3, 4, 5], 0, 2, 5)).toEqual([1, 2, 5]);
    expect(rowsToFetch([1, 2, 3], 0, 2, 1)).toEqual([1, 2]);
  });
});

describe('prep view', () => {
  it('sums up where the tracks stand, leaving out empty stages', () => {
    expect(stageSummary({ review: 36, not_searched: 1395, no_match: 0, done: 2 })).toEqual([
      { number: '36', words: 'to review' },
      { number: '1,395', words: 'not looked up' },
      { number: '2', words: 'done' },
    ]);
    expect(stageSummary({ review: 0, not_searched: 0, no_match: 0, done: 0 })).toEqual([]);
  });

  it('describes each row by its stage', () => {
    expect(rowStatus(makeItem(0))).toEqual({
      primary: 'Audio match',
      secondary: [
        { number: '94%', words: '' },
        { number: '3', words: 'to save' },
      ],
    });
    const base = makeItem(1);
    const local = {
      ...base,
      candidates: [],
      evidence: null,
      fields: base.fields.map((field) => ({ ...field, provider: field.provider && 'filename' })),
    };
    expect(rowStatus({ ...local, stage: 'not_searched', online_checked: false })).toEqual({
      primary: 'Not looked up',
      secondary: [{ number: '3', words: 'fixes from filename' }],
    });
    expect(rowStatus({ ...makeItem(2, 'no_match'), needs_url: true })).toEqual({
      primary: 'No match',
      secondary: [{ words: 'Use a release link' }],
    });
    const lockedOnly = { ...makeItem(3), candidates: [], fields: makeFields({}) };
    expect(rowStatus(lockedOnly)).toEqual({ primary: 'Matched online', secondary: [] });
  });

  it('words the evidence for a DJ', () => {
    expect(basisSentence('tags_only')).toBe('Only the names match. Listen before saving');
    expect(lengthDifference(400)).toBe('Same length');
    expect(lengthDifference(-2500)).toBe('2.5 s shorter');
    expect(lengthDifference(null)).toBe('');
  });

  it('names the missing tags with the cover after the artist and title', () => {
    expect(missingNow(makeItem(0))).toEqual(['artist', 'title', 'cover', 'genre', 'label', 'year']);
    expect(missingNow({ ...makeItem(0), missing: ['genre'] })).toEqual(['cover', 'genre']);
  });

  it('formats save notices with digits', () => {
    expect(
      formatSaveNotice({ written: 2, library_fields: 1, reverted_fields: 0, failed: [] }),
    ).toBe('Saved to 2 files · 1 field saved to library');
  });
});
