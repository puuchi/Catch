import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import type { CompanionDocument } from '../src/companion-state.ts';
const require = createRequire(import.meta.url);
const ts = require('typescript');
const source = ts.transpileModule(
  readFileSync(new URL('../src/companion-state.ts', import.meta.url), 'utf8'),
  {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  },
).outputText;
function harness() {
  let document: CompanionDocument = {
    version: 1,
    revision: 0,
    variant: 'plant',
    draft: '',
    records: [],
    quotesEnabled: false,
    quotes: [],
    breakSettings: { enabled: false, afterMinutes: 50, durationMinutes: 5 },
    breakState: null,
  };
  let failure: 'before' | 'after' | undefined;
  const calls: Record<string, unknown>[] = [];
  const host = {
    companionLoad: async () => structuredClone(document),
    companionSave: async (
      _generation: number,
      revision: number,
      command: Record<string, unknown>,
    ) => {
      calls.push(command);
      if (failure === 'before') throw Error('write failed');
      assert.equal(revision, document.revision);
      document = structuredClone(document);
      document.revision++;
      if (command.type === 'set-draft') document.draft = String(command.text);
      if (command.type === 'save-note') {
        if (!document.records.some((row) => row.id === command.id))
          document.records.push({
            id: String(command.id),
            text: String(command.text),
            createdAt: 1,
            updatedAt: 1,
            deletedAt: null,
            todoId: null,
          });
        if (document.draft === command.text) document.draft = '';
      }
      if (failure === 'after' && command.type === 'save-note') {
        failure = undefined;
        throw Error('reply lost');
      }
      return structuredClone(document);
    },
  };
  const exports: any = {};
  new Function('require', 'exports', source)(
    (id: string) => (id === './bridge' ? { host } : require(id)),
    exports,
  );
  return {
    controller: exports,
    calls,
    data: () => document,
    fail: (value?: 'before' | 'after') => {
      failure = value;
    },
  };
}
test('companion unsaved draft survives external refresh and is flushed before collection', async () => {
  const h = harness(),
    c = h.controller;
  await c.loadCompanion(1);
  c.editCompanionDraft('  keep context\nsecond line  ');
  c.acceptCompanion({ ...h.data(), draft: 'external' });
  assert.equal(c.companionDraft.value, '  keep context\nsecond line  ');
  await c.collectCompanionDraft();
  assert.deepEqual(
    h.calls.map((call) => call.type),
    ['set-draft', 'save-note'],
  );
  assert.equal(h.data().records[0].text, '  keep context\nsecond line  ');
  assert.equal(c.companionDraft.value, '');
});
test('failed draft persistence keeps text and blocks collection until explicit retry', async () => {
  const h = harness(),
    c = h.controller;
  await c.loadCompanion(1);
  c.editCompanionDraft('safe draft');
  h.fail('before');
  await assert.rejects(c.collectCompanionDraft(), /write failed/);
  assert.equal(c.companionDraft.value, 'safe draft');
  assert.equal(h.data().records.length, 0);
  h.fail();
  await c.collectCompanionDraft();
  assert.equal(h.data().records.length, 1);
});
test('lost save reply confirms the same record identity instead of duplicating a note', async () => {
  const h = harness(),
    c = h.controller;
  await c.loadCompanion(1);
  c.editCompanionDraft('note');
  h.fail('after');
  await c.collectCompanionDraft();
  assert.equal(h.data().records.length, 1);
  assert.equal(c.companionDraft.value, '');
  c.editCompanionDraft('note');
  await c.collectCompanionDraft();
  assert.equal(h.data().records.length, 2);
  assert.notEqual(h.data().records[0].id, h.data().records[1].id);
});
