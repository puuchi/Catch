import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { validateResourceInput } from '../src/resource-validation.ts';

const cases = JSON.parse(
  readFileSync(new URL('./fixtures/resource-validation.json', import.meta.url), 'utf8'),
);
test('web input follows the shared Rust/TypeScript cases without probing the network', () => {
  for (const row of cases) {
    const actual = validateResourceInput('web', row.target, row.title);
    if (row.error) {
      assert.equal(actual.ok, false, row.target);
      if (!actual.ok) {
        assert.equal(actual.field, 'target');
        assert.equal(
          actual.message,
          row.error === 'empty' ? '先填写网页地址' : '网页地址格式不正确，例如 https://example.com',
        );
      }
    } else {
      assert.deepEqual(actual, { ok: true, target: row.target.trim(), title: row.expectedTitle });
    }
  }
});
test('address errors precede names, and optional names use UTF-16 length consistently', () => {
  const longName = '字'.repeat(201);
  assert.deepEqual(validateResourceInput('web', '12345', longName), {
    ok: false,
    field: 'target',
    message: '网页地址格式不正确，例如 https://example.com',
  });
  for (const title of [longName, '🌱'.repeat(101)]) {
    assert.deepEqual(validateResourceInput('web', 'https://example.com', title), {
      ok: false,
      field: 'title',
      message: '资料名称须为 1–200 个字符',
    });
  }
  assert.equal(validateResourceInput('web', 'https://example.com', '🌱'.repeat(100)).ok, true);
});
