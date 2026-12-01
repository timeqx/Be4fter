import assert from 'node:assert/strict';
import test from 'node:test';
import { greet } from './greet.mjs';

test('greets the named reader', () => {
  assert.equal(greet('Ada'), 'Hello, Ada!');
});
