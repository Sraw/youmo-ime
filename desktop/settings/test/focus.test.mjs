// The focus found again on a page made anew.
import assert from 'node:assert/strict';
import test from 'node:test';
import { placeOf, placed } from '../ui/focus.js';

const page = (...ids) => ids.map((id) => ({ dataset: { id } }));

test('the focus comes back to the same part', () => {
  const before = page('new', 'edit a', 'delete a', 'edit a', 'delete a');
  const after = page('search', 'new', 'edit a', 'delete a', 'edit a', 'delete a');
  assert.equal(placed(after, placeOf(before, before[3])), after[4], 'the second of two alike');
  assert.equal(placed(after, placeOf(before, before[0])), after[1]);
});

test('a row deleted leaves the focus where it was', () => {
  const before = page('new', 'delete a', 'delete b', 'delete c');
  const after = page('new', 'delete a', 'delete c');
  assert.equal(placed(after, placeOf(before, before[2])), after[2]);
  assert.equal(placed(page('new', 'delete a', 'delete b'), placeOf(before, before[3])).dataset.id, 'delete b', 'the last');
});

test('a part with no name goes by its place, and none is none', () => {
  const before = page(undefined, undefined);
  const after = page(undefined, undefined);
  assert.equal(placed(after, placeOf(before, before[1])), after[1]);
  assert.equal(placeOf(before, {}), null);
  assert.equal(placed(after, null), undefined);
  assert.equal(placed([], { at: 0, id: 'x', nth: 0 }), undefined);
});
