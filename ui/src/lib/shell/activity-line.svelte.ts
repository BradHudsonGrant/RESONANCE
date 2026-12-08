import type { ActivitySnapshot } from '../ipc/bindings/ActivitySnapshot';
import type { JournalOperation } from '../ipc/bindings/JournalOperation';
import type { HistoryClient } from './OperationHistory.svelte';

/** Long enough to read the line and reach Undo. */
const RESULT_MS = 6_000;

export interface LineResult {
  text: string;
  /** The operation Undo takes back, where it can. */
  undo: number | null;
}

function reason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** What the activity line says when no job has it: how the last action ended. */
export class ActivityLineState {
  result = $state<LineResult | null>(null);
  /** Stays until it is dismissed. */
  error = $state<string | null>(null);
  undoing = $state(false);

  #client: HistoryClient;
  #onundone: () => void;
  #finished: Set<string> | null = null;
  #change: string | null = null;
  #held = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Undos asked for while one runs, which can take seconds when the bin is involved. */
  #queued = 0;

  constructor(client: HistoryClient, onundone: () => void) {
    this.#client = client;
    this.#onundone = onundone;
  }

  /** Says what ended since the last snapshot. The first one is history, so it says nothing. */
  take(snapshot: ActivitySnapshot) {
    const finished = snapshot.recent.map((job) => `${job.id}:${job.finished_ms}`);
    const change = snapshot.last_change;
    const changeKey = change && `${change.id}:${change.state}`;
    const seen = this.#finished;
    const changed = changeKey !== this.#change;
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping that nothing renders
    this.#finished = new Set(finished);
    this.#change = changeKey;
    if (seen === null) return;

    snapshot.recent.forEach((job, index) => {
      if (seen.has(finished[index] ?? '')) return;
      if (job.status === 'failed') this.error = job.line;
      // A check of a folder also runs each time a file in it changes, and a rename is reported as
      // the change to files it is.
      else if (job.kind === 'scan_source' || (job.kind === 'rename_files' && changed)) return;
      else if (job.status === 'cancelled' || job.done_items > 0) this.say(job.line);
    });
    if (change && changed) this.#sayChange(change);
  }

  #sayChange(change: JournalOperation) {
    if (change.state === 'undone') this.say(`Undone: ${change.summary}`);
    else this.say(change.summary, change.can_undo ? change.id : null);
  }

  say(text: string, undo: number | null = null) {
    this.result = { text, undo };
    this.#restart();
  }

  fail(error: unknown) {
    this.error = reason(error);
  }

  dismiss() {
    this.error = null;
  }

  /** Keeps the result while the pointer or the keyboard is on the line. */
  hold(held: boolean) {
    this.#held = held;
    this.#restart();
  }

  #restart() {
    clearTimeout(this.#timer);
    if (this.#held || this.result === null) return;
    this.#timer = setTimeout(() => (this.result = null), RESULT_MS);
  }

  stop() {
    clearTimeout(this.#timer);
  }

  async undo(operationId: number) {
    if (this.undoing) return;
    await this.#run(() => this.#client.undo(operationId));
  }

  /** Takes back the newest change that can be. One asked for during another waits its turn. */
  async undoNewest() {
    if (this.undoing) {
      this.#queued += 1;
      return;
    }
    await this.#run(async () => {
      const newest = (await this.#client.recentOperations()).find(({ can_undo }) => can_undo);
      if (newest) await this.#client.undo(newest.id);
      else this.say('Nothing to undo');
    });
  }

  async #run(undo: () => Promise<unknown>) {
    this.undoing = true;
    try {
      await undo();
      this.#onundone();
    } catch (error) {
      this.fail(error);
      this.#queued = 0;
    } finally {
      this.undoing = false;
    }
    if (this.#queued > 0) {
      this.#queued -= 1;
      await this.undoNewest();
    }
  }
}
