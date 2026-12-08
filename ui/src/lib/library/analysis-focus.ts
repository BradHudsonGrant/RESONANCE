/** What the user is looking at, as the core's `focus_analysis` takes it. */
export interface AnalysisFocus {
  selected: number | null;
  collection_id: number | null;
  in_view: number[];
}

/** How often the tracks in view are looked at. The table scrolls without telling anyone. */
const LOOK_INTERVAL_MS = 1000;

/**
 * Tells the core what the user is looking at while analysis runs, and again whenever it changes.
 * Returns what stops it.
 */
export function reportFocus(
  look: () => AnalysisFocus,
  send: (focus: AnalysisFocus) => Promise<unknown>,
): () => void {
  let sent = '';
  const report = () => {
    const focus = look();
    const text = JSON.stringify(focus);
    if (text === sent) return;
    sent = text;
    send(focus).catch(() => {
      // The job keeps its last order, and the next look tries again.
      if (sent === text) sent = '';
    });
  };
  report();
  const timer = setInterval(report, LOOK_INTERVAL_MS);
  return () => clearInterval(timer);
}
