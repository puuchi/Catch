import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
const require = createRequire(import.meta.url);
const vue = require('vue');
const { parse, compileScript } = require('vue/compiler-sfc');
const ts = require('typescript');
const source = ts.transpileModule(
  compileScript(
    parse(readFileSync(new URL('../src/components/Reminders.vue', import.meta.url), 'utf8'))
      .descriptor,
    { id: 'reminders-test' },
  ).content,
  { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } },
).outputText;
const settle = () => new Promise<void>((resolve) => setImmediate(resolve));
function harness() {
  const state = vue.shallowRef();
  const callbacks = new Map<string, (event: unknown) => unknown>();
  const calls: { kind: string; value?: number }[] = [];
  const cleanup: (() => void)[] = [];
  let document = { enabled: true, dateMinute: 540, pending: [], error: null, openTodoId: null };
  const host = {
    on: async (event: string, callback: (event: unknown) => unknown) => {
      callbacks.set(event, callback);
      return () => {
        callbacks.delete(event);
      };
    },
    reminderState: async () => {
      calls.push({ kind: 'load' });
      return structuredClone(document);
    },
    reminderSettings: async (_generation: number, minute: number) => {
      calls.push({ kind: 'settings', value: minute });
      document = { ...document, dateMinute: minute };
      return structuredClone(document);
    },
  };
  const exports: any = {};
  const scope = vue.effectScope();
  const component = scope.run(() => {
    new Function('require', 'exports', source)((id: string) => {
      if (id === 'vue')
        return { ...vue, onBeforeUnmount: (callback: () => void) => cleanup.push(callback) };
      if (id === '../store') return { state, generation: vue.ref(4) };
      if (id === '../bridge') return { host };
      if (id === '../deadline') return { deadlineLabel: (value: string) => value };
      return id.endsWith('.vue') ? {} : require(id);
    }, exports);
    return exports.default.setup({}, { expose: () => {}, emit: () => {} });
  });
  return {
    component,
    state,
    callbacks,
    calls,
    refresh: (minute: number) =>
      callbacks.get('catch:reminders')?.({ payload: { ...document, dateMinute: minute } }),
    stop: () => {
      for (const callback of cleanup) callback();
      scope.stop();
    },
  };
}
test('reminders load after asynchronous boot enables generation two and unsubscribe on unmount', async () => {
  const h = harness();
  assert.equal(h.callbacks.size, 0);
  assert.deepEqual(h.calls, []);
  h.state.value = { tracking: { version: 2 } };
  await settle();
  assert.deepEqual(h.calls, []);
  h.state.value = { tracking: { version: 3 } };
  await settle();
  assert.deepEqual(h.calls, [{ kind: 'load' }]);
  assert.ok(h.callbacks.has('catch:reminders'));
  assert.ok(h.callbacks.has('catch:open-reminders'));
  assert.equal(h.component.dateTime.value, '09:00');
  h.stop();
  assert.equal(h.callbacks.size, 0);
});
test('incoming reminders preserve an edited date time and save that draft rather than the last refresh', async () => {
  const h = harness();
  h.state.value = { tracking: { version: 3 } };
  await settle();
  h.component.settings.value = true;
  h.component.dateTime.value = '08:45';
  h.refresh(600);
  await settle();
  assert.equal(h.component.dateTime.value, '08:45');
  await h.component.save();
  assert.deepEqual(h.calls.at(-1), { kind: 'settings', value: 525 });
  assert.equal(h.component.settings.value, false);
  h.refresh(525);
  await settle();
  assert.equal(h.component.dateTime.value, '08:45');
  h.stop();
});
