import type { AcceptedProposals } from '../ipc/bindings/AcceptedProposals';
import type { AcceptedTagWriteReport } from '../ipc/bindings/AcceptedTagWriteReport';
import type { PrepItem } from '../ipc/bindings/PrepItem';
import type { StoreSiteKind } from '../ipc/bindings/StoreSiteKind';
import type { TagName } from '../ipc/bindings/TagName';
import type { TrackCandidateArtwork } from '../ipc/bindings/TrackCandidateArtwork';
import type { TrackIdentification } from '../ipc/bindings/TrackIdentification';
import { failuresText, formatUrlLookupNotice, reviewableFields } from './tag-review';

export interface TagReviewClient {
  item: (trackId: number) => Promise<PrepItem | null>;
  /** Saves to the files. Null when the user decided against it on seeing the changes. */
  acceptAndWrite: (
    trackIds: number[],
    fields: TagName[] | null,
    includeArtwork: boolean,
    expectedReview?: string,
  ) => Promise<AcceptedTagWriteReport | null>;
  skip: (trackIds: number[], fields: TagName[]) => Promise<AcceptedProposals>;
  selectCandidate: (trackId: number, index: number, expectedReview: string) => Promise<PrepItem>;
  useCandidateArtwork: (
    trackId: number,
    index: number,
    accept: boolean,
    expectedReview: string,
  ) => Promise<PrepItem>;
  /** Fetches a match's cover for viewing, without suggesting it. */
  candidateArtwork: (trackId: number, index: number) => Promise<TrackCandidateArtwork>;
  skipArtwork: (trackId: number) => Promise<PrepItem>;
  identifyWithUrl: (trackId: number, url: string) => Promise<TrackIdentification>;
  /** The store's search page for a track, or null when it has no title to search for. */
  storeSearchPage: (trackId: number, site: StoreSiteKind) => Promise<string | null>;
  /** Opens the store's search, in its own window in the app. */
  openStoreSearch: (url: string) => Promise<void>;
}

/** Where the review says what it is doing and what went wrong: the activity line. */
export interface ReviewFeedback {
  say: (text: string) => void;
  fail: (error: unknown) => void;
}

/**
 * The review of the selected track's tags: its matches, suggestions and covers, and the actions on
 * them. One track at a time; the table holds the rest.
 */
export class TagReviewState {
  item = $state.raw<PrepItem | null>(null);
  /** An action is running, or its track is being read again, so the buttons wait. */
  busy = $state(false);
  linkBusy = $state(false);
  /** The release page the store window shows for this track, ready to use. */
  storePage = $state<string | null>(null);
  #chosenCover = $state.raw<Record<number, number>>({});
  #matchArt = $state.raw<Record<string, string | null>>({});
  // Plain bookkeeping for requests already sent; nothing renders from it.
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  #artRequested = new Set<string>();
  #trackId: number | null = null;
  #storeTarget: number | null = null;
  #generation = 0;

  #client: TagReviewClient;
  #feedback: ReviewFeedback;

  constructor(client: TagReviewClient, feedback: ReviewFeedback) {
    this.#client = client;
    this.#feedback = feedback;
  }

  /** The cover the user picked from the matches, by match index. */
  get chosenCover(): number | undefined {
    return this.item ? this.#chosenCover[this.item.track.id] : undefined;
  }

  /** The fetched cover of a match the summary has no picture for yet. */
  artFor(index: number): string | null {
    return this.item ? (this.#matchArt[this.item.track.id + ':' + index] ?? null) : null;
  }

  /** Suggestions and a cover are waiting on the track. */
  get waiting(): boolean {
    return !!this.item && (reviewableFields(this.item).length > 0 || !!this.item.artwork.proposed);
  }

  /** Reads the track's review, or clears it. Reading the same track again keeps what was picked. */
  async show(trackId: number | null) {
    if (trackId !== this.#trackId) {
      this.#trackId = trackId;
      this.item = null;
      this.storePage = null;
    }
    if (trackId === null) return;
    const generation = ++this.#generation;
    try {
      const item = await this.#client.item(trackId);
      if (generation !== this.#generation) return;
      this.item = item;
      if (item) void this.#loadMatchArt(item);
    } catch (error) {
      if (generation === this.#generation) this.#feedback.fail(error);
    }
  }

  /** The store window has a release page open. */
  storePageOpened(url: string) {
    if (this.#storeTarget !== null && this.#storeTarget === this.#trackId) this.storePage = url;
  }

  async #run(action: (item: PrepItem) => Promise<void>) {
    const item = this.item;
    if (!item || this.busy) return;
    this.busy = true;
    try {
      await action(item);
    } catch (error) {
      this.#feedback.fail(error);
    } finally {
      await this.show(item.track.id);
      this.busy = false;
    }
  }

  #forgetCover(trackId: number) {
    if (!(trackId in this.#chosenCover)) return;
    const next = { ...this.#chosenCover };
    delete next[trackId];
    this.#chosenCover = next;
  }

  /** Saves these suggestions to the file. The core names the save, with its undo. */
  accept(fields: TagName[], includeArtwork: boolean) {
    if (!fields.length && !includeArtwork) return Promise.resolve();
    return this.#run(async (item) => {
      const report = await this.#client.acceptAndWrite(
        [item.track.id],
        fields,
        includeArtwork,
        item.review_token,
      );
      if (!report) return;
      if (report.operation_id !== null) this.#forgetCover(item.track.id);
      if (report.failed.length) this.#feedback.fail(failuresText(report.failed));
    });
  }

  acceptAll() {
    const item = this.item;
    if (!item) return Promise.resolve();
    return this.accept(
      reviewableFields(item).map((field) => field.field),
      !!item.artwork.proposed,
    );
  }

  skip() {
    return this.#run(async (item) => {
      await this.#client.skip([item.track.id], []);
      this.#feedback.say('Skipped the suggestions for ' + item.track.title);
    });
  }

  choose(index: number) {
    if (this.item?.selected_candidate === index) return Promise.resolve();
    return this.#run(async (item) => {
      await this.#client.selectCandidate(item.track.id, index, item.review_token);
      this.#forgetCover(item.track.id);
    });
  }

  useCover(index: number) {
    return this.#run(async (item) => {
      await this.#client.useCandidateArtwork(item.track.id, index, false, item.review_token);
      this.#chosenCover = { ...this.#chosenCover, [item.track.id]: index };
    });
  }

  keepFileCover() {
    return this.#run(async (item) => {
      await this.#client.skipArtwork(item.track.id);
      this.#forgetCover(item.track.id);
    });
  }

  /** Looks the track up from a release page. True when it found a match. */
  async lookupLink(link: string): Promise<boolean> {
    if (this.linkBusy) return false;
    this.linkBusy = true;
    let found = false;
    await this.#run(async (item) => {
      try {
        const result = await this.#client.identifyWithUrl(item.track.id, link);
        this.#feedback.say(formatUrlLookupNotice(result));
        found = !!result.best;
      } finally {
        this.linkBusy = false;
      }
    });
    return found;
  }

  async findOnStore(site: StoreSiteKind) {
    const item = this.item;
    if (!item || this.busy) return;
    try {
      const url = await this.#client.storeSearchPage(item.track.id, site);
      if (!url) {
        this.#feedback.say('Add a title to search for first');
        return;
      }
      this.#storeTarget = item.track.id;
      this.storePage = null;
      await this.#client.openStoreSearch(url);
    } catch (error) {
      this.#feedback.fail(error);
    }
  }

  async useStorePage() {
    const page = this.storePage;
    if (page && (await this.lookupLink(page))) this.storePage = null;
  }

  /** Covers of the matches, fetched for viewing as soon as the track opens. */
  async #loadMatchArt(item: PrepItem) {
    const wanted = item.candidates
      .filter((candidate) => candidate.has_artwork && !candidate.artwork_hash)
      .map((candidate) => candidate.index)
      .filter((index) => !this.#artRequested.has(item.track.id + ':' + index))
      .slice(0, 8);
    for (const index of wanted) {
      const key = item.track.id + ':' + index;
      if (this.#artRequested.has(key)) continue;
      this.#artRequested.add(key);
      try {
        const result = await this.#client.candidateArtwork(item.track.id, index);
        const found: Record<string, string | null> = {};
        for (const state of result.candidates) {
          found[item.track.id + ':' + state.index] = state.artwork_hash;
        }
        this.#matchArt = { ...this.#matchArt, ...found };
      } catch {
        // A cover that cannot be fetched leaves the placeholder. The match itself still works.
      }
    }
  }
}
