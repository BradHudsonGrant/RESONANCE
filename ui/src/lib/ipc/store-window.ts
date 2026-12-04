import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** Opens a store's search page: in its own window in the desktop app, in a new tab in a browser. */
export async function openStoreSearch(url: string): Promise<void> {
  if (isTauri()) {
    await invoke('open_store_search', { url });
    return;
  }
  window.open(url, '_blank', 'noopener,noreferrer');
}

/**
 * Release pages the desktop store window shows as the user clicks through. A browser tab is
 * out of reach, so there the user copies the address instead.
 */
export function onStorePage(listener: (url: string) => void): () => void {
  if (!isTauri()) return () => {};
  let active = true;
  let unlisten: (() => void) | undefined;
  void listen<string>('resonance://store-page', (event) => {
    if (active) listener(event.payload);
  }).then((stop) => {
    if (active) unlisten = stop;
    else stop();
  });
  return () => {
    active = false;
    unlisten?.();
  };
}

/** The first web address in pasted or dropped text. The core decides whether it is a release. */
export function linkIn(text: string): string | null {
  return text.split(/\s+/).find((word) => /^https?:\/\/\S/i.test(word)) ?? null;
}
