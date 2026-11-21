type EscapeEvent = Pick<
  KeyboardEvent,
  | 'key'
  | 'isComposing'
  | 'keyCode'
  | 'repeat'
  | 'defaultPrevented'
  | 'ctrlKey'
  | 'altKey'
  | 'metaKey'
> & { preventDefault(): void; stopImmediatePropagation(): void };
type Layer = {
  active(): boolean;
  close(): void;
  priority?: number;
  root?: () => HTMLElement | undefined;
  modal?: boolean;
};

export function createEscapeRouter() {
  const layers: Layer[] = [];
  const findLayers: { active(): boolean; focus(): void }[] = [];
  let composing = false;
  let compositionEnded = -Infinity;
  return {
    registerFind(layer: { active(): boolean; focus(): void }) {
      findLayers.push(layer);
      return () => {
        const index = findLayers.indexOf(layer);
        if (index >= 0) findLayers.splice(index, 1);
      };
    },
    register(layer: Layer) {
      layers.push(layer);
      return () => {
        const index = layers.indexOf(layer);
        if (index >= 0) layers.splice(index, 1);
      };
    },
    composition(active: boolean, now = performance.now()) {
      composing = active;
      if (!active) compositionEnded = now;
    },
    modal() {
      return layers
        .slice()
        .reverse()
        .find((layer) => layer.modal && layer.active())
        ?.root?.();
    },
    dispatch(event: EscapeEvent, now = performance.now()) {
      if (
        event.key.toLowerCase() === 'f' &&
        event.ctrlKey &&
        !event.altKey &&
        !event.metaKey &&
        !event.defaultPrevented
      ) {
        if (event.isComposing || event.keyCode === 229 || composing || now - compositionEnded < 80)
          return false;
        const layer = findLayers
          .slice()
          .reverse()
          .find((layer) => layer.active());
        if (!layer) return false;
        event.preventDefault();
        event.stopImmediatePropagation();
        layer.focus();
        return true;
      }
      if (
        event.key !== 'Escape' ||
        event.defaultPrevented ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey
      )
        return false;
      // Let the IME cancel its candidate list, but keep application handlers out.
      if (event.isComposing || event.keyCode === 229 || composing || now - compositionEnded < 80) {
        event.stopImmediatePropagation();
        return true;
      }
      if (event.repeat) {
        event.preventDefault();
        event.stopImmediatePropagation();
        return true;
      }
      const layer = layers
        .map((value, order) => ({ value, order }))
        .sort((a, b) => (b.value.priority || 0) - (a.value.priority || 0) || b.order - a.order)
        .find(({ value }) => value.active())?.value;
      if (!layer) return false;
      event.preventDefault();
      event.stopImmediatePropagation();
      layer.close();
      return true;
    },
  };
}
export const escapeRouter = createEscapeRouter();
let pointerEntry: HTMLElement | undefined;

export function installKeyboardRouter() {
  const key = (event: KeyboardEvent) => {
    pointerEntry = undefined;
    escapeRouter.dispatch(event);
  };
  const pointer = (event: PointerEvent) => {
    pointerEntry =
      (event.target as Element | null)?.closest<HTMLElement>('button,[role="button"]') || undefined;
  };
  const start = () => escapeRouter.composition(true);
  const end = () => escapeRouter.composition(false);
  document.addEventListener('keydown', key, true);
  document.addEventListener('pointerdown', pointer, true);
  document.addEventListener('compositionstart', start, true);
  document.addEventListener('compositionend', end, true);
  window.addEventListener('blur', end);
  return () => {
    document.removeEventListener('keydown', key, true);
    document.removeEventListener('pointerdown', pointer, true);
    document.removeEventListener('compositionstart', start, true);
    document.removeEventListener('compositionend', end, true);
    window.removeEventListener('blur', end);
  };
}

const focusable = 'button,input,textarea,select,a[href],[tabindex]';
export function visibleFocusTarget(
  element: HTMLElement | null | undefined,
): element is HTMLElement {
  if (
    !element?.isConnected ||
    !element.matches(focusable) ||
    element.matches(':disabled,[aria-disabled="true"]') ||
    element.closest('[inert],[hidden],[aria-hidden="true"],dialog:not([open])')
  )
    return false;
  const style = getComputedStyle(element),
    rect = element.getBoundingClientRect();
  if (
    style.visibility === 'hidden' ||
    style.opacity === '0' ||
    style.display === 'none' ||
    !element.getClientRects().length ||
    rect.bottom <= 0 ||
    rect.right <= 0 ||
    rect.top >= innerHeight ||
    rect.left >= innerWidth
  )
    return false;
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    const bounds = parent.getBoundingClientRect(),
      overflow = getComputedStyle(parent);
    if (
      /(auto|scroll|hidden|clip)/.test(overflow.overflowY) &&
      (rect.bottom <= bounds.top || rect.top >= bounds.bottom)
    )
      return false;
    if (
      /(auto|scroll|hidden|clip)/.test(overflow.overflowX) &&
      (rect.right <= bounds.left || rect.left >= bounds.right)
    )
      return false;
  }
  return true;
}
function firstTarget(scope: HTMLElement | null | undefined) {
  return Array.from(scope?.querySelectorAll<HTMLElement>(focusable) || []).find(
    (element) => element.tabIndex >= 0 && visibleFocusTarget(element),
  );
}
const origins = new Map<HTMLElement, HTMLElement | undefined>();
export function captureFocus(origin?: HTMLElement | null) {
  // Some action buttons prevent pointer focus so an editor's blur cannot race them.
  if (origin === undefined)
    origin = pointerEntry?.isConnected
      ? pointerEntry
      : (document.activeElement as HTMLElement | null);
  // A menu item may open a dialog and disappear in the same render.
  for (const [root, entry] of origins)
    if (origin && root.contains(origin)) origin = entry || origin;
  const entry = origin || undefined;
  const local = entry?.closest<HTMLElement>(
    '.todo-item,.effort-entry,.current-card,.settings-panel,.module-page,dialog[open]',
  );
  const page = entry?.closest<HTMLElement>('.module-page');
  const selectedPage = document.querySelector('.module-tabs .selected');
  return () => {
    const modal = escapeRouter.modal();
    const active = document.activeElement as HTMLElement | null;
    if (
      modal &&
      active &&
      modal.contains(active) &&
      visibleFocusTarget(active) &&
      (!entry || !modal.contains(entry))
    )
      return;
    const samePage = selectedPage === document.querySelector('.module-tabs .selected');
    const target = [
      samePage ? entry : undefined,
      samePage ? firstTarget(local) : undefined,
      firstTarget(modal),
      samePage ? firstTarget(page) : undefined,
      firstTarget(document.querySelector<HTMLElement>('.app-content')),
      document.querySelector<HTMLElement>('.module-tabs .selected'),
    ].find((element) => visibleFocusTarget(element) && (!modal || modal.contains(element)));
    target?.focus({ preventScroll: true });
  };
}
export function rememberFocus(root: HTMLElement, origin?: HTMLElement) {
  origins.set(root, origin || (document.activeElement as HTMLElement | undefined));
  return () => origins.delete(root);
}
export function afterClose(restore: () => void) {
  queueMicrotask(() => requestAnimationFrame(restore));
}
export function editingElement(element: Element | null) {
  return !!element?.matches('input,textarea,select,[contenteditable="true"]');
}
