// The page's painter and text measurer (src/engine/canvas.js): what it draws of the ops engine.test.mjs does not compare
// with the app's ScenePainter, on a context that writes each call down. Needs no engine built.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = readFileSync(new URL('../src/engine/canvas.js', import.meta.url), 'utf8');
const { CanvasPainter, CanvasMeasurer, nineSliceCut, fitted } = new Function(source + '\nreturn { CanvasPainter, CanvasMeasurer, nineSliceCut, fitted };')();

globalThis.Path2D = class { constructor(d) { this.d = d; } toString() { return 'PATH ' + this.d; } };

/** A 2D context that writes down each call and property set; a canvas made of its document writes `layer.` calls on the same list. */
function recorder(spacing = true) {
  const calls = [];
  const str = (a) => (typeof a === 'number' ? String(Math.round(a * 1000) / 1000 + 0) : String(a));
  const gradient = { addColorStop: (at, c) => calls.push('stop(' + str(at) + ',' + c + ')'), toString: () => 'GRADIENT' };
  function make(prefix, canvas) {
    const target = {
      calls, canvas,
      getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0, toString: () => 'M' }),
      measureText: (t) => { calls.push(prefix + 'measureText(' + t + ')'); return { width: 10 * t.length }; },
    };
    if (spacing) target.letterSpacing = '0px';
    return new Proxy(target, {
      get: (t, k) => (k in t ? t[k] : (...args) => {
        calls.push(prefix + String(k) + '(' + args.map(str).join(',') + ')');
        return k === 'createLinearGradient' ? gradient : undefined;
      }),
      set: (t, k, v) => { calls.push(prefix + String(k) + '=' + str(v)); return true; },
    });
  }
  return make('', { width: 400, height: 300, ownerDocument: { createElement: () => {
    const layer = { width: 0, height: 0, toString: () => 'LAYER' };
    const ctx = make('layer.', layer);
    layer.getContext = () => ctx;
    return layer;
  } } });
}

const argb = (a, r, g, b) => a << 24 | r << 16 | g << 8 | b;
const RED = argb(255, 255, 0, 0);
const HALF = argb(128, 0, 0, 255);
const BLUE = 'rgba(0,0,255,' + 128 / 255 + ')';
const NONE = [0, 0, 0, 0];
const rect = (...box) => ({ rect: box, radii: NONE });
const BOX = rect(10, 20, 110, 70);
const textOp = (more) => ({ op: 'text', text: 'ab', x: 10, baseline: 50, font: 'system', weight: 400, size: 20, color: RED, scaleX: 1, rotation: 0, letterSpacing: 0, stroke: null, shadow: null, ...more });
const iconOp = (more) => ({ op: 'icon', name: 'x', box: [0, 0, 24, 24], tint: RED, rotation: 0, raster: false, tintMask: false, ...more });

function drawn(op, { images = {}, icons = {}, picture = null, pictures = [] } = {}, ctx = recorder()) {
  const assets = {
    family: () => 'sans-serif', image: (f) => images[f], icon: (n) => icons[n],
    picture: (blur, brightness) => { pictures.push(blur + ' ' + brightness); return picture; },
  };
  new CanvasPainter(ctx, assets, 2, 400, 300).draw([op]);
  return ctx.calls;
}
const starting = (calls, ...names) => calls.filter((c) => names.some((n) => c.startsWith(n)));
const SHAPE = ['beginPath()', 'rect(10,20,100,50)'];

test('a context without a canvas fails at once', () => {
  assert.throws(() => new CanvasPainter({}, {}, 2, 400, 300), /canvas/);
});

test('a nine-slice with no image is its fallback colour or nothing; with one, its nine pieces of whole source pixels clipped to its shape', () => {
  const op = { op: 'nine-slice', shape: BOX, file: 'key.png', insets: [30, 30, 30, 30], pxPerDp: 3, fallback: RED };
  assert.deepEqual(drawn(op), [...SHAPE, 'fillStyle=rgba(255,0,0,1)', 'fill()']);
  assert.deepEqual(drawn({ ...op, fallback: null }), []);
  const images = { 'key.png': { image: 'IMG', width: 90, height: 90 } };
  const calls = drawn(op, { images });
  assert.deepEqual(calls.slice(0, 4), ['save()', ...SHAPE, 'clip()']);
  assert.equal(calls.at(-1), 'restore()');
  const pieces = starting(calls, 'drawImage');
  assert.equal(pieces.length, 9);
  assert.deepEqual([pieces[0], pieces[4], pieces[8]], ['drawImage(IMG,0,0,30,30,10,20,20,20)', 'drawImage(IMG,30,30,30,30,30,40,60,10)', 'drawImage(IMG,60,60,30,30,90,50,20,20)']);
  assert.deepEqual(starting(drawn({ ...op, insets: NONE, pxPerDp: 1 }, { images }), 'drawImage'), ['drawImage(IMG,0,0,90,90,10,20,100,50)']);
});

test('a nine-slice is cut as the app cuts it', () => {
  const nine = nineSliceCut(90, 90, [30, 30, 30, 30], 3, [0, 0, 200, 100], 2);
  assert.equal(nine.length, 9);
  assert.deepEqual(nine[0], { src: [0, 0, 30, 30], dst: [0, 0, 20, 20] });
  assert.deepEqual(nine[4], { src: [30, 30, 60, 60], dst: [20, 20, 180, 80] });
  assert.deepEqual(nine[8], { src: [60, 60, 90, 90], dst: [180, 80, 200, 100] });
  const tight = nineSliceCut(100, 10, [20, 0, 60, 0], 1, [0, 0, 40, 10], 1);
  assert.deepEqual(tight, [{ src: [0, 0, 20, 10], dst: [0, 0, 10, 10] }, { src: [40, 0, 100, 10], dst: [10, 0, 40, 10] }]);
  const past = nineSliceCut(10, 10, [8, 8, 8, 8], 1, [0, 0, 100, 100], 1);
  assert.ok(past.length > 0 && past.every(({ src }) => src[0] >= 0 && src[1] >= 0 && src[2] <= 10 && src[3] <= 10), JSON.stringify(past));
  assert.deepEqual(nineSliceCut(10, 10, NONE, 2, [1, 2, 3, 4], 1), [{ src: [0, 0, 10, 10], dst: [1, 2, 3, 4] }]);
});

test("a nine-slice's inner edges are whole pixels as the app's, and a side with no inset keeps its edge", () => {
  // the same case ThemeMakerRulesTest pins for the app's NineSliceLayout
  const cut = nineSliceCut(40, 40, [0, 8, 12, 0], 2, [3.5, 7.25, 96.5, 60.75], 2.6);
  assert.deepEqual(cut.map((p) => p.dst), [[3.5, 7.25, 81, 18], [81, 7.25, 96.5, 18], [3.5, 18, 81, 60.75], [81, 18, 96.5, 60.75]]);
  const tie = nineSliceCut(20, 20, [4, 4, 4, 4], 2, [0.5, 1.5, 20.5, 10.5], 1);
  assert.deepEqual(tie.slice(0, 3).map((p) => p.dst[0]), [0.5, 2, 18]);
  assert.deepEqual([tie[0], tie[3], tie[6]].map((p) => p.dst[1]), [1.5, 4, 8]);
});

test("the picture is the scene's size clipped to the shape, its colour over", () => {
  const op = { op: 'picture', shape: BOX, blurDp: 10.4, brightness: 80, over: HALF };
  const over = [...SHAPE, 'fillStyle=' + BLUE, 'fill()'];
  const pictures = [];
  assert.deepEqual(drawn(op, { picture: 'PIC', pictures }), ['save()', ...SHAPE, 'clip()', 'drawImage(PIC,0,0,400,300)', 'restore()', ...over]);
  assert.deepEqual(drawn({ ...op, blurDp: null, brightness: null }, { pictures }), over);
  assert.deepEqual(pictures, ['10 80', 'null null']);
  assert.deepEqual(drawn({ ...op, over: null }), []);
});

test("a gradient runs as CSS's angles", () => {
  const gradient = (angle, stops = [[RED, 0]]) => drawn({ op: 'gradient', shape: BOX, angle, stops });
  const across = gradient(90, [[RED, 0], [HALF, 1.5]]);
  assert.equal(across[0], 'createLinearGradient(10,45,110,45)');
  assert.deepEqual(starting(across, 'stop'), ['stop(0,rgba(255,0,0,1))', 'stop(1,' + BLUE + ')']);
  assert.deepEqual(across.slice(-4), [...SHAPE, 'fillStyle=GRADIENT', 'fill()']);
  assert.equal(gradient(180)[0], 'createLinearGradient(60,20,60,70)');
  assert.equal(gradient(45)[0], 'createLinearGradient(22.5,82.5,97.5,7.5)');
});

test('a ripple is its shape filled; radii too large for a side are scaled down alike, as Skia does', () => {
  const calls = drawn({ op: 'ripple', shape: { rect: [0, 0, 40, 20], radii: [4, 4, 4, 4] }, color: HALF });
  assert.equal(calls[0], 'beginPath()');
  assert.equal(starting(calls, 'arc(').length, 4);
  assert.deepEqual(calls.slice(-3), ['closePath()', 'fillStyle=' + BLUE, 'fill()']);
  const large = drawn({ op: 'fill', shape: { rect: [0, 0, 40, 100], radii: [30, 30, 30, 30] }, color: RED, less: null });
  assert.deepEqual(starting(large, 'arc'), ['arc(20,20,20,-1.571,0)', 'arc(20,80,20,0,1.571)', 'arc(20,80,20,1.571,3.142)', 'arc(20,20,20,3.142,4.712)']);
});

const layer = (area, style, ...calls) => [
  'save()', 'setTransform(1,0,0,1,0,0)', 'clearRect(' + area + ')', 'setTransform(M)', 'fillStyle=' + style, 'strokeStyle=' + style, ...calls, 'restore()',
].map((c) => 'layer.' + c);

test('a shape less another is the other cut out of it on a layer by the nonzero rule, though it crosses itself', () => {
  // a pentagram: its middle inside it by the nonzero rule (Path.op's winding fill), outside by the even-odd one
  const star = { path: [['M', 60, 22], ['L', 80, 68], ['L', 30, 38], ['L', 90, 38], ['L', 40, 68], ['Z']] };
  const calls = drawn({ op: 'fill', shape: BOX, color: HALF, less: star });
  assert.deepEqual(calls, [
    ...layer('9,19,102,52', 'rgba(0,0,255,1)', ...SHAPE, 'fill()', 'globalCompositeOperation=destination-out', 'beginPath()',
      'moveTo(60,22)', 'lineTo(80,68)', 'lineTo(30,38)', 'lineTo(90,38)', 'lineTo(40,68)', 'closePath()', 'fillStyle=#000000', 'fill()', 'globalCompositeOperation=source-over'),
    'save()', 'setTransform(1,0,0,1,0,0)', 'globalAlpha=0.502', 'drawImage(LAYER,9,19,102,52,9,19,102,52)', 'restore()',
  ]);
});

test('an inner shadow is its ring less its hole, blurred as one inside the face', () => {
  const calls = drawn({ op: 'inner-shadow', shape: BOX, hole: rect(14, 24, 106, 66), ring: [0, 10, 120, 80], blur: 4, color: HALF });
  assert.deepEqual(calls, [
    'save()', ...SHAPE, 'clip()',
    ...layer('0,9,121,72', '#000000', 'beginPath()', 'rect(0,10,120,70)', 'fill()', 'globalCompositeOperation=destination-out',
      'beginPath()', 'rect(14,24,92,42)', 'fillStyle=#000000', 'fill()', 'globalCompositeOperation=source-over'),
    'save()', 'setTransform(1,0,0,1,0,0)',
    'save()', 'shadowColor=' + BLUE, 'shadowBlur=5.619', 'shadowOffsetX=100000', 'shadowOffsetY=0', 'translate(-100000,0)',
    'fillStyle=#000000', 'strokeStyle=#000000', 'drawImage(LAYER,0,9,121,72,0,9,121,72)', 'restore()',
    'restore()', 'restore()',
  ]);
});

const layerRect = (call) => call.slice('drawImage(LAYER,'.length).split(',').slice(0, 4).map(Number);
// how generous the layer's margins are is the painter's, not pinned here
function assertLayerRound([x, y, w, h], left, top, right, bottom) {
  assert.ok(x >= 0 && y >= 0 && x + w <= 400 && y + h <= 300 && w * h < 400 * 300, 'past the canvas');
  assert.ok(x <= left && y <= top && x + w >= right && y + h >= bottom, 'does not hold the ink');
}

test('an outline not opaque is laid once, not over its own fill', () => {
  const calls = drawn(textOp({ stroke: { width: 1.5, color: HALF } }));
  const glyphs = [
    'save()', 'font=400 20px sans-serif', 'letterSpacing=0px', 'textAlign=left', 'textBaseline=alphabetic', 'translate(10,50)',
    'lineWidth=3', 'lineJoin=round', 'strokeText(ab,0,0)', 'fillText(ab,0,0)', 'restore()',
  ];
  const at = layerRect(starting(calls, 'drawImage(LAYER')[0]);
  assertLayerRound(at, 8.5, 28.5, 31.5, 55.5);
  assert.deepEqual(calls, [
    'save()', 'font=400 20px sans-serif', 'measureText(ab)', 'restore()', ...layer(at.join(','), 'rgba(0,0,255,1)', ...glyphs),
    'save()', 'setTransform(1,0,0,1,0,0)', 'globalAlpha=0.502', 'drawImage(LAYER,' + at + ',' + at + ')', 'restore()',
    'fillStyle=rgba(255,0,0,1)', ...glyphs.filter((c) => !c.startsWith('line') && !c.startsWith('stroke')),
  ]);
});

test("an outlined text's shadow is its outline and letters blurred as one", () => {
  const calls = drawn(textOp({ stroke: { width: 1, color: RED }, shadow: { dx: 2, dy: 3, blur: 4, color: HALF } }));
  const layers = starting(calls, 'drawImage(LAYER');
  assert.equal(layers.length, 2, 'the shadow, then the outline');
  assertLayerRound(layerRect(layers[0]), 3, 24, 41, 66);
  assertLayerRound(layerRect(layers[1]), 9, 29, 31, 55);
  const shadow = calls.slice(0, calls.indexOf(layers[0]) + 1);
  for (const c of ['layer.translate(12,53)', 'layer.strokeText(ab,0,0)', 'layer.fillStyle=#000000']) assert.ok(shadow.includes(c), c);
  assert.deepEqual(starting(shadow, 'shadowColor', 'shadowBlur'), ['shadowColor=' + BLUE, 'shadowBlur=5.619']);
});

test('spaced text on a canvas without letterSpacing is set letter by letter', () => {
  const op = textOp({ letterSpacing: 0.1 });
  const without = drawn(op, {}, recorder(false));
  assert.deepEqual(starting(without, 'translate', 'fillText', 'measureText', 'letterSpacing'), ['translate(11,50)', 'fillText(a,0,0)', 'measureText(a)', 'fillText(b,12,0)', 'measureText(b)']);
  assert.deepEqual(starting(drawn(op), 'translate', 'fillText', 'letterSpacing'), ['letterSpacing=2px', 'translate(11,50)', 'fillText(ab,0,0)']);
});

test("a theme's icon is scaled alike, centred, its view box's corner moved to the key's; an app's is stretched to its box", () => {
  const placed = (x, box = [0, 0, 24, 24]) => {
    const calls = drawn(iconOp({ box }), { icons: { x } });
    const scale = calls.findIndex((c) => c.startsWith('scale('));
    return calls.slice(scale - 1, scale + 1);
  };
  // Material Symbols' viewBox 0 -960 960 960: not moved, the icon is drawn a whole key higher
  assert.deepEqual(placed({ vx: 0, vy: -960, vw: 960, vh: 960, paths: [{ d: 'M0 0' }] }), ['translate(0,24)', 'scale(0.025,0.025)']);
  assert.deepEqual(placed({ vx: 0, vy: 0, vw: 48, vh: 24, paths: [{ d: 'M0 0L48 24Z' }] }), ['translate(0,6)', 'scale(0.5,0.5)']);
  assert.deepEqual(placed({ vw: 24, vh: 24, paths: [{ d: 'M0 0L24 24Z' }] }, [0, 0, 25, 24]), ['translate(0,0)', 'scale(1.042,1)']);
});

test("an icon path's own fill is kept and the tint's alpha applied; a stroke has VectorDrawable's defaults", () => {
  const fills = (tint, paths) => starting(drawn(iconOp({ tint }), { icons: { x: { vw: 24, vh: 24, paths } } }), 'fill');
  const styles = (tint, paths) => fills(tint, paths).filter((c) => c.startsWith('fillStyle'));
  const two = [{ d: 'M0 0L1 1Z', fill: 0xff0000ff | 0 }, { d: 'M0 0L2 2Z' }];
  assert.deepEqual(styles(argb(128, 255, 0, 0), two), ['fillStyle=' + BLUE, 'fillStyle=rgba(255,0,0,' + 128 / 255 + ')']);
  assert.deepEqual(styles(argb(200, 255, 0, 0), [{ d: 'M0 0L1 1Z', fill: 0xc80000ff | 0 }]), ['fillStyle=rgba(0,0,255,' + 157 / 255 + ')']);
  assert.deepEqual(fills(0, two), []);
  const calls = drawn(iconOp(), { icons: { x: { vw: 24, vh: 24, paths: [{ d: 'M0 0L24 24', stroke: 2 }] } } });
  assert.deepEqual(calls.slice(calls.indexOf('scale(1,1)') + 1, -1), [
    'save()', 'strokeStyle=rgba(255,0,0,1)', 'lineWidth=2', 'lineCap=butt', 'lineJoin=miter', 'miterLimit=4', 'stroke(PATH M0 0L24 24)', 'restore()',
  ]);
});

test('an image is fitted alike and centred, never past three times its size', () => {
  const box = [0, 0, 100, 100];
  assert.deepEqual(fitted(16, 16, box), [26, 26, 74, 74]);
  assert.deepEqual(fitted(200, 100, box), [0, 25, 100, 75]);
  assert.deepEqual(fitted(40, 80, box), [25, 0, 75, 100]);
  assert.deepEqual(fitted(0, 10, box), [50, 50, 50, 50], 'no size: nothing');
});

test("a raster icon keeps its colours at the tint's alpha, turns about its middle, and not decoded yet is the app's of its name", () => {
  const icons = { x: { image: 'BMP', width: 48, height: 24 } };
  assert.deepEqual(drawn(iconOp({ tint: argb(128, 255, 0, 0), raster: true }), { icons }), ['save()', 'globalAlpha=0.502', 'drawImage(BMP,0,6,24,12)', 'restore()']);
  assert.deepEqual(drawn(iconOp({ tint: 0, raster: true }), { icons }), []);
  const turned = drawn(iconOp({ box: [10, 10, 34, 34], rotation: 90, raster: true }), { icons: { x: { image: 'BMP', width: 24, height: 24 } } });
  assert.deepEqual(starting(turned, 'translate', 'rotate', 'drawImage'), ['translate(22,22)', 'rotate(1.571)', 'translate(-22,-22)', 'drawImage(BMP,10,10,24,24)']);
  const app = { vw: 24, vh: 24, paths: [{ d: 'M0 0L24 24Z' }] };
  assert.ok(drawn(iconOp({ raster: true }), { icons: { x: app } }).includes('fill(PATH M0 0L24 24Z,nonzero)'));
});

test('a tinted raster icon is its alpha in the tint, laid once', () => {
  const calls = drawn(iconOp({ tint: HALF, raster: true, tintMask: true }), { icons: { x: { image: 'BMP', width: 24, height: 24 } } });
  assert.deepEqual(calls.filter((c) => /^layer\.(?!setTransform|clearRect)/.test(c)), [
    'layer.save()', 'layer.fillStyle=rgba(0,0,255,1)', 'layer.strokeStyle=rgba(0,0,255,1)', 'layer.drawImage(BMP,0,0,24,24)',
    'layer.globalCompositeOperation=source-in', 'layer.fillRect(0,0,24,24)', 'layer.globalCompositeOperation=source-over', 'layer.restore()',
  ]);
  assert.ok(calls.includes('globalAlpha=0.502'));
  assert.equal(starting(calls, 'drawImage(LAYER,').length, 1);
  assert.deepEqual(starting(calls, 'drawImage(BMP'), [], 'never laid as it is');
});

test('a sticker is its image fitted in its box at its alpha; with no image, the words and icon it hides or nothing', () => {
  const op = { op: 'sticker', file: 'st-q.png', box: [10, 20, 110, 70], alpha: 0.5, standIn: [] };
  const images = { 'st-q.png': { image: 'IMG', width: 90, height: 45 } };
  assert.deepEqual(drawn(op, { images }), ['save()', 'globalAlpha=0.5', 'drawImage(IMG,10,20,100,50)', 'restore()']);
  assert.deepEqual(drawn({ ...op, alpha: 0 }, { images }), []);
  assert.deepEqual(drawn(op), []);
  const word = drawn({ ...op, standIn: [textOp({ text: 'q' })] });
  assert.ok(word.includes('fillText(q,0,0)') && !starting(word, 'drawImage').length);
  const icons = { x: { vw: 24, vh: 24, paths: [{ d: 'M0 0L24 24Z' }] } };
  assert.ok(drawn({ ...op, standIn: [iconOp()] }, { icons }).includes('fill(PATH M0 0L24 24Z,nonzero)'));
});

// ------------------------------------------------------------------ the measurer

const BOXES = { actualBoundingBoxLeft: 1, actualBoundingBoxRight: 9, actualBoundingBoxAscent: 7, actualBoundingBoxDescent: 2, fontBoundingBoxAscent: 11, fontBoundingBoxDescent: 3 };
const measuring = () => ({ asked: [], measureText(t) { this.asked.push(this.font + '|' + this.letterSpacing + '|' + t); return t === 'bare' ? { width: 40 } : { width: 10 * t.length, ...BOXES }; } });
const named = (font) => '"F-' + font + '"';

test("the browser's measurer is its ink and extent, kept by what was asked", () => {
  const ctx = measuring();
  const m = new CanvasMeasurer(ctx, named);
  assert.deepEqual(m.measure('qq', 'system', 700, 20), [20, -1, -7, 9, 2, -11, 3]);
  m.measure('qq', 'system', 700, 20);
  assert.deepEqual(ctx.asked, ['700 20px "F-system"|0px|qq'], 'kept: asked once');
  m.measure('qq', 'system', 400, 20);
  assert.equal(ctx.asked.length, 2, 'another weight is another ask');
  // a browser with no boxes: the advance, a Latin font's usual proportions
  assert.deepEqual(m.measure('bare', 'system', 400, 10), [40, -0, -7, 40, 0, -10.5, 3]);
});

test("the page's fonts' extent is their head tables' box, as Android's FontMetrics of the same fonts", () => {
  const latin = new CanvasMeasurer(measuring(), () => '"Youmo Latin", "Youmo Han", sans-serif').measure('qq', 'system', 400, 20);
  assert.deepEqual(latin.slice(5), [-20 * 2163 / 2048, 20 * 555 / 2048]);
  const han = new CanvasMeasurer(measuring(), () => '"Youmo Han"').measure('中', 'system', 700, 10);
  assert.ok(Math.abs(han[5] + 18.06) < 1e-9 && Math.abs(han[6] - 10.46) < 1e-9, String(han));
});

test('a measure before its font is in is not kept; those kept are the last asked for', () => {
  let loaded = false;
  const early = measuring();
  const m = new CanvasMeasurer(early, named, () => loaded);
  m.measure('qq', 'system', 400, 20);
  m.measure('qq', 'system', 400, 20);
  assert.equal(early.asked.length, 2, 'asked again while the font is not in');
  loaded = true;
  m.measure('qq', 'system', 400, 20);
  m.measure('qq', 'system', 400, 20);
  assert.equal(early.asked.length, 3, 'kept once it is');
  const ctx = measuring();
  const few = new CanvasMeasurer(ctx, named, () => true, 2);
  // a, b; a kept; c (b out: a was asked since); a kept; b again
  for (const t of ['a', 'b', 'a', 'c', 'a', 'b']) few.measure(t, 'system', 400, 20);
  assert.deepEqual(ctx.asked.map((a) => a.split('|').at(-1)), ['a', 'b', 'c', 'b']);
});
