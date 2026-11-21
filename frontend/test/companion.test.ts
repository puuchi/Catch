import assert from 'node:assert/strict';
import test from 'node:test';
import { companionTime, submitsNote } from '../src/companion.ts';
test('companion timers retain long hours without wrapping into days or negative time', () => {
  assert.equal(companionTime(1538000), '25:38');
  assert.equal(companionTime(3587689000), '996:34:49');
  assert.equal(companionTime(-2000), '00:00');
});
test('note Enter excludes multiline, IME candidates, composition boundary and held keys', () => {
  const enter = { key: 'Enter', shiftKey: false, isComposing: false, keyCode: 13, repeat: false };
  assert.equal(submitsNote(enter, false), true);
  assert.equal(submitsNote({ ...enter, shiftKey: true }, false), false);
  assert.equal(submitsNote({ ...enter, isComposing: true }, false), false);
  assert.equal(submitsNote({ ...enter, keyCode: 229 }, false), false);
  assert.equal(submitsNote(enter, true), false);
  assert.equal(submitsNote({ ...enter, repeat: true }, false), false);
});
