import { convertFileSrc, isTauri } from '@tauri-apps/api/core';

import { readOverviews, readWaveform, type WaveformFrame } from '../mix/frames';

/**
 * Where the page loads the waveform overviews of some tracks: the desktop's `waveforms` scheme,
 * or the dev server's pass-through to the core. Overviews never travel inside track pages.
 */
export function overviewsUrl(trackIds: readonly number[]): string {
  const query = `?tracks=${trackIds.join(',')}`;
  return isTauri() ? `${convertFileSrc('', 'waveforms')}${query}` : `/waveforms${query}`;
}

/** The overviews of `trackIds`, in the same order, null for a track without one yet. */
export async function fetchOverviews(trackIds: readonly number[]): Promise<(Uint8Array | null)[]> {
  const response = await fetch(overviewsUrl(trackIds));
  if (!response.ok) throw new Error(`Waveforms did not load (${response.status}).`);
  return readOverviews(await response.arrayBuffer());
}

/** The track's file is not where the library last saw it. Relink is the way out. */
export class MissingFileError extends Error {}

/**
 * One track's whole waveform, for the grid editor to zoom into. A failure carries the core's
 * reason when it gave one.
 */
export async function fetchTrackWaveform(trackId: number): Promise<WaveformFrame> {
  const query = `?track=${trackId}`;
  const url = isTauri() ? `${convertFileSrc('', 'waveforms')}${query}` : `/waveforms${query}`;
  let response: Response;
  try {
    response = await fetch(url);
  } catch {
    throw new Error('The waveform did not load because the core did not answer.');
  }
  if (!response.ok) {
    const reason = (await response.text().catch(() => '')).trim();
    const told = reason || `The waveform did not load (${response.status}).`;
    throw response.status === 404 ? new MissingFileError(told) : new Error(told);
  }
  return readWaveform(await response.arrayBuffer());
}
