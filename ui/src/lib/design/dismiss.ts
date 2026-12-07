export type DismissReason = 'outside' | 'escape';

interface DismissOptions {
  close: (reason: DismissReason) => void;
  /** The control that toggles the surface. Its own click closes it, so a press there is left alone. */
  opener?: () => Element | null | undefined;
}

/** Open surfaces, oldest first. Only the newest answers, so one press closes one layer. */
const open: Element[] = [];

function isOutside(event: MouseEvent, surface: Element, opener: Element | null | undefined) {
  const target = event.target;
  if (!(target instanceof Node)) return false;
  if (opener?.contains(target)) return false;
  if (!surface.contains(target)) return true;
  // A press on a modal dialog's backdrop is reported on the dialog itself.
  if (target !== surface || !(surface instanceof HTMLDialogElement)) return false;
  const box = surface.getBoundingClientRect();
  return (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  );
}

/**
 * Asks an open popover, menu or sheet to close on a press outside it or on Escape. Returns the
 * function that stops watching.
 *
 * A dialog waits for the click, and only counts one that began outside, so selecting text and
 * letting go past its edge keeps it open. A popover closes on the press, and the press still
 * reaches what is under it.
 */
export function dismissable(surface: Element, { close, opener }: DismissOptions): () => void {
  const modal = surface instanceof HTMLDialogElement;
  let pressedOutside = false;
  const isNewest = () => open.at(-1) === surface;

  function onpointerdown(event: PointerEvent) {
    pressedOutside = isNewest() && isOutside(event, surface, opener?.());
    if (modal || !pressedOutside) return;
    close('outside');
    // The press moves focus after this handler. If it lands on nothing, focus goes back to where
    // closing put it.
    const returned = document.activeElement;
    setTimeout(() => {
      if (document.activeElement === document.body && returned instanceof HTMLElement) {
        returned.focus();
      }
    });
  }

  function onclick(event: MouseEvent) {
    const began = pressedOutside;
    pressedOutside = false;
    if (modal && began && isOutside(event, surface, null)) close('outside');
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented || !isNewest()) return;
    event.preventDefault();
    event.stopPropagation();
    close('escape');
  }

  open.push(surface);
  window.addEventListener('pointerdown', onpointerdown, true);
  window.addEventListener('click', onclick, true);
  // A field inside a dialog may use Escape first. A popover takes it before the page under it does.
  window.addEventListener('keydown', onkeydown, !modal);
  return () => {
    open.splice(open.indexOf(surface), 1);
    window.removeEventListener('pointerdown', onpointerdown, true);
    window.removeEventListener('click', onclick, true);
    window.removeEventListener('keydown', onkeydown, !modal);
  };
}
