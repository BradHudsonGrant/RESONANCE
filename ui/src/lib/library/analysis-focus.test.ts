import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import { type AnalysisFocus, reportFocus } from './analysis-focus';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

it('sends the focus at once, again only when it changes, and tries again after a failure', async () => {
  let focus: AnalysisFocus = { selected: 1, collection_id: null, in_view: [1, 2] };
  const send = vi.fn<(focus: AnalysisFocus) => Promise<unknown>>().mockResolvedValue(null);
  const stop = reportFocus(() => focus, send);
  expect(send).toHaveBeenCalledExactlyOnceWith(focus);

  await vi.advanceTimersByTimeAsync(3000);
  expect(send).toHaveBeenCalledOnce();

  send.mockRejectedValueOnce(new Error('The core did not answer.'));
  focus = { ...focus, in_view: [3, 4] };
  await vi.advanceTimersByTimeAsync(1000);
  expect(send).toHaveBeenCalledTimes(2);
  await vi.advanceTimersByTimeAsync(1000);
  expect(send).toHaveBeenCalledTimes(3);
  expect(send).toHaveBeenLastCalledWith(focus);

  stop();
  focus = { ...focus, selected: 4 };
  await vi.advanceTimersByTimeAsync(3000);
  expect(send).toHaveBeenCalledTimes(3);
});
