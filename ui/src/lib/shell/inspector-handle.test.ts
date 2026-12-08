// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import InspectorHandle from './InspectorHandle.svelte';

function handle(width = 420) {
  const calls = { onresize: vi.fn(), onsettle: vi.fn(), onreset: vi.fn() };
  render(InspectorHandle, { width, min: 340, max: 720, ...calls });
  const edge = screen.getByRole('separator', { name: 'Width of the inspector' });
  edge.setPointerCapture = vi.fn();
  return { edge, ...calls };
}

describe('InspectorHandle', () => {
  it('sizes from the keyboard, with Left making the inspector wider', async () => {
    const { edge, onresize, onsettle, onreset } = handle();
    expect(edge.getAttribute('aria-valuenow')).toBe('420');
    expect(edge.tabIndex).toBe(0);
    await fireEvent.keyDown(edge, { key: 'ArrowLeft' });
    await fireEvent.keyDown(edge, { key: 'ArrowRight' });
    await fireEvent.keyDown(edge, { key: 'ArrowLeft', shiftKey: true });
    expect(onresize.mock.calls).toEqual([[428], [412], [421]]);
    expect(onsettle).toHaveBeenCalledTimes(3);
    await fireEvent.keyDown(edge, { key: 'Enter' });
    expect(onreset).toHaveBeenCalledOnce();
  });

  it('follows a drag inside its bounds and keeps the width once, at the end', async () => {
    const { edge, onresize, onsettle } = handle();
    await fireEvent.pointerDown(edge, { button: 0, clientX: 1000 });
    await fireEvent.pointerMove(edge, { clientX: 900 });
    await fireEvent.pointerMove(edge, { clientX: 100 });
    await fireEvent.pointerMove(edge, { clientX: 1500 });
    expect(onresize.mock.calls).toEqual([[520], [720], [340]]);
    expect(onsettle).not.toHaveBeenCalled();
    await fireEvent(edge, new Event('lostpointercapture'));
    expect(onsettle).toHaveBeenCalledOnce();
  });

  it('keeps no width for a press that never moved, so a double click only resets', async () => {
    const { edge, onresize, onsettle, onreset } = handle();
    await fireEvent.pointerDown(edge, { button: 0, clientX: 1000 });
    await fireEvent.pointerMove(edge, { clientX: 1000 });
    await fireEvent(edge, new Event('lostpointercapture'));
    await fireEvent.dblClick(edge);
    expect(onresize).not.toHaveBeenCalled();
    expect(onsettle).not.toHaveBeenCalled();
    expect(onreset).toHaveBeenCalledOnce();
  });
});
