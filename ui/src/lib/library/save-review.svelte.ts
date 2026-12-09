import type { AcceptedTagWriteReport } from '../ipc/bindings/AcceptedTagWriteReport';
import type { FileTagWrite } from '../ipc/bindings/FileTagWrite';
import type { SaveReview } from '../ipc/bindings/SaveReview';
import type { TagSave } from '../ipc/bindings/TagSave';

type Write = () => Promise<AcceptedTagWriteReport>;

interface Waiting {
  write: Write;
  settle: (report: AcceptedTagWriteReport | null) => void;
  fail: (error: unknown) => void;
}

/** Every save of tags goes through here, so the user sees the changes first when they asked to. */
export class TagSaveReview {
  open = $state(false);
  files = $state.raw<FileTagWrite[]>([]);

  #review: (trackIds: number[], save: TagSave) => Promise<SaveReview>;
  #waiting: Waiting | null = null;

  constructor(review: (trackIds: number[], save: TagSave) => Promise<SaveReview>) {
    this.#review = review;
  }

  /** Runs `write`, after asking if the core says to. Null when the user decided against it. */
  async save(
    trackIds: number[],
    save: TagSave,
    write: Write,
  ): Promise<AcceptedTagWriteReport | null> {
    const { ask, files } = await this.#review(trackIds, save);
    if (!ask) return write();
    this.cancel();
    return new Promise((settle, fail) => {
      this.#waiting = { write, settle, fail };
      this.files = files;
      this.open = true;
    });
  }

  /** The user agreed. What went wrong is told to whoever asked for the save. */
  async confirm() {
    const waiting = this.#waiting;
    if (!waiting) return;
    try {
      waiting.settle(await waiting.write());
    } catch (error) {
      waiting.fail(error);
    }
    this.#waiting = null;
    this.open = false;
  }

  cancel() {
    this.open = false;
    this.#waiting?.settle(null);
    this.#waiting = null;
  }
}
