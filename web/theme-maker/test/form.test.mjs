// The editing's forms: each panel's operations write the style text meant, and the engine reads the result.
// contract: the forms' bounds (F.LIMITS) against E.limits(), and every value a form writes against what the engine reads.
// Run: ./gradlew :lib:keyboard-scene:youmoEngine, then node --test web/theme-maker/test/form.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import vm from 'node:vm';
import { ENGINE } from '../tools/assemble.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '..', 'src');
for (const f of ['lib.js', 'form.js', 'maker.js']) vm.runInThisContext(readFileSync(join(src, f), 'utf8'), { filename: f });
globalThis.YoumoPanels = [];
for (const f of readdirSync(join(src, 'panels')).sort()) vm.runInThisContext(readFileSync(join(src, 'panels', f), 'utf8'), { filename: f });
const L = globalThis.YoumoLib;
const F = globalThis.YoumoForm;
const P = Object.fromEntries(globalThis.YoumoPanels.map((p) => [p.id, p]));
globalThis.Path2D = class { constructor(d) { this.d = d; } };
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
globalThis.YoumoPanels.iconTwin = (n) => E.iconTwin(n);
const nord = E.themeSource('nord');
const read = (xml) => { const r = E.readTheme(xml, null, null); assert.ok(r.ok, JSON.stringify(r.problems)); return r; };
const ENV = { width: 1080, height: 700, density: 2.625 };

const BASE = `<theme xmlns="https://youmo-ime/theme/4" name="t" version="4.0">
  <colors>
    <color name="key" value="#ffffff"/>
  </colors>
  <!-- <style select="key.letter" fill="#000000"/> a comment is never a style -->
  <style select="key" fill="@key" radius="4dp"/>
  <style select="key.letter" weird="kept"   fill="#111111"/>
  <style select="key.letter" color="#222222"/>
</theme>
`;

test('a form edit changes the style of exactly that select=, the last one that gives the property', () => {
  const out = F.setProp(BASE, 'key.letter', 'fill', '#333333');
  assert.equal(out, BASE.replace('fill="#111111"', 'fill="#333333"'), 'only the value moved; the attribute it does not know kept, its spacing too');
  const color = F.setProp(BASE, 'key.letter', 'color', '#444444');
  assert.equal(color, BASE.replace('color="#222222"', 'color="#444444"'));
  assert.equal(F.setProp(BASE, 'key.letter', 'radius', '8dp'), BASE.replace('color="#222222"/>', 'color="#222222" radius="8dp"/>'));
});

test('a form edit of a select= no style has adds one at the end of the styles; one of the same words in another order is another style', () => {
  const out = F.setProp(BASE, 'key.space', 'fill', '#00ff00');
  assert.equal(out, BASE.replace('color="#222222"/>', 'color="#222222"/>\n  <style select="key.space" fill="#00ff00"/>'));
  const spaced = F.setProp(BASE, 'key .letter', 'fill', '#00ff00');
  assert.ok(spaced.includes('<style select="key .letter" fill="#00ff00"/>') && spaced.includes('fill="#111111"'), 'not the same text: not the same style');
});

test('a property taken off goes; a style left with only its select= goes with its line', () => {
  const once = F.setProp(BASE, 'key.letter', 'color', null);
  assert.equal(once, BASE.replace('  <style select="key.letter" color="#222222"/>\n', ''));
  assert.equal(F.setProp(BASE, 'key.enter', 'fill', null), BASE, 'nothing to take off');
  assert.equal(F.setProp(once, 'key.letter', 'fill', null), once.replace(/\s+fill="#111111"/, ''), 'the attribute it does not know keeps the style');
});

test('values are written escaped and read back as written', () => {
  const out = F.setProp(BASE, 'key', 'fill', 'a"b<c&');
  assert.ok(out.includes('fill="a&quot;b&lt;c&amp;"'));
  assert.equal(F.valueOf(out, 'key', 'fill'), 'a"b<c&');
  // in one pass (&amp;#65; is the text &#65;)
  assert.equal(F.unescape('&#65;&#x4e2d;&amp;#66;&lt;&apos;&#x110000;'), 'A中&#66;<\'&#x110000;');
});

test('colours: changed, added, taken out, a dark version made of the light one and dropped', () => {
  assert.equal(F.setColor(BASE, 'key', '#123456'), BASE.replace('value="#ffffff"', 'value="#123456"'), 'only the value moved');
  const material = F.withDark(E.themeSource('material'), false);
  assert.deepEqual(F.variants(material), ['light']);
  let x = F.setColor(material, 'key', '#123456');
  x = F.setColor(x, 'mine', 'darker(@key, 8%)');
  assert.equal(F.colors(x).mine, 'darker(@key, 8%)');
  assert.equal(F.colors(x).key, '#123456');
  read(x);
  x = F.withDark(x, true);
  assert.deepEqual(F.variants(x), ['light', 'dark']);
  assert.deepEqual(F.colors(x, 'dark'), F.colors(x, 'light'));
  x = F.setColor(x, 'key', '#000000', 'dark');
  const r = read(x);
  assert.equal(r.theme.info(true).colors.key, '#ff000000');
  assert.equal(r.theme.info(false).colors.key, '#ff123456');
  x = F.withDark(x, false);
  assert.deepEqual(F.variants(x), ['light']);
  assert.equal(F.elements(x, 'colors').length, 1);
  assert.equal(F.colors(F.setColor(x, 'mine', null)).mine, undefined);
  const bare = '<theme xmlns="https://youmo-ime/theme/4" name="b" version="4.0">\n  <style select="key" fill="@key"/>\n</theme>\n';
  const made = F.setColor(bare, 'key', '#abcdef');
  assert.ok(made.indexOf('<colors>') < made.indexOf('<style'));
  assert.deepEqual(F.colors(made), { key: '#abcdef' });
  assert.equal(F.hexOf('#AABBCC', 50), '#80aabbcc');
  assert.deepEqual(F.parseHex('#80aabbcc'), { rgb: '#aabbcc', opacity: 50 });
  assert.equal(F.parseHex('@key'), null);
});

// the time limit is far above the few ms it takes, so a loaded CI runner does not fail it; quadratic took seconds
test('a theme of 4100 styles: a change and the 按键 tab\'s dozen-odd values of it within a second, each style on its line', () => {
  const many = Array.from({ length: 4100 }, (_, i) => '  <style select="qwerty/k' + i + '" fill="#ff' + String(i % 10).repeat(6) + '"/>').join('\n');
  const xml = BASE.replace('</theme>', '<!-- a\ncomment -->\n' + many + '\n</theme>');
  const at = F.styles(xml);
  const first = xml.split('\n').findIndex((l) => l.includes('qwerty/k0"')) + 1;
  assert.equal(at.find((s) => s.select === 'qwerty/k0').line, first);
  assert.equal(at.find((s) => s.select === 'qwerty/k4099').line, first + 4099);
  const props = ['fill', 'radius', 'border', 'shadow', 'drop-shadow', 'depth', 'depth-color', 'inset', 'shape', 'press', 'overlay', 'color', 'font', 'size'];
  const t0 = performance.now();
  const changed = F.setProp(xml, 'qwerty/k17', 'radius', '4dp');
  for (const p of props) F.valueOf(changed, 'qwerty/k17', p);
  const ms = performance.now() - t0;
  assert.equal(F.valueOf(changed, 'qwerty/k17', 'radius'), '4dp');
  assert.ok(ms < 1000, ms + ' ms');
  F.styles(changed).reverse();
  assert.equal(F.styles(changed)[0].select, at[0].select);
});

// not timed: a clock limit on a whole minified theme is the kind that fails a loaded CI runner
test('a theme of 4100 styles on one line: all of them found, all on line 1', () => {
  const many = Array.from({ length: 4100 }, (_, i) => '<style select="qwerty/k' + i + '" fill="#ff' + String(i % 10).repeat(6) + '"/>').join('');
  const xml = BASE.replace(/\n\s*/g, ' ').replace('</theme>', many + '</theme>');
  const at = F.styles(xml);
  assert.equal(at.length, 4100 + F.styles(BASE).length);
  assert.deepEqual([...new Set(at.map((s) => s.line))], [1]);
});

test('a dark-only theme: its colours shown and set in its one block, its switch adds a light version, never drops the dark', () => {
  const dark = F.setColor(E.themeSource('amoled-black'), 'key', '#ff222222');
  assert.deepEqual(F.variants(dark), ['dark']);
  assert.equal(F.elements(dark, 'colors').length, 1);
  const own = F.colors(dark, 'dark');
  assert.equal(own.key, '#ff222222', 'the dark colours are the block without variant=');
  assert.equal(Object.keys(own).length, 24);
  assert.deepEqual(F.colors(dark), own, 'its only version by default (the 背景 panel asks so)');
  const doc = { xml: dark, files: {}, layouts: {} };
  for (const shown of [true, false]) {
    const set = P.colors.ops.set(doc, 'key', '#ff112233', shown).xml;
    assert.equal(F.elements(set, 'colors').length, 1, 'no second <colors> block, the preview ' + (shown ? 'dark' : 'light'));
    assert.equal(read(set).theme.info(true).colors.key, '#ff112233');
  }
  assert.equal(P.colors.ops.dark(doc, false).xml, dark, 'the dark version is never dropped: it stays a dark theme');
  const both = P.colors.ops.dark(doc, true).xml;
  assert.deepEqual(F.variants(both), ['light', 'dark']);
  assert.deepEqual(F.colors(both, 'dark'), own);
  assert.deepEqual(F.colors(both, 'light'), own, 'the light version starts as its colours');
  const r = read(both);
  assert.equal(r.theme.info(true).colors.key, '#ff222222');
  assert.equal(r.theme.info(false).colors.key, '#ff222222');
  // worked out for dark whatever the picture (a light picture once wrote a light palette there)
  const bright = Array.from({ length: 20 }, () => [235, 235, 235]);
  const ops = P.colors.ops;
  assert.notEqual(ops.fromPicture(bright, true).key, ops.fromPicture(bright, false).key, 'the row tells the two apart');
  for (const shown of [null, false, true]) {
    const picked = ops.fromPictureAll(doc, bright, shown).xml;
    assert.equal(F.colors(picked, 'dark').key, ops.fromPicture(bright, true).key, 'preview ' + shown);
  }
});

test('a dark-only theme whose block says variant="dark" gets a light version of its colours', () => {
  const x = E.themeSource('amoled-black').replace(/<colors>/, '<colors variant="dark">');
  assert.deepEqual(F.variants(x), ['dark']);
  const own = F.colors(x, 'dark');
  assert.equal(Object.keys(own).length, 24);
  const both = F.withDark(x, true);
  assert.deepEqual(F.variants(both), ['light', 'dark']);
  assert.deepEqual(F.colors(both, 'dark'), own);
  assert.deepEqual(F.colors(both, 'light'), own);
  const r = read(both);
  assert.equal(r.theme.info(false).colors.key, r.theme.info(true).colors.key);
});

test('the 配色 panel writes a colour of the version shown, the dark switch writes the dark version', () => {
  const doc = { xml: nord, files: {}, layouts: {} };
  const out = P.colors.ops.set(doc, 'keyText', '#ff0000', true);
  assert.equal(F.colors(out.xml, 'dark').keyText, '#ff0000');
  assert.equal(F.colors(out.xml, 'light').keyText, '#2e3440');
  const single = P.colors.ops.set({ xml: BASE, files: {}, layouts: {} }, 'key', '#00ff00', true);
  assert.equal(F.colors(single.xml).key, '#00ff00', 'a theme of one version: its colours, whatever the preview shows');
  assert.ok(P.colors.ops.dark({ xml: BASE, files: {}, layouts: {} }, true).xml.includes('variant="dark"'));
});

test('the 按键 panel: its range, scene and state make the select= the line on the panel shows', () => {
  assert.equal(F.selector({ range: 'letter', state: 'pressed' }), 'key.letter:pressed');
  assert.equal(F.selector({ range: 'all', scene: 'compact' }), '@compact key');
  assert.equal(F.selector({ range: 'picked', board: 'qwerty', key: 'q', state: 'pressed' }), 'qwerty/q:pressed');
  assert.equal(F.selector({ range: 'picked', board: 'number', key: '*' }), 'number/\\*');
  assert.equal(F.selector({ range: 'board', board: 'nine', scene: 'field=password' }), '@field=password nine/*');
  assert.equal(F.selector({ range: 'enter', part: 'label' }), 'key.enter label');
  assert.equal(F.selector({ range: 'picked', board: null, key: null }), null);
  // the same 26 keys are pinyin's and English's: a style kept to one input method
  assert.equal(F.selector({ range: 'picked', board: 'qwerty', key: 'lang', im: 'pinyin', part: 'icon' }), '@im=pinyin qwerty/lang icon');
  assert.equal(F.selector({ range: 'all', im: 'wubi', scene: 'dark', state: 'pressed' }), '@im=wubi @dark key:pressed');
  assert.ok(F.IMS.every(([v]) => v === '' || /^[a-z]+$/.test(v)));
  // several keys picked: one selector each, the scene, state and part on every one
  assert.equal(F.selector({ range: 'picked', board: 'zhuyin', key: '2', keys: ['1', ',', '2'], scene: 'dark', state: 'pressed', part: 'label' }),
    '@dark zhuyin/1:pressed label, @dark zhuyin/\\,:pressed label, @dark zhuyin/2:pressed label');
  assert.equal(F.selector({ range: 'class', board: 'zhuyin', group: 'initial' }), 'zhuyin/*.initial');
  assert.equal(F.selector({ range: 'class', board: 'zhuyin-nine', group: 'tone', state: 'pressed' }), 'zhuyin-nine/*.tone:pressed');
  assert.equal(F.selector({ range: 'class', board: 'zhuyin', group: '' }), null);
  for (const sel of ['@dark zhuyin/1:pressed label, @dark zhuyin/\\,:pressed label', 'zhuyin/*.initial', 'zhuyin-nine/*.tone:pressed']) {
    const r = read(F.setProp(nord, sel, 'fill', '#ff0000'));
    assert.deepEqual(r.warnings, [], sel);
  }
  for (const sel of ['key.letter:pressed', '@compact key', 'qwerty/q:pressed', 'number/\\*', '@field=password nine/*', 'key.enter label', '@dark key.space:locked']) {
    read(F.setProp(nord, sel, 'radius', '6dp'));
  }
});

test('the 按键 panel writes each property as the engine reads it', () => {
  const doc = { xml: nord, files: {}, layouts: {} };
  const k = P.keys.ops;
  const cases = [
    [{ kind: 'solid', color: '#ff0000' }, 'fill', '#ff0000'],
    [{ kind: 'linear', angle: 90, stops: [['#ff0000', 0], ['@accentKey', 100]] }, 'fill', 'linear(90deg, #ff0000 0%, @accentKey 100%)'],
    [{ kind: 'picture', blur: 3, brightness: 80, over: '#33ffffff' }, 'fill', 'picture(3dp, 80%, #33ffffff)'],
  ];
  for (const [fill, prop, text] of cases) {
    const out = k.fill(doc, 'key.letter', fill);
    assert.equal(F.valueOf(out.xml, 'key.letter', prop), text);
    assert.deepEqual(F.parseFill(text), fill);
    read(out.xml);
  }
  const all = [
    ['radius', 8, '8dp'], ['border', { width: 1, color: '#33000000' }, '1dp #33000000'], ['border', 'none', 'none'],
    ['shadow', { dx: 0, dy: 2, blur: 3, color: '@keyShadow' }, '0dp 2dp 3dp @keyShadow'], ['inner-shadow', { dx: 0, dy: 1, blur: 2, color: '#40000000' }, '0dp 1dp 2dp #40000000'],
    ['depth', 3, '3dp'], ['inset', [6, 3], '6dp 3dp'], ['shape', 'circle', 'circle'], ['press', 'ripple', 'ripple'], ['overlay', '#22000000', '#22000000'],
  ];
  for (const [prop, v, text] of all) {
    const out = k.set(doc, 'key.letter', prop, v);
    assert.equal(F.valueOf(out.xml, 'key.letter', prop), text, prop);
    read(out.xml);
  }
  assert.equal(F.valueOf(k.set(doc, 'key', 'radius', null).xml, 'key', 'radius'), null, 'cleared: the attribute gone');
  assert.equal(F.valueOf(k.set(doc, 'key', 'border', null).xml, 'key', 'border'), null, '不设: the wider style shows');
  const past = [['radius', 64, '24dp'], ['border', { width: 8, color: '#000000' }, '3dp #000000'], ['depth', 20, '8dp'],
    ['shadow', { dx: 0, dy: 40, blur: 30, color: '#000000' }, '0dp 16dp 16dp #000000'], ['inset', [30, 2.25], '24dp 2.3dp']];
  for (const [prop, v, text] of past) {
    const out = k.set(doc, 'key.letter', prop, v);
    assert.equal(F.valueOf(out.xml, 'key.letter', prop), text, prop);
    read(out.xml);
  }
  const nine = { kind: 'linear', angle: 1000, stops: Array.from({ length: 9 }, (_, i) => ['#000000', i * 10]) };
  const capped = F.parseFill(F.valueOf(k.fill(doc, 'key', nine).xml, 'key', 'fill'));
  assert.equal(capped.stops.length, 8);
  assert.equal(capped.angle, 360);
  read(k.fill(doc, 'key', nine).xml);
});

// a PNG's signature and IHDR, [w]×[h], [pad] bytes more; a WebP of a VP8X chunk, moving where [animated]
const png = (w, h, pad = 0) => {
  const b = new Uint8Array(33 + pad);
  b.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  new DataView(b.buffer).setUint32(16, w);
  new DataView(b.buffer).setUint32(20, h);
  b.set([8, 6, 0, 0, 0], 24);
  return b;
};
const webp = (w, h, animated) => {
  const b = new Uint8Array(30);
  b.set([...'RIFF'].map((c) => c.charCodeAt(0)));
  new DataView(b.buffer).setUint32(4, 22, true);
  b.set([...'WEBPVP8X'].map((c) => c.charCodeAt(0)), 8);
  new DataView(b.buffer).setUint32(16, 10, true);
  b[20] = animated ? 0x02 : 0;
  b.set([(w - 1) & 0xff, ((w - 1) >> 8) & 0xff, 0, (h - 1) & 0xff, ((h - 1) >> 8) & 0xff, 0], 24);
  return b;
};
const LIM = { iconBytes: 65536, rasterIconBytes: 131072, rasterIconSide: 256, stickerBytes: 262144, stickerSide: 512, stickers: 120 };

test('an icon the app would refuse (a PNG cut short, one too big or moving, an SVG past its subset) is named, and a pack holding one cannot be saved', () => {
  const t = P.text.ops;
  const L = globalThis.YoumoLib;
  const short = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d]);
  const stroked = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24" stroke="#000" transform="scale(2)"/></svg>');
  assert.equal(t.iconProblems(E, L, short, LIM).length, 1);
  assert.ok(t.iconProblems(E, L, stroked, LIM).length > 0);
  assert.ok(t.iconProblems(E, L, new Uint8Array(70000), LIM)[0].includes('65536'));
  assert.deepEqual(t.iconProblems(E, L, png(256, 16), LIM), [], 'a PNG of the app\'s side');
  assert.deepEqual(t.iconProblems(E, L, webp(48, 48, false), LIM), [], 'a still WebP');
  assert.match(t.iconProblems(E, L, png(257, 16), LIM)[0], /257×16/);
  assert.match(t.iconProblems(E, L, png(16, 16, 131072), LIM)[0], /超过 128 KB/, 'a raster icon past its own bytes, not the SVG\'s');
  assert.match(t.iconProblems(E, L, webp(48, 48, true), LIM)[0], /动态/);
  const FORMAT = { limits: { iconBytes: 65536, keyImageSide: 1024, pictureSide: 4096, keyImageBytes: 1 << 21, entries: 64, fileBytes: 1 << 25, totalBytes: 1 << 26 } };
  for (const bad of [short, stroked]) {
    const d = t.setIcon({ xml: nord, files: {}, layouts: {} }, L, 'backspace', bad);
    assert.ok(globalThis.YoumoMaker.saveProblems(E, L, FORMAT, d).some((p) => p.message.includes('icon-backspace.')));
  }
});

test('字和图标: one key\'s own picture kept to an input method, a fresh name of the theme\'s own each time', () => {
  const t = P.text.ops;
  const app = ['language', 'backspace'];
  const sel = '@im=pinyin qwerty/lang icon';
  const one = t.keyIcon({ xml: nord, files: {}, layouts: {} }, L, app, sel, 'key-lang', png(48, 48));
  assert.equal(one.name, 'key-lang');
  assert.match(one.xml, /<icon name="key-lang" src="icon-key-lang.png"\/>/);
  assert.match(one.xml, /<style select="@im=pinyin qwerty\/lang icon" content="icon\(key-lang\)"\/>/);
  assert.ok(one.files['icon-key-lang.png']);
  const two = t.keyIcon(one, L, app, '@im=english qwerty/lang icon', 'key-lang', png(32, 32));
  assert.equal(two.name, 'key-lang-2');
  assert.match(two.xml, /content="icon\(key-lang\)"/, 'pinyin\'s kept');
  const theme = read(two.xml).theme;
  assert.equal(theme.info(false).icons['key-lang-2'], 'icon-key-lang-2.png');
  // the engine keeps each to its input method: the same key on the same board
  const contentLine = (ime) => E.sources('qwerty', theme, Object.assign({}, ENV, { input: { field: 'text', ime } }), { widget: 'key', key: 'lang', part: 'icon' })
    .sources.find((x) => x.property === 'content')?.line;
  const [pinyin, english, wubi] = ['pinyin', 'english', 'wubi'].map(contentLine);
  assert.ok(pinyin && english && pinyin !== english, pinyin + ' ' + english);
  assert.equal(wubi, undefined);
  assert.equal(t.keyIcon(one, L, app, sel, 'key-\\,', png(8, 8)).name, 'key');
  const digit = t.keyIcon({ xml: nord, files: {}, layouts: {} }, L, app, 'number/1 icon', 'key-1', png(8, 8));
  assert.equal(digit.name, 'key-1-icon');
  assert.equal(t.keyIcon(digit, L, app, 'number/1 icon', 'key-1', png(8, 8)).name, 'key-1-icon-2', 'not key-2, key 2\'s look');
  // 选一张图… only for keys picked one by one: on a board or a group every key would draw that picture
  const range = (r) => F.selector({ range: r, board: 'qwerty', key: 'lang', keys: ['lang', '*'], group: 'initial', part: 'icon', im: 'pinyin' });
  assert.ok(t.pickedKeys(range('picked'), 'qwerty'), range('picked'));
  assert.ok(!t.pickedKeys(range('picked'), 'zhuyin'), 'keys of another board');
  for (const r of ['board', 'class', 'all', 'letter', 'function']) assert.ok(!t.pickedKeys(range(r), 'qwerty'), r + ': ' + range(r));
  assert.ok(!t.pickedKeys(null, 'qwerty'));
});

test('字和图标: a raster icon its file\'s type, tint= on and off, a name of the theme\'s own drawn by content= on a key\'s state', () => {
  const t = P.text.ops;
  const doc = { xml: nord, files: {}, layouts: {} };
  const tinted = t.setIcon(doc, L, 'backspace', png(48, 48), true);
  assert.match(tinted.xml, /<icon name="backspace" src="icon-backspace.png" tint="true"\/>/);
  assert.deepEqual(t.tinted(tinted.xml), ['backspace']);
  assert.equal(read(tinted.xml).theme.info(false).icons.backspace, 'icon-backspace.png');
  const own = t.setTint(tinted, 'backspace', false);
  assert.match(own.xml, /<icon name="backspace" src="icon-backspace.png"\/>/);
  assert.equal(t.setTint(own, 'backspace', true).xml, tinted.xml);
  read(own.xml);
  const still = t.setIcon(doc, L, 'enter', webp(32, 32, false), true);
  assert.match(still.xml, /src="icon-enter.webp" tint="true"/);
  assert.doesNotMatch(t.setIcon(doc, L, 'enter', new TextEncoder().encode('<svg/>'), true).xml, /tint=/, 'an SVG is drawn in the icon colour: no tint=');

  const app = ['backspace', 'shift'];
  assert.ok(t.newIconName(nord, app, 'backspace-pressed'));
  for (const bad of ['backspace', 'Back', 'a--b', '-a', '', 'a'.repeat(65)]) assert.ok(!t.newIconName(nord, app, bad), bad);
  const pressed = t.setIcon(doc, L, 'backspace-pressed', png(48, 48));
  assert.ok(!t.newIconName(pressed.xml, app, 'backspace-pressed'), 'taken');
  const sel = 'qwerty/backspace:pressed icon';
  const drawn = t.set(pressed, sel, 'content', 'icon(backspace-pressed)');
  assert.equal(F.valueOf(drawn.xml, sel, 'content'), 'icon(backspace-pressed)');
  const r = read(drawn.xml);
  assert.ok(!r.warnings.some((w) => w.message.includes('backspace-pressed')), JSON.stringify(r.warnings));
  const s = E.buildScene('qwerty', r.theme, ENV, E.fixedMeasurer());
  assert.ok(s.ok, JSON.stringify(s.problems));
  assert.match(s.scene.text(), /\n {4}\+\d+ icon backspace-pressed [^\n]* raster\n/, 'the pressed state draws it');
  assert.ok(read(pressed.xml).warnings.some((w) => w.message.includes('backspace-pressed')), 'a name no content= draws is said to be undrawn');
  const back = t.setIcon(pressed, L, 'backspace-pressed', null);
  assert.equal(back.xml, nord);
  assert.deepEqual(Object.keys(back.files), []);
  // one of its own taken off while content= draws it: the reader would refuse the name, so the values naming it go
  const both = t.set(t.set(drawn, 'qwerty/backspace icon', 'color', '#ff0000'), 'qwerty/backspace icon', 'content', 'icon(backspace-pressed)');
  const dropped = t.dropIcon(both, 'backspace-pressed');
  read(dropped.xml);
  assert.doesNotMatch(dropped.xml, /backspace-pressed/);
  assert.equal(dropped.xml, t.set(doc, 'qwerty/backspace icon', 'color', '#ff0000').xml, 'a style left with its colour kept, one left bare gone');
  assert.deepEqual(Object.keys(dropped.files), []);
  assert.equal(t.dropIcon(t.setIcon(drawn, L, 'backspace', png(16, 16)), 'backspace').xml, drawn.xml, 'another name\'s values kept');
  for (const [w, h] of [[0, 0], [1, 0], [0, 1]]) assert.deepEqual(t.iconProblems(E, globalThis.YoumoLib, png(w, h), LIM), ['读不出图片的大小'], w + '×' + h + ': the app reads no image');
});

test('按键: a sticker over a key, its words hidden, as the engine reads it; one past the app\'s limits refused; its file gone with it', () => {
  const k = P.keys.ops;
  const L = globalThis.YoumoLib;
  const doc = { xml: nord, files: {}, layouts: {} };
  const made = k.addSticker(doc, L, LIM, 'qwerty/q', 'Q.png', png(120, 120));
  assert.equal(F.valueOf(made.xml, 'qwerty/q', 'sticker'), 'sticker-q.png');
  assert.deepEqual(Object.keys(made.files), ['sticker-q.png']);
  const pressed = k.addSticker(made, L, LIM, 'qwerty/q:pressed', 'Q.png', webp(120, 120, false));
  assert.equal(F.valueOf(pressed.xml, 'qwerty/q:pressed', 'sticker'), 'sticker-q.webp');
  assert.deepEqual(k.stickers(pressed.xml), ['sticker-q.png', 'sticker-q.webp']);
  const hidden = { ...pressed, xml: F.setProp(pressed.xml, 'qwerty/q label', 'hidden', 'true') };
  const r = read(hidden.xml);
  const s = E.buildScene('qwerty', r.theme, ENV, E.fixedMeasurer());
  assert.ok(s.ok, JSON.stringify(s.problems));
  const q = s.scene.text().split('\n').filter((l) => l.includes('sticker "sticker-q.png"'));
  assert.ok(q.length && q.every((l) => l.includes('stand-in=text')), 'the hidden letter its stand-in: ' + q);
  assert.match(s.scene.text(), /sticker "sticker-q.webp"/);
  for (const [bytes, why] of [[png(513, 10), /513|512/], [webp(64, 64, true), /动态/], [png(16, 16, 262144), /超过 256 KB/], [new Uint8Array([1, 2, 3]), /PNG/]]) {
    assert.throws(() => k.addSticker(doc, L, LIM, 'qwerty/w', 'w.png', bytes), why);
  }
  assert.throws(() => k.addSticker(made, L, { ...LIM, stickers: 1 }, 'qwerty/w', 'w.png', png(10, 10)), /最多 1/);
  assert.ok(k.addSticker(made, L, { ...LIM, stickers: 1 }, 'qwerty/q', 'q2.png', png(10, 10)), 'one in place of the only one');
  const shared = { ...made, xml: F.setProp(made.xml, 'qwerty/w', 'sticker', 'sticker-q.png') };
  assert.throws(() => k.addSticker(shared, L, { ...LIM, stickers: 1 }, 'qwerty/q', 'q2.png', png(10, 10)), /最多 1/, 'the one it replaces stays, named by w');
  for (const [w, h] of [[0, 0], [1, 0]]) assert.throws(() => k.addSticker(doc, L, LIM, 'qwerty/w', 'w.png', png(w, h)), /读不出图片的大小/, w + '×' + h);
  // its words hidden for it come back with the sticker gone, or none over a wider one
  for (const v of [null, 'none']) {
    const shown = k.sticker(hidden, 'qwerty/q', v);
    assert.equal(F.valueOf(shown.xml, 'qwerty/q label', 'hidden'), null, String(v));
    const text = E.buildScene('qwerty', read(shown.xml).theme, ENV, E.fixedMeasurer()).scene.text();
    assert.match(text, /\n {4}text "q" /, String(v));
  }
  assert.equal(F.valueOf(k.sticker(hidden, 'qwerty/q', 'sticker-q.webp').xml, 'qwerty/q label', 'hidden'), 'true', 'another sticker keeps them hidden');
  const none = k.sticker(pressed, 'qwerty/q:pressed', 'none');
  assert.equal(F.valueOf(none.xml, 'qwerty/q:pressed', 'sticker'), 'none');
  assert.deepEqual(Object.keys(none.files), ['sticker-q.png'], 'the file no style names any more goes');
  read(none.xml);
  const off = k.sticker(k.sticker(none, 'qwerty/q:pressed', null), 'qwerty/q', null);
  assert.equal(off.xml, nord);
  assert.deepEqual(Object.keys(off.files), []);
});

test('the forms\' bounds are the engine\'s', () => {
  assert.deepEqual(F.LIMITS, JSON.parse(JSON.stringify(E.limits())));
});

test('a select= differing only in its spacing is the same style', () => {
  assert.equal(F.valueOf(BASE, ' key.letter ', 'color'), '#222222');
  assert.equal(F.setProp(BASE, 'key.letter ', 'color', '#444444'), BASE.replace('color="#222222"', 'color="#444444"'));
});

test('the 字和图标 panel: each part apart, its properties as the engine reads them; fonts and icons as files', () => {
  const doc = { xml: nord, files: {}, layouts: {} };
  const t = P.text.ops;
  const all = [
    ['color', '#ff00ff', '#ff00ff'], ['weight', 700, '700'], ['scale', 120, '120%'], ['align', 'top-left', 'top-left'],
    ['letter-spacing', 0.05, '0.05em'], ['stroke', { width: 1, color: '#000000' }, '1dp #000000'], ['text-shadow', { dx: 0, dy: 1, blur: 2, color: '#80000000' }, '0dp 1dp 2dp #80000000'],
    ['hidden', true, 'true'],
  ];
  for (const part of ['', 'label', 'mark', 'shortcut', 'root']) {
    const sel = F.selector({ range: 'letter', part });
    for (const [prop, v, text] of all) {
      const out = t.set(doc, sel, prop, v);
      assert.equal(F.valueOf(out.xml, sel, prop), text, sel + ' ' + prop);
      read(out.xml);
    }
  }
  const ttf = new Uint8Array([0, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
  const withFont = t.addFont(doc, 'Hand.ttf', ttf);
  assert.equal(withFont.name, 'hand');
  assert.equal(withFont.files['hand.ttf'], ttf);
  assert.match(withFont.xml, /<font name="hand" src="hand.ttf"\/>/);
  const used = t.set(withFont, 'key.letter label', 'font', 'hand');
  const r = read(used.xml);
  assert.equal(r.theme.info(false).fonts.hand, 'hand.ttf');
  assert.ok(used.xml.indexOf('<font') < used.xml.indexOf('<style'), 'fonts before the styles, as the reader takes them');
  let four = doc;
  for (const n of ['a', 'b', 'c', 'd']) four = t.addFont(four, n + '.ttf', ttf);
  assert.throws(() => t.addFont(four, 'e.ttf', ttf), /4/);
  // any file can be picked: a picture is refused in words, and one past a theme file's bytes before it is read
  assert.throws(() => t.addFont(doc, 'x.png', PNG4), { message: '不是 TrueType 或 OpenType 字体（App 只收 .ttf、.otf）' });
  assert.equal(globalThis.YoumoPanels.tooBig(10, { fileBytes: 10 }), null);
  assert.equal(globalThis.YoumoPanels.tooBig(11, { fileBytes: 10 }), '文件太大，超过了 App 的限制');
  const svg = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24v24z"/></svg>');
  assert.deepEqual(t.iconProblems(E, globalThis.YoumoLib, svg, LIM), []);
  const icon = t.setIcon(doc, L, 'backspace', svg);
  assert.match(icon.xml, /<icon name="backspace" src="icon-backspace.svg"\/>/);
  assert.ok(icon.xml.lastIndexOf('<icon') > icon.xml.lastIndexOf('<style'), 'icons last');
  assert.equal(read(icon.xml).theme.info(false).icons.backspace, 'icon-backspace.svg');
  const back = t.setIcon(icon, L, 'backspace', null);
  assert.equal(back.xml, nord);
  assert.deepEqual(Object.keys(back.files), []);
});

test('the 背景 panel: a picture with a cut for each orientation, its crop kept as rect=, brightness and blur; taken off, its files go', () => {
  const doc = { xml: nord, files: {}, layouts: {} };
  const b = P.background.ops;
  const bytes = { src: new Uint8Array([1]), portrait: new Uint8Array([2]), landscape: new Uint8Array([3]) };
  const made = b.setPicture(doc, { type: 'jpg', src: bytes.src, cuts: { portrait: { bytes: bytes.portrait, type: 'jpg', rect: [0, 100, 1000, 800] }, landscape: { bytes: bytes.landscape, type: 'jpg', rect: [0, 0, 1000, 400] } } });
  assert.deepEqual(F.picture(made.xml), { src: 'picture.jpg', brightness: 100, blur: 0, cuts: { portrait: { file: 'picture-portrait.jpg', rect: [0, 100, 1000, 800] }, landscape: { file: 'picture-landscape.jpg', rect: [0, 0, 1000, 400] } } });
  assert.deepEqual(Object.keys(made.files).sort(), ['picture-landscape.jpg', 'picture-portrait.jpg', 'picture.jpg']);
  assert.equal(F.valueOf(made.xml, 'keyboard', 'fill'), 'picture', 'the keyboard shows it');
  const r = read(made.xml);
  assert.equal(r.theme.info(false).picture.cuts.portrait, 'picture-portrait.jpg');
  const tuned = b.tune(made, { brightness: 70, blur: 6 });
  assert.match(tuned.xml, /<picture src="picture.jpg" brightness="70%" blur="6dp">/);
  const p = read(tuned.xml).theme.info(false).picture;
  assert.equal(p.brightness, 70);
  assert.equal(p.blurDp, 6);
  const through = b.through(tuned, true);
  for (const sel of ['key', 'key.function', 'key.enter', 'key.space']) assert.equal(F.valueOf(through.xml, sel, 'fill'), 'picture(0dp, 100%, #66ffffff)', sel);
  read(through.xml);
  assert.equal(b.through(through, false).xml, tuned.xml, 'off: as it was, every key');
  assert.deepEqual([b.showsThrough(tuned.xml), b.showsThrough(through.xml)], [false, true]);
  // keys see-through by their colour, as a theme made from a picture has them
  const veiled = P.colors.ops.fromPictureAll(tuned, [[20, 30, 40]]);
  assert.equal(b.showsThrough(veiled.xml), true);
  const solid = b.through(veiled, false);
  assert.equal(b.showsThrough(solid.xml), false);
  assert.deepEqual(['light', 'dark'].map((v) => F.colors(solid.xml, v).key), ['#ffffff', '#000000'], 'off: the same colours, solid');
  assert.equal(b.showsThrough(b.setPicture(veiled, null).xml), false, 'no picture to show');
  const dropped = b.setPicture(through, null);
  for (const sel of ['key', 'key.function', 'key.enter', 'key.space']) assert.equal(F.valueOf(dropped.xml, sel, 'fill'), F.valueOf(nord, sel, 'fill'), 'no picture: ' + sel + ' its colour again');
  read(dropped.xml);
  const gone = b.setPicture(tuned, null);
  assert.equal(F.picture(gone.xml), null);
  assert.deepEqual(Object.keys(gone.files), []);
  assert.equal(F.valueOf(gone.xml, 'keyboard', 'fill'), '@background', 'the keyboard back to its colour');
  read(gone.xml);
});

test('the 背景 panel: the dark version\'s own picture written after the light one, read by its variant=, tuned and cut apart; the light one taken off takes it', () => {
  const b = P.background.ops;
  const pic = (n) => ({ type: 'png', src: new Uint8Array([n]), cuts: { portrait: { bytes: new Uint8Array([n + 1]), type: 'png', rect: [0, 0, 100, 50] } } });
  const light = b.setPicture({ xml: nord, files: {}, layouts: {} }, pic(1));
  assert.ok(b.darkPictureOffered(light.xml));
  assert.ok(!b.darkPictureOffered(nord), 'no light picture yet');
  assert.ok(!b.darkPictureOffered(P.colors.ops.dark(light, false).xml), 'no dark version');
  const both = b.setPicture(light, pic(5), 'dark');
  assert.ok(both.xml.indexOf('<picture src="picture.png"') < both.xml.indexOf('<picture variant="dark" src="picture-dark.png"'), 'light first, as ThemeWriter writes them');
  assert.deepEqual(F.picture(both.xml, 'dark'), { src: 'picture-dark.png', brightness: 100, blur: 0, cuts: { portrait: { file: 'picture-dark-portrait.png', rect: [0, 0, 100, 50] } } });
  assert.equal(F.picture(both.xml).src, 'picture.png');
  assert.deepEqual(Object.keys(both.files).sort(), ['picture-dark-portrait.png', 'picture-dark.png', 'picture-portrait.png', 'picture.png']);
  const r = read(both.xml);
  assert.deepEqual(r.warnings.map((w) => w.message).filter((m) => !m.includes('min-app')), [], 'the 0.6.3 note alone (the maker writes min-app on save)');
  const tuned = b.tune(both, { brightness: 60 }, 'dark');
  assert.equal(F.picture(tuned.xml, 'dark').brightness, 60);
  assert.equal(F.picture(tuned.xml).brightness, 100, 'the light one as it was');
  const cut = b.setCut(tuned, 'landscape', { bytes: new Uint8Array([9]), type: 'png', rect: [0, 0, 100, 30] }, 'dark');
  assert.equal(F.picture(cut.xml, 'dark').cuts.landscape.file, 'picture-dark-landscape.png');
  assert.equal(F.picture(cut.xml).cuts.landscape, undefined);
  read(cut.xml);
  const noDark = b.setPicture(cut, null, 'dark');
  assert.equal(noDark.xml, light.xml);
  assert.deepEqual(Object.keys(noDark.files).sort(), ['picture-portrait.png', 'picture.png']);
  const none = b.setPicture(cut, null);
  assert.equal(F.picture(none.xml), null);
  assert.equal(F.picture(none.xml, 'dark'), null, 'a dark one alone the app refuses');
  assert.deepEqual(Object.keys(none.files), []);
  read(none.xml);
  const off = P.colors.ops.dark(both, false);
  assert.equal(F.picture(off.xml, 'dark'), null, 'no dark version: no dark picture');
  assert.deepEqual(Object.keys(off.files).sort(), ['picture-portrait.png', 'picture.png']);
  read(off.xml);
  // hand-written dark first: each still found by its variant=, a light one put in before it
  const darkFirst = nord.replace('<style', '<picture variant="dark" src="d.png"/>\n  <picture src="l.png"/>\n  <style');
  assert.equal(F.picture(darkFirst).src, 'l.png');
  assert.equal(F.picture(darkFirst, 'dark').src, 'd.png');
  const onlyDark = nord.replace('<style', '<picture variant="dark" src="d.png"><cut orientation="portrait" file="d-p.png"/></picture>\n  <style');
  const added = F.setPicture(onlyDark, { src: 'l.png', brightness: 100, blur: 0, cuts: { portrait: { file: 'l-p.png', rect: null } } });
  assert.ok(added.xml.indexOf('src="l.png"') < added.xml.indexOf('src="d.png"'), added.xml);
  read(added.xml);
});

test('the crop is the biggest box of the keyboard\'s ratio, zoomed and moved inside the picture', () => {
  assert.deepEqual(F.cropRect(4000, 3000, 2), [0, 500, 4000, 2500]);
  assert.deepEqual(F.cropRect(1000, 3000, 2), [0, 1250, 1000, 1750]);
  assert.deepEqual(F.cropRect(4000, 3000, 2, 2, 0, 0), [0, 0, 2000, 1000], 'moved past the edge: kept inside');
  assert.deepEqual(F.cropRect(4000, 3000, 2, 2, 1, 1), [2000, 2000, 4000, 3000]);
  assert.deepEqual(P.background.ops.ratio(E, { w: 1080, h: 2340, density: 2.625, landscape: false }), 1080 / (Math.round(267 * 2.625) + 105), 'the bar, 40 dp, counted in');
});

test('the cascade check names the style the engine says each value comes from', () => {
  const x = F.setProp(F.setProp(nord, 'key.letter', 'fill', 'linear(90deg, #ff0000 0%, #0000ff 100%)'), 'qwerty/q:pressed', 'overlay', '#40000000');
  const r = read(x);
  const lineOf = (sel) => F.styles(x).find((s) => s.select === sel).line;
  const src = (key, part, pressed) => Object.fromEntries(E.sources('qwerty', r.theme, ENV, { widget: 'key', key, part, states: pressed ? ['pressed'] : [] }).sources.map((s) => [s.property, s.line]));
  assert.equal(src('q', null, false).fill, lineOf('key.letter'));
  assert.equal(src('q', null, false).radius, lineOf('key'));
  assert.equal(src('q', null, true).overlay, lineOf('qwerty/q:pressed'));
  assert.equal(src('w', null, true).overlay, lineOf('key:pressed'));
  assert.equal(src('enter', null, false).fill, lineOf('key.enter'));
  assert.equal(src('q', 'mark', false).color, lineOf('key mark, key shortcut'));
  assert.equal(src('q', 'label', false).color, lineOf('key'), 'inherited from the key');
  assert.deepEqual(E.sources('qwerty', r.theme, ENV, { widget: 'key', key: 'no-such-key' }).sources, []);
  assert.equal(E.sources('qwerty', r.theme, ENV, { widget: 'bar' }).ok, false);
  const rows = P.keys.ops.sources(E, F, { xml: x }, r.theme, 'qwerty', ENV, { key: 'q' });
  const fill = rows.find((row) => row.property === 'fill');
  assert.deepEqual(fill, { property: 'fill', value: 'linear(90deg, #ff0000 0%, #0000ff 100%)', select: 'key.letter', line: lineOf('key.letter') });
  for (const row of rows) assert.ok(F.styles(x).find((s) => s.line === row.line).attrs.some((a) => a[0] === row.property), row.property);
});

test('从背景图取色: see-through keys of the picture\'s lightness, text that reads on it, its most vivid colour the accent; the engine reads them', () => {
  const dark = P.colors.ops.fromPicture([[20, 30, 40], [30, 40, 50], [255, 51, 102]]);
  assert.equal(dark.accentKey, '#ff4b78', 'lightened till a word on it reads');
  assert.equal(dark.key, '#4d000000');
  assert.equal(dark.keyText, '#f1f3f4');
  const light = P.colors.ops.fromPicture([[240, 240, 230], [250, 250, 250], [200, 220, 120]]);
  assert.equal(light.key, '#66ffffff');
  assert.equal(light.keyText, '#202124');
  assert.equal(light.accentKeyText, '#202124', 'a light accent: dark text on it');
  assert.deepEqual(P.colors.ops.fromPicture([]), {});
  const made = P.colors.ops.many({ xml: nord, files: {}, layouts: {} }, dark, false);
  const r = read(made.xml);
  assert.equal(r.theme.info(false).colors.accentKey, '#ffff4b78');
  assert.equal(F.colors(made.xml, 'dark').accentKey, '#88c0d0', 'the light version shown: the dark one kept');
});


const PNG4 = new Uint8Array(Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVR4nGPQCFgARwzEcQC/wxGBfpfKIQAAAABJRU5ErkJggg==', 'base64'));

function sampleOf(p) {
  switch (p.kind) {
    case 'color': return '#ff123456';
    case 'dp': return Math.min(p.max ?? 24, Math.max(p.min ?? 0, 2));
    case 'percent': return Math.round(((p.min ?? 0) + (p.max ?? 100)) / 2);
    case 'ms': return Math.round(((p.min ?? 0) + (p.max ?? 600)) / 2);
    case 'choice': return p.options[p.options.length - 1][0];
    case 'flag': return false;
    case 'radius': return 6;
    case 'inset': return [1, 2, 3, 4];
    case 'twin': return [p.min + 10, p.min + 20];
    case 'border': return { width: 1, color: '#ff000000' };
    case 'shadow': return { dx: 0, dy: 1, blur: 2, color: '#33000000' };
    default: return null;
  }
}

test('栏, 弹出, 面板和窗口, 尺寸: every property each part offers, written as its form writes it, is one the engine reads there', () => {
  for (const id of ['bar', 'popup', 'window', 'size']) {
    const ops = P[id].ops;
    for (const part of ops.parts) {
      let d = { xml: nord, files: {}, layouts: {} };
      const props = part.props.filter((p) => sampleOf(p) != null);
      for (const p of props) d = ops.set(d, part.select, p.prop, p.kind, sampleOf(p), p);
      const r = read(d.xml);
      const said = r.warnings.filter((w) => /does nothing|not supported/.test(w.message) && props.some((p) => w.message.startsWith(p.prop + '=')));
      assert.deepEqual(said, [], id + ' ' + part.select);
      for (const p of props) assert.notEqual(F.valueOf(d.xml, part.select, p.prop), null, part.select + ' ' + p.prop);
    }
  }
});

test('the widgets\' values as theme.xml writes them: shortest radius and inset, a size of two orientations, null not set', () => {
  const T = (kind, v, o) => globalThis.YoumoPanels.text(F, kind, v, o);
  assert.equal(T('radius', [4, 4, 4, 4]), '4dp');
  assert.equal(T('inset', [2, 2, 2, 2]), '2dp');
  assert.equal(T('inset', [1, 2, 3, 4]), '1dp 2dp 3dp 4dp');
  assert.equal(T('dp', null), null);
  assert.deepEqual(F.parseInset('1dp 2dp 3dp 4dp'), [1, 2, 3, 4]);
  assert.deepEqual(F.parseRadius('1dp 2dp 3dp 4dp'), [1, 2, 3, 4]);
  assert.equal(F.parseRadius(F.radiusText([4, 4, 0, 0])).join(), '4,4,0,0');
  assert.equal(F.parseInset(F.insetText([1, 2, 3, 4])).join(), '1,2,3,4');
});

test('按键: a key image is a nine-slice fill the engine reads; one past the app\'s limits refused', () => {
  const L = globalThis.YoumoLib;
  const lim = { keyImageSide: 1024, keyImageBytes: 2097152 };
  const made = P.keys.ops.addKeyImage({ xml: nord, files: {}, layouts: {} }, L, lim, 'My Key.PNG', PNG4);
  assert.equal(made.file, 'key-my-key.png');
  assert.deepEqual(P.keys.ops.keyImages(made), ['key-my-key.png']);
  assert.throws(() => P.keys.ops.addKeyImage(made, L, { keyImageSide: 2, keyImageBytes: 99 }, 'a.png', PNG4), /太大/);
  assert.throws(() => P.keys.ops.addKeyImage(made, L, lim, 'a.png', new Uint8Array([1, 2, 3])), /不是/);
  const fill = { kind: 'image', file: made.file, insets: [1, 1, 1, 1], scale: 2, fallback: '#ff0000' };
  const d = P.keys.ops.fill(made, 'key.letter', fill);
  assert.deepEqual(F.parseFill(F.valueOf(d.xml, 'key.letter', 'fill')), fill);
  read(d.xml);
});

test('动效: each property written as the format writes it; whether this engine draws it is the engine\'s answer', () => {
  const ops = P.motion.ops;
  let d = { xml: nord, files: {}, layouts: {} };
  d = ops.set(d, 'key', 'transition', { ms: 120, easing: 'ease-out' });
  d = ops.set(d, 'preview', 'appear', { kind: 'rise', ms: 120 });
  assert.deepEqual(ops.parseTransition(F.valueOf(d.xml, 'key', 'transition')), { ms: 120, easing: 'ease-out' });
  assert.deepEqual(ops.parseAppear(F.valueOf(d.xml, 'preview', 'appear')), { kind: 'rise', ms: 120 });
  const r = E.readTheme(d.xml, null, null);
  assert.ok(r.ok, JSON.stringify(r.problems));
  const ok = ops.supported(E, nord);
  for (const p of ['transition', 'appear']) assert.equal(ok[p], !r.warnings.some((w) => w.message.startsWith(p + '= is not supported')), p);
  assert.equal(ops.sample(d.xml).appear.kind, 'rise');
  const L = globalThis.YoumoLib;
  assert.ok(ops.addEffectImage(d, L, 'Dot.png', PNG4).file.startsWith('effect-'));
  assert.throws(() => ops.addEffectImage(d, L, 'x.jpg', new Uint8Array([0xff, 0xd8, 0xff])));
});

test('动效: every MOTION property, each effect kind and a clamped value, written by the form, reads back as meant and is in its place for the engine', () => {
  const ops = P.motion.ops;
  const L = globalThis.YoumoLib;
  const base = ops.addEffectImage({ xml: nord, files: {}, layouts: {} }, L, 'Dot.png', PNG4);
  const file = base.file;
  const parse = { transition: ops.parseTransition, appear: ops.parseAppear, effect: ops.parseEffect };
  const rows = [
    ['transition', { ms: 120, easing: 'ease-out' }, { ms: 120, easing: 'ease-out' }],
    ['press-scale', 95, '95%'],
    ['press-sink', 1, '1dp'],
    ['appear', { kind: 'fade', ms: 200 }, { kind: 'fade', ms: 200 }],
    ['effect', { kind: 'none' }, { kind: 'none' }],
    ['effect', { kind: 'ripple-image', file, radius: 150, ms: 300 }, { kind: 'ripple-image', file, radius: 150, ms: 300 }],
    ['effect', { kind: 'particles', file, count: 40, spread: 99, ms: 400 }, { kind: 'particles', file, count: 12, spread: 64, ms: 400 }],
    ['effect', { kind: 'ripple-image', file, radius: 0, ms: 0 }, { kind: 'ripple-image', file, radius: 10, ms: 1 }],
    ['effect', { kind: 'ripple-image', file, radius: 999, ms: 300 }, { kind: 'ripple-image', file, radius: 200, ms: 300 }],
  ];
  for (const [prop, v, want] of rows) {
    const m = ops.MOTION.find((x) => x.prop === prop);
    for (const [select] of m.selects) {
      const d = ops.set(base, select, prop, v);
      const text = F.valueOf(d.xml, select, prop);
      assert.deepEqual(parse[prop] ? parse[prop](text) : text, want, prop + ' on ' + select);
      const r = E.readTheme(d.xml, null, null);
      assert.ok(r.ok, JSON.stringify(r.problems));
      // "not supported by this version" is this engine's answer (the panel greys the row); "does nothing" would be the form's mistake
      const said = r.warnings.filter((w) => w.message.startsWith(prop + '=') && /does nothing/.test(w.message));
      assert.deepEqual(said, [], prop + ' on ' + select);
    }
  }
});

test('信息: the name and <meta> written in place, taken out when emptied; a preview image the app takes', () => {
  const ops = P.info.ops;
  let d = { xml: nord, files: {}, layouts: {} };
  d = ops.meta(d, 'author', 'Me & you');
  d = ops.meta(d, 'version', '1.0');
  d = ops.name(d, 'my-nord');
  read(d.xml);
  assert.deepEqual(F.meta(d.xml), { author: 'Me & you', version: '1.0' });
  d = ops.meta(d, 'author', '');
  d = ops.meta(d, 'version', null);
  assert.deepEqual(F.meta(d.xml), {});
  const L = globalThis.YoumoLib;
  const withPreview = ops.preview(d, L, PNG4);
  assert.equal(F.meta(withPreview.xml).preview, 'preview.png');
  assert.ok('preview.png' in withPreview.files);
  read(withPreview.xml);
  const none = ops.preview(withPreview, L, null);
  assert.ok(!('preview.png' in none.files) && F.meta(none.xml).preview == null);
  assert.throws(() => ops.preview(d, L, new Uint8Array([0xff, 0xd8, 0xff])), /PNG 或 WebP/);
});

test('源码: styles the form does not know, comments and spacing are kept verbatim through every new panel\'s edits', () => {
  const hand = '  <!-- my own -->\n  <style select="key.letter , key.function"   fill="#010203"/>\n';
  const xml = nord.replace('</theme>', hand + '</theme>');
  let d = { xml, files: {}, layouts: {} };
  for (const id of ['bar', 'popup', 'window', 'size']) {
    const part = P[id].ops.parts[0];
    const p = part.props.find((x) => sampleOf(x) != null);
    d = P[id].ops.set(d, part.select, p.prop, p.kind, sampleOf(p), p);
  }
  d = P.motion.ops.set(d, 'key', 'transition', { ms: 100, easing: 'ease' });
  d = P.info.ops.meta(d, 'license', 'CC0');
  assert.ok(d.xml.includes(hand), 'the hand-written lines as they were');
  read(d.xml);
});

test('the picture changed in place: an attribute and a comment of the user\'s kept', () => {
  const xml = nord.replace('<style', '<picture src="a.png" rotation="0">\n    <!-- mine -->\n    <cut orientation="portrait" file="a.png" note="x"/>\n  </picture>\n  <style');
  const p = F.picture(xml);
  p.brightness = 80;
  p.cuts.portrait = { file: 'b.png', rect: [0, 0, 10, 5] };
  const out = F.setPicture(xml, p);
  const x = out.xml;
  assert.deepEqual(out.gone, [], 'a.png is still the picture\'s src=');
  assert.match(x, /rotation="0"/);
  assert.match(x, /<!-- mine -->/);
  assert.match(x, /note="x"/);
  assert.match(x, /file="b.png"/);
});

test('从背景图取色: one noisy pixel is not the accent; both versions each worked out for its own', () => {
  const ops = P.colors.ops;
  const greys = Array.from({ length: 50 }, () => [120, 120, 120]);
  assert.notEqual(ops.fromPicture(greys.concat([[255, 0, 0]])).accentKey, '#ff0000');
  const both = ops.fromPictureAll({ xml: F.withDark(nord, true), files: {}, layouts: {} }, [[20, 20, 20], [40, 40, 40]]);
  assert.deepEqual(F.variants(both.xml), ['light', 'dark']);
  assert.equal(F.colors(both.xml, 'light').key, '#8cffffff', 'a white veil on a black picture, as thick as dark ink needs');
  assert.equal(F.colors(both.xml, 'dark').key, '#4d000000');
  read(both.xml);
});

test('an uploaded key or effect image never overwrites a file: a name taken gets -2, one of no letters a name', () => {
  const L = globalThis.YoumoLib;
  const lim = { keyImageSide: 1024, keyImageBytes: 2097152 };
  const one = P.keys.ops.addKeyImage({ xml: nord, files: {}, layouts: {} }, L, lim, 'a.png', PNG4);
  const two = P.keys.ops.addKeyImage(one, L, lim, 'A.png', PNG4);
  assert.equal(two.file, 'key-a-2.png');
  assert.ok('key-a.png' in two.files);
  assert.equal(P.keys.ops.addKeyImage(one, L, lim, '按键.png', PNG4).file, 'key-image.png');
  const e1 = P.motion.ops.addEffectImage(one, L, '火花.png', PNG4);
  assert.equal(e1.file, 'effect-image.png');
  assert.equal(P.motion.ops.addEffectImage(e1, L, '星.png', PNG4).file, 'effect-image-2.png');
});

test('按键音: a sound goes in <sounds> after the icons, one per key, its old file gone; the last taken out takes <sounds> with it', () => {
  const s = P.sounds.ops;
  const wav = new Uint8Array(readFileSync(join(here, 'testdata', 'function.wav')));
  const ogg = new Uint8Array(readFileSync(join(here, 'testdata', 'space.ogg')));
  const icon = '\n  <icon name="star" src="star.svg"/>\n</theme>';
  let d = { xml: nord.replace('</theme>', icon), files: { 'star.svg': new TextEncoder().encode('<svg/>') }, layouts: {} };
  d = s.setSound(d, E, 'letter', 'Tap!.wav', wav);
  d = s.setSound(d, E, 'space', 'x.ogg', ogg);
  assert.deepEqual(F.sounds(d.xml), { letter: 'sound-letter.wav', space: 'sound-space.ogg' });
  assert.ok(d.xml.indexOf('<sounds>') > d.xml.indexOf('<icon '));
  const r = read(d.xml);
  assert.deepEqual(JSON.parse(JSON.stringify(r.theme.info(false).sounds)), [{ key: 'letter', src: 'sound-letter.wav' }, { key: 'space', src: 'sound-space.ogg' }]);
  d = s.setSound(d, E, 'letter', 'b.ogg', ogg);
  assert.equal(F.sounds(d.xml).letter, 'sound-letter.ogg');
  assert.ok(!('sound-letter.wav' in d.files));
  assert.throws(() => s.setSound(d, E, 'enter', 'a.mp3', wav), { message: '「a.mp3」名字的后缀不对：里面其实是 WAV' });
  // the suffix said in Chinese before the engine's English, the same words the picker says before reading
  assert.throws(() => s.setSound(d, E, 'enter', 'photo.png', PNG4), { message: 'photo.png 用不了：只能用 .ogg、.wav 或 .mp3' });
  assert.equal(s.soundRefused('photo.png'), '只能用 .ogg、.wav 或 .mp3');
  assert.equal(s.soundRefused('A.WAV'), null);
  d = s.removeSound(s.removeSound(d, 'letter'), 'space');
  assert.ok(!/<sounds?\b/.test(d.xml));
  assert.deepEqual(Object.keys(d.files), ['star.svg']);
  const later = F.setSound(F.setSound(nord, 'future', 'f.wav').xml, 'space', 's.ogg').xml;
  assert.deepEqual(F.removeSound(later, 'space').gone, ['s.ogg']);
  assert.match(F.removeSound(later, 'space').xml, /<sounds>\s*<sound key="future" src="f.wav"\/>\s*<\/sounds>/);
  const empty = F.setSound(nord.replace('</theme>', '  <sounds/>\n</theme>'), 'space', 's.ogg').xml;
  assert.match(empty, /<sounds>\s*<sound key="space" src="s.ogg"\/>\s*<\/sounds>/);
  assert.deepEqual(JSON.parse(JSON.stringify(read(empty).theme.info(false).sounds)), [{ key: 'space', src: 's.ogg' }]);
  let same = s.setSound({ xml: nord, files: {}, layouts: {} }, E, 'space', 'a.ogg', ogg);
  same = s.setSound(same, E, 'space', 'b.ogg', ogg);
  assert.deepEqual(Object.keys(same.files).filter((f) => f.startsWith('sound-space')), ['sound-space-2.ogg']);
  const extra = F.setSound(F.setSound(nord, 'space', 'a.ogg').xml.replace('src="a.ogg"', 'src="a.ogg" volume="50"'), 'space', 'b.ogg').xml;
  assert.match(extra, /<sound key="space" src="b.ogg" volume="50"\/>/);
  const twice = nord.replace('</theme>', '  <sounds>\n    <sound key="space" src="a.ogg"/>\n    <sound key="space" src="b.ogg"/>\n  </sounds>\n</theme>');
  assert.equal(F.sounds(F.setSound(twice, 'space', 'c.ogg').xml).space, 'c.ogg');
  const paired = F.setSound(nord.replace('</theme>', '  <sounds>\n    <sound key="space" src="a.ogg"></sound>\n  </sounds>\n</theme>'), 'space', 'b.ogg').xml;
  assert.match(paired, /<sound key="space" src="b.ogg"><\/sound>/);
  assert.deepEqual(JSON.parse(JSON.stringify(read(paired).theme.info(false).sounds)), [{ key: 'space', src: 'b.ogg' }]);
});

test('the 内缩 note names only the scene-only key rules with an inset that outrank the select= being edited', () => {
  const both = '<theme><style select="key" inset="2dp"/><style select="@compact key" inset="0dp 1dp"/>'
    + '<style select="@compact @landscape key" inset="0dp 2dp"/><style select="@landscape key" inset="1dp"/></theme>';
  const rows = [
    ['on key: every scene-only key rule with an inset wins in its scene', both, 'key', ['@compact key', '@compact @landscape key', '@landscape key']],
    ['on @landscape key: only the rule of more scenes than it outranks it', both, '@landscape key', ['@compact @landscape key']],
    ['on @compact key itself: the rule being edited is not named to itself', both, '@compact key', ['@compact @landscape key']],
    ['scene order and spacing do not matter', '<theme><style select=" @landscape  @compact key" inset="1dp"/></theme>', '@compact key', ['@landscape @compact key']],
    ['single quotes and inset before select= are read', "<theme><style inset='1dp' select='@compact key'/></theme>", 'key', ['@compact key']],
    ['a commented-out rule is not there', '<theme><!-- <style select="@compact key" inset="1dp"/> --></theme>', 'key', []],
    ['a scene rule without an inset does not take it', '<theme><style select="@compact key" fill="#fff"/></theme>', 'key', []],
    ['only the theme\'s own rules: one rule, one name', '<theme><style select="@compact key" inset="1dp"/></theme>', 'key', ['@compact key']],
    ['a picked key or class outranks or ties by its own rules: no note', both, 'qwerty/q', []],
    ['a class select=: no note', both, 'key.letter', []],
    ['no theme rules: no note', '<theme/>', 'key', []],
  ];
  for (const [why, xml, sel, want] of rows) assert.deepEqual(F.sceneInsets(xml, sel), want, why);
});

test('从背景图取色: each version by its own picture, a light one and a black dark one', () => {
  const ops = P.colors.ops;
  const nord = '<theme name="x" variants="light dark">\n  <colors>\n  </colors>\n  <colors variant="dark">\n  </colors>\n</theme>';
  const [white, black] = [[[250, 250, 250]], [[5, 5, 5]]];
  const xml = ops.fromPictureAll({ xml: nord, files: {}, layouts: {} }, white, null, black).xml;
  assert.equal(F.colors(xml, 'light').keyText, ops.fromPicture(white, false).keyText);
  assert.equal(F.colors(xml, 'dark').keyText, ops.fromPicture(black, true).keyText);
  assert.notEqual(F.colors(xml, 'light').keyText, F.colors(xml, 'dark').keyText);
  // a version with no picture of its own nor a light one's: the colours it has left alone, and a theme the app takes
  const theme = E.themeSource('nord');
  const dark = ops.fromPictureAll({ xml: theme, files: {}, layouts: {} }, [], null, black).xml;
  const [had, has] = [theme, dark].map((x) => F.colors(x, 'light'));
  for (const n of Object.keys(had)) assert.equal(has[n], had[n], n);
  assert.equal(F.colors(dark, 'dark').keyText, ops.fromPicture(black, true).keyText);
  read(dark);
});

test('a colour of a theme with both versions: one added in the dark one is in the light one too, one taken out of the light one leaves both', () => {
  const { set } = P.colors.ops;
  const of = (d) => ['light', 'dark'].map((v) => F.colors(d.xml, v).mine);
  const added = set({ xml: nord, files: {}, layouts: {} }, 'mine', '#808080', true);
  assert.deepEqual(of(added), ['#808080', '#808080']);
  read(added.xml);
  const darker = set(added, 'mine', '#111111', true);
  assert.deepEqual(of(darker), ['#808080', '#111111'], 'the light one\'s own stays');
  assert.deepEqual(of(set(darker, 'mine', null, true)), ['#808080', undefined]);
  const gone = set(darker, 'mine', null, false);
  assert.deepEqual(of(gone), [undefined, undefined]);
  read(gone.xml);
});

test('what a shadow may be, as the problems list says it, is what the engine takes', () => {
  const at = (blur) => E.readTheme(F.setProp(nord, 'key', 'shadow', '0dp 2dp ' + blur + 'dp #33000000'), null, null);
  const wrong = at(99);
  const { message } = globalThis.YoumoPanels.said.tidy(wrong.problems.map((p) => ({ level: 'error', line: 0, ...p })), F.setProp(nord, 'key', 'shadow', '0dp 2dp 99dp #33000000'))[0];
  const most = +/模糊也不超过 (\d+)dp/.exec(message)[1];
  assert.ok(at(most).ok && !at(most + 1).ok, message);
});

test('按键: an image whose name has spaces is one of the theme\'s; too many big ones are said before the save', () => {
  const { keyImages } = P.keys.ops;
  const { imageBudget } = globalThis.YoumoMaker;
  const png = (w, h) => { const b = new Uint8Array(33); b.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]); new DataView(b.buffer).setUint32(16, w); new DataView(b.buffer).setUint32(20, h); return b; };
  const fill = (xml, key, file) => F.setProp(xml, 'qwerty/' + key, 'fill', 'image(' + file + ', 1 1 1 1)');
  const d = { xml: fill(fill(nord, 'q', 'my key.png'), 'w', 'a & b.png'), files: { 'my key.png': png(1024, 1024), 'a & b.png': png(1024, 1024), 'other.png': png(1024, 1024) }, layouts: {} };
  read(d.xml);
  assert.deepEqual(keyImages(d), ['a & b.png', 'my key.png']);
  const lim = { boardImageBytes: 12 << 20 };
  assert.deepEqual(imageBudget(d, L, lim), [], '8 MB');
  const three = { ...d, xml: fill(fill(d.xml, 'e', 'other.png'), 'r', 'other.png') };
  assert.deepEqual(imageBudget(three, L, lim), [], '12 MB, one used twice counted once');
  const four = { ...three, xml: F.setProp(three.xml, 'key', 'effect', 'particles(p.png, 6, 420ms, 40dp)'), files: { ...d.files, 'p.png': png(200, 200) } };
  const said = imageBudget(four, L, lim);
  assert.equal(said.length, 1);
  assert.match(said[0].message, /12\.2 MB，超过 12 MB/);
  assert.deepEqual(globalThis.YoumoPanels.said.tidy(said, four.xml), said, 'as it is in the problems list');
});

test('a broken file of one opening repeated is read in no time, an unclosed tag ending at the next', () => {
  const size = 1 << 18;
  const t = Date.now();
  for (const s of ['<style ', '<style>', '<style "', "<style '\"", '<!--', '<!-- <style ', '<style a']) {
    const text = '<theme name="x">' + s.repeat(size / s.length);
    F.uncommented(text);
    F.elements(text, 'style');
    F.stickers(text);
  }
  F.elements('<style ' + 'a'.repeat(size) + '/>', 'style');
  assert.ok(Date.now() - t < 5000, (Date.now() - t) + ' ms');
  assert.deepEqual(F.elements('<style <style select="key" a="x<y>"/>', 'style').map((e) => [e.start, e.tag]), [[7, '<style select="key" a="x<y>"/>']]);
  assert.deepEqual(F.elements('<!-- <style/> --><style/><!-- <style/>', 'style').map((e) => e.start), [17, 30]);
  assert.deepEqual(F.elements('<style>a</style><style>b<style>c</style>', 'style').map((e) => [e.start, e.end]), [[0, 16], [16, 40], [24, 40]]);
});

test('a photo\'s keys read wherever they lie: the veil as thick as the worst of its pixels needs, in each version, the bar with them', () => {
  const ops = P.colors.ops;
  const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const both = { xml: F.setPicture(F.withDark(nord, true), { src: 'p.png', brightness: 100, blur: 0, cuts: { portrait: { file: 'c.png' } } }).xml, files: {}, layouts: {} };
  const reads = (xml, v, name, text, px) => {
    const c = F.colors(xml, v);
    const k = F.parseHex(c[name]);
    const on = rgb(k.rgb).map((x, i) => x * k.opacity / 100 + px[i] * (1 - k.opacity / 100));
    return ops.contrast(rgb(F.parseHex(c[text]).rgb), on);
  };
  const hard = [[0, 0, 0], [255, 255, 255], [128, 128, 128], [255, 0, 0], [0, 0, 255]];
  const made = ops.fromPictureAll(both, hard);
  for (const v of ['light', 'dark']) for (const [k, t] of [['key', 'keyText'], ['altKey', 'altKeyText'], ['spaceBar', 'keyText'], ['key', 'candidateText'], ['key', 'toolbarIcon']]) {
    for (const px of hard) assert.ok(reads(made.xml, v, k, t, px) >= 4.5, [v, k, px, reads(made.xml, v, k, t, px)].join());
    assert.ok(F.parseHex(F.colors(made.xml, v)[k]).opacity <= 65, 'the picture still seen through');
  }
  assert.equal(F.valueOf(made.xml, 'bar', 'fill'), '@key');
  read(made.xml);
  // put right later: the accent and a key's own colour stay, the keys' own see-through fills go
  let xml = F.setProp(F.setProp(made.xml, 'key', 'fill', 'picture(0dp, 100%, #66ffffff)'), 'qwerty/q', 'fill', '#ff0000');
  xml = F.setColor(F.setColor(xml, 'key', '#10ffffff', 'light'), 'accentKey', '#123456', 'light');
  const right = ops.readable({ xml, files: {}, layouts: {} }, { light: hard, dark: hard }).xml;
  assert.equal(F.colors(right, 'light').key, F.colors(made.xml, 'light').key);
  assert.equal(F.colors(right, 'light').accentKey, '#123456');
  assert.deepEqual([F.valueOf(right, 'key', 'fill'), F.valueOf(right, 'qwerty/q', 'fill')], ['@key', '#ff0000']);
  // the cover: one number for the keys of every version, their colours kept
  const thin = P.background.ops.setCover({ xml: right, files: {}, layouts: {} }, 20).xml;
  assert.deepEqual([P.background.ops.cover(thin, false), P.background.ops.cover(thin, true)], [20, 20]);
  assert.equal(F.parseHex(F.colors(thin, 'dark').key).rgb, '#000000');
  // colours written as expressions: the engine's of them thinned, one that is another key's left to follow it
  const bg = P.background.ops;
  const monet = { xml: E.themeSource('monet'), files: {}, layouts: {} };
  const drawn = (xml) => (v) => read(xml).theme.info(v === 'dark').colors;
  assert.equal(F.parseHex(F.colors(monet.xml, 'light').key), null);
  const veiled = bg.setCover(monet, 40, drawn(monet.xml)).xml;
  for (const v of ['light', 'dark']) {
    const [was, now] = [drawn(monet.xml)(v), drawn(veiled)(v)];
    assert.equal(bg.cover(veiled, v === 'dark', drawn(veiled)), 40);
    for (const n of ['key', 'altKey', 'spaceBar']) assert.deepEqual(F.parseHex(now[n]), { rgb: F.parseHex(was[n]).rgb, opacity: 40 }, v + ' ' + n);
  }
  assert.equal(bg.setCover(monet, 40), monet, 'nothing to thin: the keys keep their see-through fill');
});

test('the accent a photo gives, and the one a theme has when it is put right, is one its Return key reads on', () => {
  const ops = P.colors.ops;
  const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(-6).slice(i - 1, i + 1), 16));
  const reads = (c) => ops.contrast(rgb(c.accentKeyText), rgb(c.accentKey));
  const photo = { xml: F.setPicture(nord, { src: 'p.png', brightness: 100, blur: 0, cuts: { portrait: { file: 'c.png' } } }).xml, files: {}, layouts: {} };
  for (const px of [[56, 142, 60], [229, 57, 53], [104, 140, 60]]) {
    for (const dark of [false, true]) {
      const c = ops.fromPicture([px], dark);
      assert.ok(reads(c) >= 4.8, px + ': ' + c.accentKey + ' ' + reads(c));
      const [r, g, b] = rgb(c.accentKey);
      assert.equal([r, g, b].indexOf(Math.max(r, g, b)), px.indexOf(Math.max(...px)), 'the photo\'s colour still');
    }
    // one made before: the accent as the photo had it, white on it
    let xml = ops.fromPictureAll(photo, [px]).xml;
    xml = F.setColor(F.setColor(xml, 'accentKey', '#' + px.map((v) => v.toString(16).padStart(2, '0')).join('')), 'accentKeyText', '#ffffff');
    const right = ops.readable({ xml, files: {}, layouts: {} }, { light: [px], dark: [px] }).xml;
    assert.ok(reads(F.colors(right, 'light')) >= 4.8, px + ' put right');
  }
  // the words' colour alone where that is enough; an accent worked out from another colour is put right too
  const set = (accent, text) => ops.readable({ xml: F.setColor(F.setColor(photo.xml, 'accentKey', accent), 'accentKeyText', text), files: {}, layouts: {} }, { light: [[90, 90, 90]], dark: [] }, () => ({ accentKey: accent[0] === '@' ? '#388e3c' : accent, accentKeyText: text })).xml;
  assert.deepEqual([F.colors(set('#ffee00', '#ffffff'), 'light').accentKey, F.colors(set('#ffee00', '#ffffff'), 'light').accentKeyText], ['#ffee00', '#202124']);
  assert.ok(reads(F.colors(set('@mine', '#ffffff'), 'light')) >= 4.8);
});

test('a theme without its words: every text and icon see-through, the rest of the source as it was', () => {
  const x = F.setProp(F.setProp(nord, 'key.letter', 'color', '#ff0000'), 'qwerty/q', 'icon-color', '@key');
  const bare = F.wordless(x);
  const info = read(bare).theme.info(true).colors;
  assert.deepEqual([info.keyText, info.candidateText, info.toolbarIcon], ['#00000000', '#00000000', '#00000000']);
  assert.deepEqual([F.valueOf(bare, 'key.letter', 'color'), F.valueOf(bare, 'qwerty/q', 'icon-color')], ['#00000000', '#00000000']);
  assert.equal(info.key, read(x).theme.info(true).colors.key);
});

test('a cut made again lies as the picture does now: an old rotation goes, one not touched stays', () => {
  const x = F.setPicture(nord, { src: 'p.png', brightness: 100, blur: 0, cuts: { portrait: { file: 'a.png' }, landscape: { file: 'b.png' } } }).xml.replace('orientation="portrait"', 'orientation="portrait" rotation="90"').replace('orientation="landscape"', 'orientation="landscape" rotation="180"');
  const d = P.background.ops.setCut({ xml: x, files: {}, layouts: {} }, 'portrait', { bytes: new Uint8Array(1), type: 'png', rect: [0, 0, 1, 1] });
  assert.ok(!/rotation="90"/.test(d.xml) && /rotation="180"/.test(d.xml));
  assert.equal(P.background.ops.tune({ xml: x, files: {}, layouts: {} }, { blur: 2 }).xml.match(/rotation=/g).length, 2);
});

test('the problems in Chinese: a mistake once, whatever it leaves broken after it, with the control it is put right by', () => {
  const x = E.themeSource('material');
  const add = (s) => x.replace('</theme>', s + '\n</theme>');
  const said = (xml) => { const r = E.readTheme(xml, null, null); return globalThis.YoumoPanels.said.tidy([...(r.problems || []), ...(r.warnings || [])].map((p) => ({ level: 'error', line: 0, ...p })), xml); };
  const one = (xml, re, to) => {
    const got = said(xml);
    assert.equal(got.length, 1, JSON.stringify(got.map((p) => p.message)));
    assert.match(got[0].message, re);
    assert.doesNotMatch(got[0].message, / is | not |引擎/);
    for (const [k, v] of Object.entries(to || {})) assert.equal(got[0][k], v, k);
  };
  one(add('<style select="@landscape qwerty/q:pressed" radius="40dp"/>'), /26 键的 q（横屏时、按下）的圆角写的是「40dp」.*24dp/, { prop: 'radius', select: '@landscape qwerty/q:pressed' });
  one(x.replace(/name="key" value="[^"]*"/, 'name="key" value="red"'), /「字母键底色」（key）写的是「red」/, { color: 'key' });
  one(x.replace('value="#ffffff"', 'value="red"'), /「回车键的字」/, { color: 'accentKeyText' });
  one(x.replace('value="@altKeyText"', 'value="@nope"'), /没有这个颜色/, { color: 'keyHint' });
  one(x.replace(/<color name="keyText"[^>]*>/, ''), /^缺颜色「字母键的字」（keyText）$/, { color: 'keyText' });
  one(x.replace(/<color name="(keyText|divider)"[^>]*>/g, ''), /^缺颜色「字母键的字」（keyText）、「[^」]+」（divider）$/, { color: 'keyText' });
  // many missing: one short line, and the names for 用默认颜色补上, which puts the built-in's back in each version
  const three = x.replace(/<color name="(keyText|divider|bar)"[^>]*>/g, '');
  one(three, /^缺 3 个颜色（「[^」]+」、「[^」]+」等）$/);
  assert.deepEqual(said(three)[0].missing.slice().sort(), ['bar', 'divider', 'keyText']);
  const filled = globalThis.YoumoPanels.find((p) => p.id === 'colors').ops.defaults({ xml: three, files: {}, layouts: {} }, E, said(three)[0].missing);
  assert.deepEqual(said(filled.xml), []);
  assert.equal(F.colors(filled.xml, 'light').keyText, F.colors(x, 'light').keyText);
  // the engine's words for a wrong head never shown as they are
  one(x.replace('xmlns="https://youmo-ime/theme/4"', 'xmlns="x"'), /^开头那一行不是 4\.0 主题的写法/);
  assert.match(said(x.replace(' variants="light dark"', ''))[0].message, /^开头那一行没写有哪几版/);
  // several on a line, a tag over two lines: the one with the mistake, or none named
  one(x.replace(/>\s*<color /g, '><color ').replace(/name="key" value="[^"]*"/, 'name="key" value="red"'), /「字母键底色」（key）写的是「red」/, { color: 'key' });
  one(add('<style select="popup" radius="2dp"/><style select="key.enter" radius="40dp"/>'), /^回车的圆角写的是「40dp」/, { select: 'key.enter' });
  one(add('<style\n  select="key.enter"\n  radius="40dp"/>'), /^回车的圆角写的是「40dp」/, { select: 'key.enter' });
  one(add('<style select="popup" radius="40dp"/><style select="key.enter" radius="40dp"/>'), /^一条样式的圆角写的是「40dp」/, { select: undefined });
  one(add('<style select="zhuyin/\\," radius="40dp"/>'), /^注音的 ,的圆角/);
  one(add('<sounds><sound key="space"/></sounds>'), /按键音少了文件/);
  const single = (keys) => add('<sounds><sound key="keys" src="a.wav">' + keys + '</sound></sounds>');
  one(single('<key select="qwerty/a"/>'), /单个按键的声音少了文件/);
  one(single('<key select="@dark qwerty/a" src="a.wav"/>'), /单个按键的声音里「@dark qwerty\/a」只能写是哪个键/, { tab: 'sounds' });
  one(single('<key select="qwerty/a" src="a.wav"/>'.repeat(257)), /单个按键的声音超过 256 条/, { tab: 'sounds' });
  one(add('<style select="frame" radius="4dp 5dp 6dp 7dp"/>'), /悬浮外框的圆角.*四个角/);
  one(add('<pet><state name="idle" sheet="a.jpg"/></pet>'), /宠物/);
  const words = (message) => globalThis.YoumoPanels.said.tidy([{ level: 'error', line: 0, message }], x)[0].message;
  for (const m of ['a.mp3: over 256 KB', 'a.wav: no data chunk', 'a.ogg: Ogg Opus is not taken: Ogg Vorbis, WAV or MP3', 'a.mp3: over 2000 ms long (3100 ms)', 'a.png: not .ogg, .wav or .mp3',
    'a.mp3: its extension and its content differ (it is wav)', 'a.wav: 6 channels: 1 or 2 taken', 'a.wav: 96000 Hz: 8000–48000 Hz taken', '<pet> left out: the state idle is given twice', '<pet> left out: over 256 frames in all',
    "tint= is a PNG's or WebP's: an SVG is drawn in icon-color"]) assert.doesNotMatch(words(m).replace(/\b(a\.\w+|OGG|Vorbis|Opus|WAV|MP3|PNG|WebP|SVG|KB|Hz|tint|App)\b/gi, ''), /[A-Za-z]{3,}/, m + ' → ' + words(m));
  one(add('<style select="key" raduis="4dp"/>'), /「raduis」.*拼错/);
  one(add('<style select="kye" radius="4dp"/>'), /「kye」/);
  one(add('<style select="key"/>'), /什么也没设/);
  one(add('<style select=key/>'), /引号/);
  one(x.replace('</colors>', '</color>'), /<\/color>/);
  one(add('<foo/>'), /不能有 <foo>/);
  one(x.replace(/name="material"/, 'name=""'), /主题名/, { tab: 'info' });
  // two mistakes are two; the page's own sentences stay as they are
  assert.equal(said(add('<style select="key" radius="40dp"/>\n<style select="key" depth="90dp #000000"/>')).length, 2);
  const own = [{ level: 'warning', line: 0, message: '按键上的字可能不易看清（浅色版）' }];
  assert.deepEqual(globalThis.YoumoPanels.said.tidy(own, x), [{ ...own[0], color: 'keyText' }]);
  // a message the page has no words for: plain words shown, the engine's kept as raw (the line's tooltip)
  for (const [line, text] of [[1, '这一行有一处写得不对，到源码里看'], [0, '主题里有一处写得不对，到源码里看']]) {
    const unknown = globalThis.YoumoPanels.said.tidy([{ level: 'warning', line, message: 'something new' }], x)[0];
    assert.equal(unknown.message, text);
    assert.equal(unknown.raw, 'something new');
  }
  // an icon's file refused: which, and why, as saveProblems says it
  const files = { 'my icon.svg': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle r="4"/></svg>', 'b.svg': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h4v4z" onclick="x"/></svg>', 'c.svg': '<html/>' };
  const FORMAT = { limits: { iconBytes: 65536, entries: 64, fileBytes: 1 << 25, totalBytes: 1 << 26 } };
  const doc = { xml: add('<icon name="undo" src="my icon.svg"/><icon name="voice" src="b.svg"/><icon name="emoji" src="c.svg"/>'), files: Object.fromEntries(Object.entries(files).map(([n, t]) => [n, new TextEncoder().encode(t)])), layouts: {} };
  const bad = globalThis.YoumoPanels.said.tidy(globalThis.YoumoMaker.saveProblems(E, L, FORMAT, doc), doc.xml);
  assert.deepEqual(bad.map((p) => [p.tab, p.message]), [['text', '图标「my icon.svg」用不了：里面有 <circle>，图标只能用 <svg>、<g>、<path>'], ['text', '图标「b.svg」用不了：<path> 上不能写 onclick='], ['text', '图标「c.svg」用不了：不是 SVG']]);
  // every board has its name
  for (const b of globalThis.YoumoMaker.BOARDS) assert.ok(globalThis.YoumoPanels.said.BOARD[b], b);
  assert.equal(globalThis.YoumoPanels.said.sound('a.wav: over 1000 ms long (1300 ms)'), '「a.wav」太长，最多 1 秒');
});

test('a select= read back into the choosers that wrote it; one they cannot make is null', () => {
  const { parse } = globalThis.YoumoPanels.find((p) => p.id === 'keys');
  for (const c of [
    { range: 'all' }, { range: 'letter', scene: 'landscape' }, { range: 'picked', board: 'qwerty', keys: ['q'], state: 'pressed' }, { range: 'picked', board: 'zhuyin', keys: ['1', 'q'], part: 'icon' },
    { range: 'role', role: 'backspace', im: 'pinyin' }, { range: 'class', board: 'zhuyin', group: 'final' }, { range: 'board', board: 'nine' },
  ]) {
    const written = F.selector(c);
    const back = parse(written);
    assert.ok(back, written);
    assert.equal(F.selector(back), written);
  }
  for (const s of ['bar', 'key, popup', 'qwerty/q, nine/q', '@landscape @dark key', '@nope key', 'key:first', 'kye', 'qwerty/q:pressed, qwerty/w', '@landscape qwerty/q, qwerty/w', 'qwerty/q icon, qwerty/w label']) assert.equal(parse(s), null, s);
});

test('a colour worked out from another, in words', () => {
  const said = (v) => globalThis.YoumoPanels.expression(F, v);
  assert.deepEqual(['@key', '@mine', 'darker(@key, 8%)', 'lighter(@bar, 5%)', 'alpha(@keyText, 40%)', 'mix(@key, @bar, 50%)', 'system(primary, #6750a4)', 'follow', 'darker(lighter(@key, 1%), 2%)'].map(said),
    ['跟「字母键底色」走', '跟「mine」走', '比「字母键底色」深 8%', '比「候选栏底色」浅 5%', '「字母键的字」，不透明度 40%', '「字母键底色」和「候选栏底色」混在一起', '跟手机的主题色走', '跟键盘底色走', '算出来的颜色']);
  // every colour the form lists has its words
  for (const [, names] of F.COLOR_GROUPS) for (const n of names) assert.match(F.COLOR_LABEL[n] || '', /[\u4e00-\u9fff]/, n);
});

test('what the page writes itself on saving is no problem to be told', () => {
  const said = globalThis.YoumoPanels.said.tidy([{ level: 'warning', message: 'the theme uses what 0.6.3 added: say min-app="0.6.3"', line: 1 }], '<theme name="a">');
  assert.deepEqual(said, []);
});

test('a key put back as its kind, its look given to others', () => {
  const xml = BASE.replace('<color name="key" value="#ffffff"/>', '<color name="key" value="#ffffff"/>\n    <color name="x" value="#112233"/>') + `
  <style select="key" fill="@key"/>
  <style select="qwerty/q, qwerty/w" radius="9dp"/>
  <style select="@dark qwerty/q:pressed" fill="#000000"/>
  <style select="qwerty/q label" color="@x"/>
  <style select="qwerty/e" fill="image(key-e.png, 1 1 1 1, 1x)"/>
</theme>`;
  const own = P.keys.ops;
  const d = { xml, files: { 'key-e.png': new Uint8Array(1) }, layouts: {} };
  const styles = (o) => F.styles(o.xml).slice(3).map((s) => s.select + ' ' + s.attrs.map((a) => a.join('=')).join(' '));
  assert.equal(own.hasOwn(d, 'qwerty', 'q'), true);
  assert.equal(own.hasOwn(d, 'qwerty', 'r'), false);
  const plain = own.plain(d, 'qwerty', ['q']);
  assert.deepEqual(styles(plain), ['key fill=@key', 'qwerty/w radius=9dp', 'qwerty/e fill=image(key-e.png, 1 1 1 1, 1x)']);
  // the old look of a key that takes another's goes, and the image only it named
  // what each has in the end: e's kind has no border
  const set = (x, k, p) => F.styles(x.xml).filter((s) => F.selectors(s.select).includes('qwerty/' + k)).flatMap((s) => s.attrs).filter(([n]) => n === p).map(([, v]) => v).pop();
  const look = (x) => (k) => ({ radius: set(x, k, 'radius') || '4dp', border: set(x, k, 'border') || (k === 'e' ? null : '1dp #000000') });
  const copied = own.copyLook(d, 'qwerty', 'q', ['e', 'w'], look);
  assert.deepEqual(styles(copied).slice(0, 10), ['key fill=@key', 'qwerty/q radius=9dp', 'qwerty/e radius=9dp border=1dp #000000', 'qwerty/w radius=9dp', ...['q', 'e', 'w'].map((k) => '@dark qwerty/' + k + ':pressed fill=#000000'), ...['q', 'e', 'w'].map((k) => 'qwerty/' + k + ' label color=@x')]);
  assert.deepEqual(Object.keys(copied.files), []);
  // every range the page has of these keys is left alone
  const ranges = { xml: xml.replace('<style select="key" fill="@key"/>', '<style select="qwerty/*, */q, key.letter" fill="@key"/>'), files: {}, layouts: {} };
  assert.ok(styles(own.plain(ranges, 'qwerty', ['q'])).includes('qwerty/*, */q, key.letter fill=@key'));
});

test('a look copied: from any kind to any kind, as often as wished, whatever the style it comes from; keys named by a sign', () => {
  const own = P.keys.ops;
  const doc = (xml) => ({ xml, files: {}, layouts: {} });
  const look = (board) => (x) => own.looks(E, x, board, ENV);
  const plain = doc(E.themeSource('material'));
  const once = own.copyLook(plain, 'qwerty', 'q', ['backspace', 'enter'], look('qwerty'));
  read(once.xml);
  const face = (d, k, board = 'qwerty') => own.looks(E, d, board, ENV)(k);
  assert.deepEqual(face(once, 'backspace'), face(plain, 'q'));
  assert.deepEqual(face(once, 'enter'), face(plain, 'q'));
  assert.equal(own.copyLook(once, 'qwerty', 'q', ['backspace', 'enter'], look('qwerty')).xml, once.xml, 'copied twice');
  // a wider style's look goes with it, over one of the same kind; a plain key's clears it
  const red = doc(F.setProp(plain.xml, '*/backspace', 'fill', '#ff0000'));
  assert.equal(face(own.copyLook(red, 'qwerty', 'backspace', ['shift'], look('qwerty')), 'shift').fill, '#ff0000');
  assert.equal(face(own.copyLook(red, 'qwerty', 'shift', ['backspace'], look('qwerty')), 'backspace').fill, '@altKey');
  const framed = doc(F.setProp(plain.xml, 'key.function', 'depth', '2dp'));
  assert.deepEqual([undefined, '0dp'], [face(framed, 'q').depth, face(own.copyLook(framed, 'qwerty', 'q', ['shift'], look('qwerty')), 'shift').depth]);

  // a round key given a square one's look is square
  const round = doc(F.setProp(plain.xml, '*/backspace', 'shape', 'circle'));
  assert.deepEqual([undefined, 'rect'], [face(round, 'q').shape, face(own.copyLook(round, 'qwerty', 'q', ['backspace'], look('qwerty')), 'backspace').shape]);

  const signs = [',', '.', '/', ';', '-'];
  const green = doc(F.setProp(plain.xml, 'zhuyin/q', 'fill', '#00ff00'));
  const all = own.copyLook(green, 'zhuyin', 'q', signs, look('zhuyin'));
  const r = read(all.xml);
  assert.deepEqual(r.warnings, []);
  for (const k of signs) {
    assert.equal(face(all, k, 'zhuyin').fill, '#00ff00', k);
    assert.ok(own.hasOwn(all, 'zhuyin', k), k);
    assert.ok(!own.hasOwn(own.plain(all, 'zhuyin', [k]), 'zhuyin', k), k);
  }
  assert.equal(own.plain(all, 'zhuyin', signs).xml, green.xml);
  // several in one select=
  const list = F.selector({ range: 'picked', board: 'zhuyin', keys: [',', 'q', '.'] });
  const some = doc(F.setProp(plain.xml, list, 'fill', '#00ff00'));
  assert.deepEqual([',', 'q', '.', '/'].map((k) => own.hasOwn(some, 'zhuyin', k)), [true, true, true, false]);
  assert.deepEqual(P.keys.parse(list).keys, [',', 'q', '.']);
});

test("a look copied keeps to its scene: what a key has in one alone is not every scene's, whatever the preview is on", () => {
  const own = P.keys.ops;
  const xml = E.themeSource('material');
  for (const [scene, env] of [['@dark', { dark: true }], ['@landscape', { landscape: true }], ['@im=english', { input: { field: 'text', ime: 'english' } }], ['@im=pinyin', {}], ['@flat', { flat: true }]]) {
    const e = { ...ENV, ...env };
    const copy = (x) => own.copyLook({ xml: x, files: {}, layouts: {} }, 'qwerty', 'backspace', ['w'], (y) => own.looks(E, y, 'qwerty', e));
    // set on every keyboard's
    const wide = copy(F.setProp(xml, scene + ' */backspace', 'fill', '#ff0000'));
    assert.equal(F.valueOf(wide.xml, 'qwerty/w', 'fill'), '@altKey', scene);
    // set on this one: copied with its scene
    const alone = copy(F.setProp(xml, scene + ' qwerty/backspace', 'fill', '#ff0000'));
    assert.equal(F.valueOf(alone.xml, 'qwerty/w', 'fill'), '@altKey', scene);
    assert.equal(F.valueOf(alone.xml, scene + ' qwerty/w', 'fill'), '#ff0000', scene);
    read(alone.xml);
  }
});

test('every icon the app draws has a word in Chinese', () => {
  const groups = JSON.parse(readFileSync(join(here, '..', 'generated', 'youmo-bar-icons.json'), 'utf8')).groups;
  for (const n of new Set(Object.values(groups).flat())) assert.notEqual(globalThis.YoumoPanels.iconLabel(n), n, n);
});

test('按键音 of single keys: one file for keys that share it, the five kinds left alone, the last taken out takes its <sound> with it', () => {
  const s = P.sounds.ops;
  const wav = new Uint8Array(readFileSync(join(here, 'testdata', 'function.wav')));
  const ogg = new Uint8Array(readFileSync(join(here, 'testdata', 'space.ogg')));
  let d = s.setSound({ xml: nord, files: {}, layouts: {} }, E, 'letter', 't.ogg', ogg);
  d = s.setKeySounds(d, E, [{ selects: ['qwerty/a', 'qwerty/s'], name: 'c4.wav', bytes: wav }, { selects: ['number/\\.'], name: 'c5.wav', bytes: wav.slice() }]);
  assert.deepEqual(Object.keys(d.files).sort(), ['sound-a.wav', 'sound-letter.ogg']);
  assert.match(d.xml, /<sound key="letter" src="sound-letter.ogg"\/>\n    <sound key="keys" src="sound-a.wav">\n      <key select="qwerty\/a, qwerty\/s, number\/\\\." src="sound-a.wav"\/>\n    <\/sound>\n  <\/sounds>/);
  const r = read(d.xml);
  assert.deepEqual(r.warnings || [], []);
  assert.deepEqual(JSON.parse(JSON.stringify(r.theme.info(false).keySounds)), [
    { select: ['qwerty/a', 'qwerty/s', 'number/\\.'], src: 'sound-a.wav' }]);
  // another for one of them; the file stays for the rest, and goes with the last
  d = s.setKeySounds(d, E, [{ selects: ['qwerty/a'], name: 'x.ogg', bytes: ogg }]);
  assert.deepEqual(F.keySounds(d.xml).map((k) => k.select + ' ' + k.src), ['qwerty/s sound-a.wav', 'number/\\. sound-a.wav', 'qwerty/a sound-letter.ogg']);
  d = s.removeKeySound(d, ['qwerty/s', 'number/\\.']);
  assert.deepEqual(Object.keys(d.files), ['sound-letter.ogg']);
  assert.equal(F.sounds(d.xml).keys, 'sound-letter.ogg');
  d = s.removeKeySound(d, ['qwerty/a']);
  assert.deepEqual(F.sounds(d.xml), { letter: 'sound-letter.ogg' });
  assert.ok(d.files['sound-letter.ogg']);
  // a file refused: nothing changed, and why
  assert.throws(() => s.setKeySounds(d, E, [{ selects: ['qwerty/a'], name: 'a.wav', bytes: wav }, { selects: ['qwerty/b'], name: 'b.wav', bytes: ogg }]), { message: '「b.wav」名字的后缀不对：里面其实是 OGG' });
  // written by hand: a key in a list goes out of it alone, a wider selector stays
  const hand = nord.replace('</theme>', '  <sounds>\n    <sound key="keys" src="a.wav">\n      <!-- mine -->\n      <key select="qwerty/a, k18/as" src="a.wav"/>\n      <key select="*/shift" src="b.wav"/>\n    </sound>\n  </sounds>\n</theme>');
  const cut = F.setKeySound(hand, ['qwerty/a'], null);
  assert.deepEqual(cut.gone, []);
  assert.match(cut.xml, /<!-- mine -->\n      <key select="k18\/as" src="a.wav"\/>\n      <key select="\*\/shift" src="b.wav"\/>/);
  assert.deepEqual(F.setKeySound(cut.xml, ['k18/as'], null).gone, ['a.wav']);
  assert.equal(F.sounds(F.setKeySound(cut.xml, ['k18/as'], null).xml).keys, 'b.wav');
  // an older app's export: the <sound> with no <key>
  assert.match(F.setKeySound(nord.replace('</theme>', '  <sounds>\n    <sound key="keys" src="a.wav"/>\n  </sounds>\n</theme>'), ['qwerty/a'], 'n.wav').xml,
    /<sound key="keys" src="n.wav">\n      <key select="qwerty\/a" src="n.wav"\/>\n    <\/sound>/);
  // a closing tag may have a space in it
  const spaced = F.setKeySound(hand.replace('</sound>', '</sound >').replace('</sounds>', '</sounds\n>'), ['qwerty/b'], 'c.wav').xml;
  assert.match(spaced, /src="b.wav"\/>\n      <key select="qwerty\/b" src="c.wav"\/>\n    <\/sound>\n  <\/sounds\n>/);
  assert.deepEqual(read(spaced).warnings || [], []);
  assert.match(F.setSound(hand.replace('</sounds>', '</sounds >'), 'letter', 't.wav').xml, /<sound key="letter" src="t.wav"\/>\n  <\/sounds >/);
  // one with what only a later app knows is not another key's
  const later = hand.replace('src="a.wav"/>', 'src="a.wav" pitch="2"/>');
  assert.match(F.setKeySound(later, ['qwerty/b'], 'a.wav').xml, /<key select="qwerty\/a, k18\/as" src="a.wav" pitch="2"\/>[^]*<key select="qwerty\/b" src="a.wav"\/>/);
});

test('按键音 written into <sounds> with nothing between its end and the next tag', () => {
  const tight = nord.replace(/\s*<\/theme>\s*$/, '<sounds><sound key="space" src="s.wav"/></sounds></theme>');
  for (const xml of [F.setSound(tight, 'letter', 't.wav').xml, F.setKeySound(tight, ['qwerty/a'], 't.wav').xml]) {
    assert.equal(read(xml).ok, true, xml.slice(-200));
    assert.match(xml, /src="t.wav"[^]*<\/sounds><\/theme>$/);
  }
  const keyed = F.setKeySound(tight, ['qwerty/a'], 't.wav').xml.replace(/<\/sound>\s*<\/sounds>/, '</sound></sounds>');
  const two = F.setKeySound(keyed, ['qwerty/s'], 'u.wav').xml;
  assert.equal(read(two).ok, true, two.slice(-300));
  assert.equal(F.keySounds(two).length, 2);
});

test('按键音 of more keys than the app takes <key>s: one file for 300 of them is one', () => {
  let xml = nord;
  for (let i = 0; i < 300; i++) xml = F.setKeySound(xml, ['qwerty/k' + i], 'a.wav').xml;
  assert.equal(read(xml).ok, true);
  assert.equal(F.keySounds(xml).length, 300);
});

test('按键音 files matched to keys by name: the key\'s name, its letter, its kind', () => {
  const keys = [{ id: 'a', label: 'A' }, { id: 'l1', label: '、' }, { id: 'shift', role: 'shift' }, { id: 'return', role: 'return', label: '换行' }];
  const to = (n) => (P.sounds.ops.keyFor(n, keys) || {}).id;
  assert.deepEqual(['A.WAV', 'shift.ogg', '换行.mp3', 'c4.wav', '、.wav'].map(to), ['a', 'shift', 'return', undefined, 'l1']);
});

test('工具栏按钮 each has an icon size of its own: set on several at once, shown back, taken off, and the app reads it', () => {
  const bar = P.bar;
  const d0 = { xml: nord, files: {}, layouts: {} };
  const F = globalThis.YoumoForm;
  const of = (d) => { const l = E.looks(read(d.xml).theme, ENV); assert.ok(l.ok); return l.looks.toolbar; };
  assert.deepEqual([of(d0).iconPercent, of(d0).iconPercents], [100, {}]);
  const all = bar.ops.setToolSize(d0, F, [''], '', 120);
  const two = bar.ops.setToolSize(all, F, ['emoji', 'toolbar-expand'], '', 140);
  assert.equal(F.valueOf(two.xml, 'toolbar/emoji', 'height'), '140%');
  assert.deepEqual([of(two).iconPercent, of(two).iconPercents], [120, { emoji: 140, 'toolbar-expand': 140, 'toolbar-collapse': 140 }]);
  assert.deepEqual(read(two.xml).warnings.filter((w) => /toolbar|min-app/.test(w.message)), [], 'nothing to warn of, no newer app asked for');
  const back = bar.ops.setToolSize(two, F, ['emoji', 'toolbar-expand', ''], '', null);
  assert.deepEqual([of(back).iconPercent, of(back).iconPercents], [100, {}]);
  assert.equal(E.looks(read(bar.ops.setToolSize(d0, F, ['emoji'], 'landscape', 80).xml).theme, Object.assign({}, ENV, { landscape: true })).looks.toolbar.iconPercents.emoji, 80);
  const off = { ...d0, xml: d0.xml.replace('</theme>', '<style select="toolbar/key-sound-off" height="140%"/></theme>') };
  assert.deepEqual(of(bar.ops.setToolSize(off, F, ['key-sound'], '', 90)).iconPercents, { 'key-sound': 90, 'key-sound-off': 90 }, 'one slider, both states');
  // tapped in the preview: alone, with more, dropped; the last one stays
  bar.takeTool('emoji', false);
  bar.takeTool('voice', true);
  assert.deepEqual(bar.tools(), ['emoji', 'voice']);
  bar.takeTool('emoji', true);
  bar.takeTool('voice', true);
  assert.deepEqual(bar.tools(), ['voice']);
  // 源码's and a problem's way there
  assert.equal(bar.place('toolbar/clipboard', 'height'), 'bar');
  assert.deepEqual(bar.tools(), ['clipboard']);
  assert.equal(bar.place('@landscape toolbar', 'height'), 'bar');
  assert.deepEqual(bar.tools(), ['']);
});

test('a preview button tapped keeps the scene chosen, and one the preview has not among its five is drawn', () => {
  const bar = P.bar;
  bar.place('@landscape toolbar', 'height');
  bar.takeTool('emoji', false);
  assert.equal(bar.scene(), 'landscape', 'the next size is that scene\'s');
  const five = ['toolbar-expand', 'undo', 'clipboard', 'emoji', 'voice'];
  assert.deepEqual(bar.drawn(five), five);
  bar.takeTool('lock', false);
  bar.takeTool('voice', true);
  assert.deepEqual(bar.drawn(five), ['toolbar-expand', 'undo', 'clipboard', 'lock', 'voice']);
  bar.place('toolbar', 'height');
});

test('a size written for a group of buttons shows for each, and one of them is set and reset without the others', () => {
  const { setToolSize, sizeOf } = P.bar.ops;
  const F = globalThis.YoumoForm;
  const d = { xml: nord.replace('</theme>', '  <style select="toolbar/emoji, toolbar/voice" height="140%"/>\n  <style select="toolbar, toolbar/undo" icon-color="#ff112233" height="90%"/>\n</theme>'), files: {}, layouts: {} };
  const of = (x) => { const l = E.looks(read(x.xml).theme, ENV).looks.toolbar; return [l.iconPercent, l.iconPercents]; };
  assert.deepEqual(['emoji', 'voice', 'undo', '', 'redo'].map((n) => sizeOf(F, d.xml, n, '')), ['140%', '140%', '90%', '90%', null]);
  assert.deepEqual(of(setToolSize(d, F, ['voice'], '', null)), [90, { emoji: 140, undo: 90 }]);
  assert.deepEqual(of(setToolSize(d, F, ['voice'], '', 80)), [90, { emoji: 140, undo: 90, voice: 80 }]);
  const all = setToolSize(d, F, [''], '', null);
  assert.deepEqual(of(all), [100, { emoji: 140, undo: 90, voice: 140 }]);
  assert.match(all.xml, /<style select="toolbar, toolbar\/undo" icon-color="#ff112233"\/>/, 'the colour stays the group\'s');
});
