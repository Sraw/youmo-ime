// The timing of the crops let go (src/crops.js); test/late.mjs drives the same in a browser.
// Run: node --test web/theme-maker/test/crops.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const src = join(dirname(fileURLToPath(import.meta.url)), '..', 'src');
vm.runInThisContext(readFileSync(join(src, 'crops.js'), 'utf8'), { filename: 'crops.js' });
const settle = async () => { for (let i = 0; i < 20; i++) await null; };
const LOST = '裁切没用上，框放回了原处，再拖一下';

/** A page with one picture whose cuts end when the test says: `cuts[n].ok(file)` or `.no(error)`. */
function page(t) {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const p = {
    now: { theme: {}, src: 'p.png', bytes: { a: 1 }, cuts: {} }, cuts: [], put: [], said: [], log: [], over: [],
    tick: async (ms) => { t.mock.timers.tick(ms); await settle(); },
    crop: (rect, more = {}, ms = 0) => p.queue.add({ src: p.now.src, bytes: p.now.bytes, orientation: 'portrait', variant: null, rect, ...more }, ms, () => p.over.push(rect[2])),
  };
  p.queue = globalThis.YoumoCrops.queue({
    theme: () => p.now.theme,
    picture: () => (p.now.src ? { src: p.now.src, cuts: p.now.cuts } : null),
    bytes: (name) => (name === p.now.src ? p.now.bytes : undefined),
    cut: (bytes, rect) => new Promise((ok, no) => p.cuts.push({ bytes, rect, ok, no })),
    put: (c, made) => { p.put.push([c.orientation, made]); p.now.cuts = { ...p.now.cuts, [c.orientation]: { rect: c.rect } }; },
    edited: () => p.log.push('edited'),
    keep: () => p.log.push('keep'),
    keepNow: () => p.log.push('keepNow ' + p.queue.uncut().length),
    undrawn: () => p.log.push('undrawn'),
    toast: (words) => p.said.push(words),
    untoast: (words) => p.said.push('off ' + words),
  });
  return p;
}

test('a crop asked while one runs waits its turn; both are put in, in the order let go', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  assert.deepEqual(p.log, ['edited', 'keepNow 1'], 'in the draft before it is cut');
  await settle();
  p.crop([0, 0, 20, 5], { orientation: 'landscape' });
  await settle();
  assert.equal(p.cuts.length, 1, 'one decode at a time');
  assert.equal(p.queue.uncut().length, 2);
  p.cuts[0].ok('A');
  await settle();
  assert.deepEqual([p.cuts.length, p.put], [2, [['portrait', 'A']]]);
  p.cuts[1].ok('B');
  await settle();
  assert.deepEqual([p.put, p.over, p.queue.waiting()], [[['portrait', 'A'], ['landscape', 'B']], [10, 20], false]);
});

test('three crops let go: put in in that order', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  await settle();
  p.crop([0, 0, 20, 5], { orientation: 'landscape' });
  p.crop([0, 0, 30, 5], { variant: 'dark' });
  for (let i = 0; i < 3; i++) {
    p.cuts[i].ok('ABC'[i]);
    await settle();
  }
  assert.deepEqual([p.put, p.over], [[['portrait', 'A'], ['landscape', 'B'], ['portrait', 'C']], [10, 20, 30]]);
});

test('a crop waited for and cut soon: 「正在裁切…」 is not said, then or later', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  const done = p.queue.done();
  await p.tick(200);
  p.cuts[0].ok('A');
  assert.equal(await done, true);
  await p.tick(1000);
  assert.deepEqual(p.said, ['off 正在裁切…']);
});

test('a crop let go again while it runs: the first is dropped, the second put in', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  await settle();
  p.crop([0, 0, 12, 5]);
  assert.deepEqual(p.queue.uncut().map((c) => c.rect[2]), [12]);
  p.cuts[0].ok('old');
  await settle();
  assert.deepEqual([p.put, p.over], [[], []]);
  p.cuts[1].ok('new');
  await settle();
  assert.deepEqual([p.put, p.over, p.said], [[['portrait', 'new']], [12], []]);
});

test('a crop let go back where the theme has it: nothing is cut, and the draft is written without the one before', async (t) => {
  const p = page(t);
  p.now.cuts = { portrait: { rect: [0, 0, 10, 5] } };
  p.crop([0, 0, 10.4, 5]);
  assert.deepEqual([p.log, p.queue.waiting()], [['keep'], false]);
  p.crop([0, 0, 30, 5]);
  await settle();
  p.log.length = 0;
  p.crop([0, 0, 10, 5]);
  assert.deepEqual([p.log, p.queue.waiting()], [['edited', 'keep'], false]);
  p.cuts[0].ok('late');
  await settle();
  assert.deepEqual(p.put, []);
});

test('a crop in the pause after a key: cut once, when no other key follows, or at once where it is waited for', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5], {}, 400);
  await p.tick(300);
  p.crop([0, 0, 11, 5], {}, 400);
  await p.tick(300);
  assert.equal(p.cuts.length, 0);
  await p.tick(100);
  assert.deepEqual(p.cuts.map((c) => c.rect[2]), [11]);
  p.cuts[0].ok('A');
  await settle();
  p.crop([0, 0, 12, 5], {}, 400);
  const done = p.queue.done();
  await settle();
  assert.equal(p.cuts.length, 2);
  p.cuts[1].ok('B');
  assert.equal(await done, true);
  await p.tick(400);
  assert.equal(p.cuts.length, 2);
});

test('a crop that fails: said, the box put back, the one waiting told; the next crop is cut', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  const done = p.queue.done();
  await p.tick(299);
  assert.deepEqual(p.said, []);
  await p.tick(1);
  assert.deepEqual(p.said, ['正在裁切…']);
  p.cuts[0].no(new Error('broken'));
  assert.equal(await done, false);
  assert.deepEqual([p.said, p.log.at(-1), p.over, p.put], [['正在裁切…', LOST, 'off 正在裁切…'], 'undrawn', [10], []]);
  p.crop([0, 0, 12, 5]);
  const next = p.queue.done();
  await settle();
  p.cuts[1].ok('B');
  assert.equal(await next, true);
});

test('a crop that never ends is given up after 15 s', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  await settle();
  await p.tick(14999);
  assert.deepEqual([p.said, p.queue.waiting()], [[], true]);
  await p.tick(1);
  assert.deepEqual([p.said, p.queue.waiting()], [[LOST], false]);
});

test('the theme changed midway: the crop is not put in, nothing is said, and what waits does not wait for it', async (t) => {
  const p = page(t);
  p.crop([0, 0, 10, 5]);
  await settle();
  p.now = { ...p.now, theme: {} };
  assert.equal(p.queue.uncut().length, 0);
  assert.equal(await p.queue.done(), true);
  await settle();
  assert.deepEqual([p.over, p.queue.waiting()], [[10], false]);
  p.crop([0, 0, 12, 5]);
  await settle();
  p.cuts[0].ok('old');
  p.cuts[1].ok('new');
  await settle();
  assert.deepEqual([p.put, p.said], [[['portrait', 'new']], []]);
});

test('the theme or its picture changed while a crop runs and nothing waits: dropped as it ends', async (t) => {
  for (const change of [{ theme: {} }, { bytes: {} }, { src: 'q.png' }, { src: null }]) {
    const p = page(t);
    p.crop([0, 0, 10, 5]);
    await settle();
    p.now = { ...p.now, ...change };
    p.cuts[0].ok('A');
    await settle();
    assert.deepEqual([p.put, p.said, p.over, p.queue.waiting()], [[], [], [10], false], Object.keys(change)[0]);
    t.mock.timers.reset();
  }
});

test('a restored draft\'s crops: cut without writing the draft first, those of another picture passed over, a failure said as last time\'s', async (t) => {
  const p = page(t);
  const kept = { src: 'p.png', orientation: 'portrait', variant: 'dark', rect: [0, 0, 10, 5] };
  p.queue.again([kept, { ...kept, src: 'gone.png', orientation: 'landscape' }]);
  assert.deepEqual([p.log, p.queue.uncut()], [[], [kept]]);
  await settle();
  p.cuts[0].no(new Error('broken'));
  await settle();
  assert.deepEqual([p.said, p.cuts.length], [['上次的裁切没用上，再拖一下'], 1]);
});
