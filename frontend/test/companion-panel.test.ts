import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import * as search from '../src/search.ts';
const require = createRequire(import.meta.url);
const vue = require('vue');
const { parse, compileScript } = require('vue/compiler-sfc');
const ts = require('typescript');
const source = ts.transpileModule(
  compileScript(
    parse(readFileSync(new URL('../src/components/CompanionPanel.vue', import.meta.url), 'utf8'))
      .descriptor,
    { id: 'companion-panel-test' },
  ).content,
  { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } },
).outputText;
function harness() {
  let waiting: Promise<void> | undefined;
  let lostReply = false;
  const calls: Record<string, any>[] = [];
  const quotes = new Map<string, string>();
  const ui = vue.reactive({ companionPanel: 'inbox', collection: undefined });
  const module = {
    companionData: vue.ref(),
    companionDraft: vue.ref(''),
    companionError: vue.ref(''),
    changeCompanion: async (command: Record<string, any>) => {
      calls.push(command);
      if (waiting) await waiting;
      if (command.type === 'put-quote') quotes.set(command.id, command.text);
      if (lostReply) {
        lostReply = false;
        throw Error('Synthetic lost reply');
      }
    },
  };
  const exports: any = {};
  const scope = vue.effectScope();
  const component = scope.run(() => {
    new Function('require', 'exports', source)((id: string) => {
      if (id === 'vue') return { ...vue, onBeforeUnmount: () => {} };
      if (id === '../store') return { ui, state: vue.shallowRef(), generation: vue.ref(3) };
      if (id === '../bridge') return { host: {} };
      if (id === '../companion-state') return module;
      if (id === '../companion') return { submitsNote: () => false };
      if (id === '../keyboard')
        return {
          editingElement: () => false,
          escapeRouter: { registerFind: () => () => {}, register: () => () => {} },
        };
      if (id === '../search') return search;
      return id.endsWith('.vue') ? {} : require(id);
    }, exports);
    return exports.default.setup({}, { expose: () => {}, emit: () => {} });
  });
  return {
    component,
    calls,
    quotes,
    ui,
    stop: () => scope.stop(),
    wait: (promise: Promise<void>) => {
      waiting = promise;
    },
    loseReply: () => {
      lostReply = true;
    },
  };
}
test('record edits made while a save is pending remain open with the newer input', async () => {
  const h = harness(),
    c = h.component;
  let release!: () => void;
  h.wait(
    new Promise<void>((resolve) => {
      release = resolve;
    }),
  );
  c.editRecord('original', 'A');
  const saving = c.saveRecord();
  c.recordText.value = 'B typed during save';
  release();
  await saving;
  assert.equal(h.calls[0].text, 'A');
  assert.equal(c.editingId.value, 'original');
  assert.equal(c.recordText.value, 'B typed during save');
  await c.saveRecord();
  assert.equal(h.calls[1].text, 'B typed during save');
  assert.equal(c.editingId.value, undefined);
  h.stop();
});
test('quote edits made during a save survive and a lost new-quote reply retries its original identity', async () => {
  const h = harness(),
    c = h.component;
  let release!: () => void;
  h.wait(
    new Promise<void>((resolve) => {
      release = resolve;
    }),
  );
  c.quoteText.value = 'A';
  const saving = c.saveQuote();
  const id = c.quoteId.value;
  c.quoteText.value = 'B typed during save';
  release();
  await saving;
  assert.equal(c.quoteId.value, id);
  assert.equal(c.quoteText.value, 'B typed during save');
  h.loseReply();
  await c.saveQuote();
  assert.equal(c.quoteId.value, id);
  assert.equal(c.quoteText.value, 'B typed during save');
  await c.saveQuote();
  assert.deepEqual(
    h.calls.map((command) => command.id),
    [id, id, id],
  );
  assert.equal(h.quotes.size, 1);
  assert.equal(h.quotes.get(id), 'B typed during save');
  assert.equal(c.quoteText.value, '');
  h.stop();
});
