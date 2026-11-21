import assert from 'node:assert/strict';
import test from 'node:test';
import { createEscapeRouter } from '../src/keyboard.ts';

function key(overrides: Partial<KeyboardEvent> = {}) {
  return {
    key: 'Escape',
    isComposing: false,
    keyCode: 27,
    repeat: false,
    defaultPrevented: false,
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    stopped: false,
    preventDefault() {
      this.defaultPrevented = true;
    },
    stopImmediatePropagation() {
      this.stopped = true;
    },
    ...overrides,
  };
}
test('Ctrl+F is scoped, repeats refocus the same search and never steals IME input', () => {
  const router = createEscapeRouter();
  let enabled = true,
    focuses = 0;
  const remove = router.registerFind({ active: () => enabled, focus: () => focuses++ });
  assert.equal(router.dispatch(key({ key: 'f', ctrlKey: true })), true);
  assert.equal(router.dispatch(key({ key: 'f', ctrlKey: true, repeat: true })), true);
  assert.equal(focuses, 2);
  enabled = false;
  assert.equal(router.dispatch(key({ key: 'f', ctrlKey: true })), false);
  enabled = true;
  assert.equal(router.dispatch(key({ key: 'f', ctrlKey: true, isComposing: true })), false);
  assert.equal(focuses, 2);
  remove();
  assert.equal(router.dispatch(key({ key: 'f', ctrlKey: true })), false);
});
test('one Escape closes only the most recent active layer before lower browsing layers', () => {
  const router = createEscapeRouter(),
    calls: string[] = [];
  let modal = true,
    nested = true;
  router.register({
    active: () => true,
    close: () => {
      calls.push('collapse');
    },
  });
  router.register({
    active: () => true,
    priority: 20,
    close: () => {
      calls.push('filter');
    },
  });
  router.register({
    active: () => modal,
    priority: 100,
    close: () => {
      calls.push('modal');
      modal = false;
    },
  });
  const removeNested = router.register({
    active: () => nested,
    priority: 100,
    close: () => {
      calls.push('calendar');
      nested = false;
    },
  });
  const event = key();
  assert.equal(router.dispatch(event), true);
  assert.deepEqual(calls, ['calendar']);
  assert.ok(event.defaultPrevented && event.stopped);
  removeNested();
  router.dispatch(key());
  assert.deepEqual(calls, ['calendar', 'modal']);
  router.dispatch(key());
  assert.deepEqual(calls, ['calendar', 'modal', 'filter']);
});
test('composition and its commit boundary preserve IME cancellation without application actions', () => {
  const router = createEscapeRouter();
  let closed = 0;
  router.register({
    active: () => true,
    close: () => {
      closed++;
    },
  });
  for (const overrides of [{ isComposing: true }, { keyCode: 229 }]) {
    const event = key(overrides);
    router.dispatch(event, 100);
    assert.equal(event.defaultPrevented, false);
    assert.equal(event.stopped, true);
  }
  router.composition(true, 100);
  router.dispatch(key(), 110);
  router.composition(false, 120);
  router.dispatch(key(), 199);
  assert.equal(closed, 0);
  router.dispatch(key(), 200);
  assert.equal(closed, 1);
});
test('holding Escape after closing a popup never reaches the next layer or native cancel', () => {
  const router = createEscapeRouter();
  let popup = true,
    collapsed = false;
  router.register({
    active: () => true,
    close: () => {
      collapsed = true;
    },
  });
  router.register({
    active: () => popup,
    priority: 100,
    close: () => {
      popup = false;
    },
  });
  router.dispatch(key());
  const repeat = key({ repeat: true });
  router.dispatch(repeat);
  assert.equal(collapsed, false);
  assert.ok(repeat.defaultPrevented && repeat.stopped);
  router.dispatch(key());
  assert.equal(collapsed, true);
});
test('unregistered layers do not intercept and other shortcuts remain available for current scope', () => {
  const router = createEscapeRouter();
  let calls = 0;
  const remove = router.register({
    active: () => true,
    close: () => {
      calls++;
    },
  });
  for (const event of [
    key({ key: 'f', ctrlKey: true }),
    key({ defaultPrevented: true }),
    key({ altKey: true }),
  ])
    assert.equal(router.dispatch(event), false);
  remove();
  remove();
  assert.equal(router.dispatch(key()), false);
  assert.equal(calls, 0);
});
