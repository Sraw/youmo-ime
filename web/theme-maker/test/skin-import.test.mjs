// Another input method's skin opened on the page: unpacked and converted by the engine, Sogou's container opened here.
// Run: ./gradlew :lib:keyboard-scene:youmoEngine, then node --test web/theme-maker/test/skin-import.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { randomBytes } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import vm from 'node:vm';
import { ENGINE, generated } from '../tools/assemble.mjs';
import { deflateSync } from 'node:zlib';
import { decodePng, nodeIo, png, pixels, skinFixtures, sogouPayload, sogouSeal, spoiled, SPOILS, writeSkinFixtures, zipOf, baidu, sogou } from '../tools/make-skin-fixtures.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, '..', 'src');
for (const f of ['lib.js', 'form.js', 'maker.js']) vm.runInThisContext(readFileSync(join(src, f), 'utf8'), { filename: f });
vm.runInThisContext(readFileSync(join(src, 'layout', 'layout-maker.js'), 'utf8'), { filename: 'layout-maker.js' });
const L = globalThis.YoumoLib;
const M = globalThis.YoumoMaker;
const LM = globalThis.YoumoLayoutMaker;
const F = globalThis.YoumoForm;
const E = createRequire(import.meta.url)(ENGINE).YoumoEngine;
const FORMAT = JSON.parse(generated('youmo-format'));
const enc = (t) => new TextEncoder().encode(t);
const cat = (a, b) => { const out = new Uint8Array(a.length + b.length); out.set(a); out.set(b, a.length); return out; };
const strings = readFileSync(join(here, '..', '..', '..', 'app', 'src', 'main', 'res', 'values-zh-rCN', 'strings.xml'), 'utf8');
const string = (name) => {
  const m = new RegExp('<string name="' + name + '">([^<]*)</string>').exec(strings);
  assert.ok(m, name);
  return m[1].replace(/\\'/g, "'");
};

// the fixtures as files in a directory of the run's own, read back as the page reads a file picked
const dir = mkdtempSync(join(tmpdir(), 'youmo-skins-'));
process.on('exit', () => rmSync(dir, { recursive: true, force: true }));
const paths = writeSkinFixtures(dir);
const file = (name) => new Uint8Array(readFileSync(paths[name]));
const openSkin = (name, bytes = file(name), io = nodeIo) => M.open(E, L, FORMAT, bytes, name, io);

/** [bytes]'s files by the engine: `[{name, bytes}]`. */
function unpack(bytes, name = 'x.bds') {
  const r = E.skinUnpack(bytes, name);
  if (!r.ok) throw new L.SkinError(r.reason, r.detail);
  return r.entries;
}
const unpacked = async (bytes) => unpack(bytes);

async function refused(promise, reason) {
  await assert.rejects(promise, (e) => {
    assert.equal(e.reason, reason, e.message);
    return true;
  });
}

test('each skin made here converts and opens as a theme the engine reads, its pictures PNGs the app takes', async () => {
  for (const name of ['sea.bds', 'warm-plain.ssf', 'warm.ssf', 'warm-in.zip', 'spring.it', 'wave.zip', 'mac.zip']) {
    const { doc, notes, skin } = await openSkin(name);
    const read = E.readTheme(doc.xml, null, null);
    assert.ok(read.ok, name + ': ' + JSON.stringify(read.problems));
    assert.ok(skin && skin.themeXml === doc.xml, name);
    assert.deepEqual(Object.keys(doc.layouts), [], name + ': no layouts till they are ticked');
    assert.equal(notes[0].kind, 'skin', name);
    for (const [n, b] of Object.entries(doc.files)) if (/\.png$/.test(n)) assert.ok(decodePng(b), name + ': ' + n);
    assert.deepEqual(M.saveProblems(E, L, FORMAT, doc).filter((p) => p.level === 'error'), [], name);
  }
});

test("Sogou's skin sealed, sealed in a ZIP and plain converts the same: every picture there, none said unread", async () => {
  const plain = await openSkin('warm-plain.ssf');
  const sealed = await openSkin('warm.ssf');
  const inZip = await openSkin('warm-in.zip');
  assert.ok(Object.keys(plain.doc.files).length > 2);
  for (const other of [sealed, inZip]) {
    assert.equal(other.doc.xml, plain.doc.xml);
    assert.deepEqual(Object.keys(other.doc.files).sort(), Object.keys(plain.doc.files).sort());
    assert.deepEqual(other.notes, plain.notes);
  }
  assert.ok(!plain.notes[0].lines.includes(M.SKIN_NOTES.IMAGES), plain.notes[0].lines.join('\n'));
  // ST-213: a conversion using nothing new keeps 0.6.0, one with a dark picture 0.6.3
  assert.equal(F.meta(sealed.doc.xml)['min-app'], '0.6.3');
  assert.equal(F.meta((await openSkin('sea.bds')).doc.xml)['min-app'], '0.6.0');
});

test("a container whose stated length its data goes past stops there, refused as the app's", async () => {
  await refused(openSkin('bomb.ssf'), 'SOGOU_ENCRYPTED');
  assert.equal(M.openError({ reason: 'SOGOU_ENCRYPTED' }), string('exception_skin_sogou_encrypted'));
  // a length past what is left to open, zlib data after it: too big, not broken
  const noise = randomBytes(1 << 20);
  await refused(openSkin('big.ssf', sogouSeal(noise, 150 << 20)), 'UNPACKED_TOO_BIG');
  // a length past 200 times what is sealed: no payload (the app's rule), whatever follows
  await refused(openSkin('big.ssf', sogouSeal(new Uint8Array(16), 200 << 20)), 'SOGOU_ENCRYPTED');
  // sealed with another key: no payload
  const wrong = sogouSeal(sogouPayload([['phoneTheme.ini', enc('x')]]));
  wrong[20] ^= 0xff;
  await refused(openSkin('wrong.ssf', wrong), 'SOGOU_ENCRYPTED');
});

test("the notes are the app's words, the layouts' check box not ticked: the app's own layouts", async () => {
  const { doc, notes, skin } = await openSkin('sea.bds');
  const n = notes.find((x) => x.kind === 'skin');
  assert.deepEqual(n.lines, [
    string('theme_pack_skin_note_decoration'), string('theme_pack_skin_note_animation'), string('theme_pack_skin_note_letter_images'),
    string('theme_pack_skin_note_layout_extra').replace('%1$s', '26 键'),
  ]);
  assert.ok(n.layouts.length > 0, 'a 26-key skin brings its layout');
  assert.match(M.skinLayoutsText(n.layouts), /^这个皮肤带 \d+ 块键位：/);
  assert.ok(Object.keys(skin.layouts).includes('qwerty.xml'), Object.keys(skin.layouts).join());
  assert.ok(!M.save(L, doc).bytes.length || !L.readZip(M.save(L, doc).bytes).some((e) => e.name.startsWith('layouts/')));
  // ticked: its layouts in the pack, the theme the one written with them, the version they need
  const on = M.skinLayouts(doc, skin, true);
  assert.equal(on.xml, skin.themeXmlWithLayouts);
  assert.ok(L.readZip(M.save(L, on).bytes).some((e) => e.name === 'layouts/qwerty.xml'));
  assert.match(on.xml, /min-app="0\.6\.3"/);
  assert.equal(M.withMinApp(E, on), null, 'the converter wrote the version itself');
  // and taken out again
  assert.ok(M.same(M.skinLayouts(on, skin, false), doc));
});

test("every note and error has the app's words, the layouts' lacking ones the layout page's", async () => {
  const notes = {
    LAYOUT: 'layout', DECORATION: 'decoration', ANIMATION: 'animation', KEYBOARD_ANIMATION: 'keyboard_animation', FRAME_ANIMATION: 'frame_animation',
    TEXT_SIZE: 'text_size', FONT: 'font', KEY_ICONS: 'key_icons', LETTER_IMAGES: 'letter_images', SOUND: 'sound', DARK_PICTURE: 'dark_picture',
    NO_DARK: 'no_dark', MORE_PERIODS: 'more_periods', IMAGES: 'images', MORE_THEMES: 'more_themes', PANELS: 'panels',
  };
  for (const [id, s] of Object.entries(notes)) assert.deepEqual(M.skinNoteLines(E, { id, args: [] }), [string('theme_pack_skin_note_' + s)], id);
  assert.equal(M.SKIN_NOTES_HEAD, string('theme_pack_skin_notes'));
  assert.deepEqual(M.skinNoteLines(E, { id: 'TOOLBAR_ICONS', args: ['3'] }), [string('theme_pack_skin_note_toolbar_icons_count').replace('%1$d', '3')]);
  assert.deepEqual(M.skinNoteLines(E, { id: 'TOOLBAR_ICONS', args: [] }), [string('theme_pack_skin_note_toolbar_icons')]);
  assert.deepEqual(M.skinNoteLines(E, { id: 'INCLUDES', args: ['2'] }), [string('theme_pack_skin_note_includes_count').replace('%1$d', '2')]);
  assert.deepEqual(M.skinNoteLines(E, { id: 'LAYOUT_SOME', args: ['qwerty', 'nine'] }), [string('theme_pack_skin_note_layout_some').replace('%1$s', '26 键、九键')]);
  assert.deepEqual(M.skinNoteLines(E, { id: 'LAYOUT_EXTRA', args: ['k18'] }), [string('theme_pack_skin_note_layout_extra').replace('%1$s', '18 键')]);
  assert.deepEqual(M.skinNoteLines(E, { id: 'LAYOUT_LACKS', args: ['qwerty\tbackspace', 'nine\tdigits\t1 2'] }), [
    string('theme_pack_skin_note_layout_lacks').replace('%1$s', '26 键').replace('%2$s', LM.words({ key: 'lacks', args: ['backspace'] })),
    string('theme_pack_skin_note_layout_lacks').replace('%1$s', '九键').replace('%2$s', LM.words({ key: 'lacks', args: ['digits', '1 2'] })),
  ]);
  assert.equal(M.lacks(['zhuyin', 'ㄅ']), '没有注音 ㄅ：打不出来');
  const errors = {
    NOT_ZIP: 'not_zip', BROKEN: 'not_zip', UNKNOWN: 'unknown', UNPACKED_TOO_BIG: 'unpacked_too_big', ENCRYPTED: 'encrypted', SOGOU_ENCRYPTED: 'sogou_encrypted',
    SOGOU_PC: 'sogou_pc', NO_KEYBOARD: 'no_keyboard',
  };
  for (const [reason, s] of Object.entries(errors)) assert.equal(M.skinError({ reason }), string('exception_skin_' + s), reason);
  assert.equal(M.skinError({ reason: 'TOO_BIG' }), string('exception_skin_too_big').replace('%1$s', '64'));
  assert.equal(M.skinError({ reason: 'TOO_MANY_FILES' }), string('exception_theme_entries').replace('%1$s', '5000'));
  assert.equal(M.skinError({ reason: 'UNSAFE_NAME', detail: '../x' }), string('exception_skin_unsafe_name').replace('%1$s', '../x'));
  assert.equal(M.skinError({ reason: 'NOT_THEME', detail: 'a.zip' }), string('exception_theme_filename').replace('%1$s', 'a.zip'));
  const formats = { shouxin: 'shouxin', gboard: 'gboard', cang: 'cang', apk: 'apk' };
  for (const [id, s] of Object.entries(formats)) assert.equal(M.skinError({ reason: 'UNSUPPORTED', detail: id }), string('exception_skin_unsupported').replace('%1$s', string('skin_format_' + s)));
  const limits = E.skinFormat();
  assert.equal(limits.archiveBytes, 64 << 20, 'the words say 64 MB');
  assert.equal(limits.entries, 5000, 'the words say 5000');
  // ThemeFileName.SKIN_EXTENSIONS, each taken as a skin by its name once picked (the picker filters none)
  const kt = readFileSync(join(here, '..', '..', '..', 'lib', 'ime-core', 'src', 'main', 'kotlin', 'org', 'fcitx', 'fcitx5', 'android', 'input', 'theme', 'ThemeFileName.kt'), 'utf8');
  assert.deepEqual(M.SKIN_EXTENSIONS, /SKIN_EXTENSIONS = setOf\(([^)]*)\)/.exec(kt)[1].split(',').map((x) => x.trim().replace(/"/g, '')));
  for (const x of M.SKIN_EXTENSIONS) {
    assert.ok(M.isSkinFile('皮肤.' + x.toUpperCase()), x);
    // not a ZIP: a skin's refusal, never the theme's "not a theme file"
    if (x !== 'zip') await assert.rejects(openSkin('x.' + x, enc('junk')), (e) => !!e.reason && M.openError(e) !== M.openError(new L.ThemeError('not-theme', '')), x);
  }
});

// @Uat("ST-406")
for (const [trick, act] of Object.entries(SPOILS)) {
  test('a skin spoiled against unpacking converts as the same one whole: ' + trick, async () => {
    const [good, got] = [await openSkin('sea.bds'), await openSkin('sea.bds', spoiled(file('sea.bds'), act))];
    assert.ok(M.same(got.doc, good.doc));
    assert.deepEqual(got.notes, good.notes);
  });
}

test('a skin truly encrypted is still refused', async () => {
  // the marks as the spoiled one's, the data not plain
  const sealed = spoiled(file('sea.bds'), (z) => z.files((local, record, packed, name) => {
    SPOILS['every file marked as encrypted']({ ...z, files: (each) => each(local, record) });
    for (let i = local + 30 + name; i < local + 30 + name + packed; i++) z.bytes[i] ^= 0x5a;
  }));
  await refused(openSkin('sea.bds', sealed), 'ENCRYPTED');
});

test("the skins' page's file is there for the maker once", async () => {
  const kept = new Map();
  const t = { get: async (k) => kept.get(k), put: async (k, v) => { kept.set(k, v); }, remove: async (k) => { kept.delete(k); } };
  const idb = { open: () => { const r = { result: { transaction: () => tx() } }; setTimeout(() => r.onsuccess()); return r; } };
  const tx = () => {
    const x = { objectStore: () => s, oncomplete: null, abort() {} };
    const asked = (act) => { const r = {}; act().then((v) => { r.result = v; r.onsuccess(); setTimeout(() => x.oncomplete(), 5); }); return r; };
    const s = { get: (k) => asked(() => t.get(k)), put: (v, k) => asked(() => t.put(k, v)), delete: (k) => asked(() => t.remove(k)) };
    return x;
  };
  const picked = { name: 'sea.bds' };
  assert.equal(await M.handSkin(() => idb, picked, true), true);
  assert.deepEqual(await M.handedSkin(() => idb), { file: picked, layouts: true });
  assert.equal(await M.handedSkin(() => idb), null);
  // a browser that keeps nothing
  const none = () => { throw new Error('denied'); };
  assert.deepEqual([await M.handSkin(none, picked, false), await M.handedSkin(none), await M.handSkin(() => undefined, picked, false)], [false, null, false]);
});

// Android's picker greys out a file whose suffix maps to no type it knows (.theme shows as 「BIN 文件」): a picker
// filters by image types alone, the rest checked once picked
test('no picker filters by a suffix Android has no type for', () => {
  const read = (f) => readFileSync(join(src, f), 'utf8');
  const accepts = [];
  for (const page of ['page.html', join('layout', 'page.html'), join('convert', 'page.html')]) {
    for (const m of read(page).matchAll(/<input [^>]*type="file"[^>]*>/g)) {
      const a = /accept="([^"]*)"/.exec(m[0]);
      if (/id="(open-input|layout-input|any-input|skin-input)"/.test(m[0])) assert.equal(a, null, page + ': ' + m[0]);
      else if (a) accepts.push([page, a[1]]);
    }
  }
  const panels = readdirSync(join(src, 'panels')).filter((f) => f.endsWith('.js'));
  for (const f of ['ui.js', 'layout/ui.js', ...panels.map((p) => 'panels/' + p)]) {
    for (const m of read(f).matchAll(/pickFile\(\s*'([^']*)'/g)) if (m[1]) accepts.push([f, m[1]]);
  }
  assert.ok(accepts.length >= 5, JSON.stringify(accepts));
  for (const [where, a] of accepts) {
    for (const t of a.split(',')) assert.match(t, /^(image\/(png|jpeg|webp|svg\+xml)|\.(png|jpe?g|webp|svg))$/, where + ': ' + a);
  }
});

test('a file picked that is neither a theme nor a skin is refused in words the toast shows', async () => {
  const photo = png({ w: 1, h: 1, argb: [0xff336699] });
  const layout = new Uint8Array(readFileSync(join(here, '..', 'examples', 'layouts', 'k17.layout')));
  const words = async (name, bytes) => M.openError(await M.open(E, L, FORMAT, bytes, name, nodeIo).catch((e) => e));
  assert.equal(await words('照片.png', photo), '这是一张图片：想用它做背景，点「新建」›「选照片…」');
  // the layout maker opens a theme with no file's name: no 新建 › 选照片 there
  assert.equal(M.openError(await M.open(E, L, FORMAT, photo).catch((e) => e)), '这是一张图片，不是主题文件');
  assert.equal(await words('x.bin', Uint8Array.of(0, 1, 2, 250)), '这不是主题文件（.theme 或 theme.xml）');
  assert.equal(await words('notes.xml', enc('<?xml version="1.0"?><notes/>')), '这不是主题文件（.theme 或 theme.xml）');
  assert.equal(await words('k17.layout', layout), '这是布局文件，不是主题：点预览上方的「打开 .layout…」打开');
  // 打开 .layout… over the preview and the layout page's 打开文件…
  const theme = L.writeZip([['theme.xml', enc('<theme name="x"/>')]]);
  for (const [bytes, said] of [[photo, '不是 UTF-8 文本'], [theme, '这是主题包（.theme），不是 .layout 布局文件'], [enc('hello'), '不是布局文件：没有 <keyboard>']]) {
    assert.throws(() => M.openLayout(E, bytes), { message: said });
    assert.throws(() => LM.openText(bytes, 65536), { message: said });
  }
  assert.equal(M.openLayout(E, layout).id, 'k17');
});

test('a file no skin is refused in the words the app has; a 仓 skin is not converted, said so', async () => {
  await refused(openSkin('lotus.cskin'), 'UNSUPPORTED');
  assert.equal(M.openError(await openSkin('lotus.cskin').catch((e) => e)), '仓、元书输入法的皮肤 暂不支持导入');
  await refused(openSkin('x.hskin', zipOf([['light/a.yaml', enc('a: 1')]])), 'UNSUPPORTED');
  await refused(openSkin('x.bds', enc('not a zip')), 'NOT_ZIP');
  await refused(openSkin('x.bds', zipOf([['readme.txt', enc('hi')]])), 'UNKNOWN');
  await refused(openSkin('x.zip', zipOf([['readme.txt', enc('hi')]])), 'NOT_THEME');
  await refused(openSkin('x.bds', zipOf([['skin.ini', enc('[x]')]])), 'SOGOU_PC');
  await refused(openSkin('x.bds', zipOf([['../port/gen.ini', enc('x')]])), 'UNSAFE_NAME');
  await refused(openSkin('x.apk', new Uint8Array(100)), 'UNSUPPORTED');
  // the browser without what it takes
  await refused(openSkin('sea.bds', file('sea.bds'), null), 'BROWSER');
  // a .theme or a 3.0 .zip opens as before
  const theme = M.save(L, M.fromBuiltin(E, 'nord'));
  assert.ok((await M.open(E, L, FORMAT, theme.bytes, 'nord-mine.zip', nodeIo)).doc.xml.includes('nord-mine'));
});

// @Uat("ST-731")
test('of several .flex files in a ZIP the first with a theme is opened', async () => {
  const sheet = JSON.stringify({ keyboard: { background: '#102030' }, key: { background: '#ffffff', foreground: '#111111' } });
  const about = JSON.stringify({ meta: { id: 'x', title: 'Moss' }, themes: [{ id: 'a', label: 'Moss', isNight: false, stylesheet: 'stylesheets/a.json' }] });
  const keys = zipOf([['extension.json', enc('{}')], ['layouts/a.json', enc('{}')]]);
  const theme = zipOf([['extension.json', enc(about)], ['stylesheets/a.json', enc(sheet)]]);
  const opened = await openSkin('repo.zip', zipOf([['repo/dist/a.flex', keys], ['repo/dist/b.flex', theme], ['repo/pnpm-lock.yaml', enc('a: 1')]]));
  assert.match(opened.doc.xml, /Moss/);
  const broken = await openSkin('repo.zip', zipOf([['a.flex', theme.slice(0, 40)], ['b.flex', enc('no zip')], ['c.flex', theme]]));
  assert.match(broken.doc.xml, /Moss/, 'a broken one refuses none of the others');
  await refused(openSkin('repo.zip', zipOf([['a.flex', enc('no zip')], ['b.flex', theme.slice(0, 40)]])), 'NOT_ZIP');
  await refused(openSkin('repo.zip', zipOf([['a.flex', enc('no zip')], ['b.flex', keys]])), 'NOT_THEME');
  await refused(openSkin('repo.zip', zipOf([['a.flex', keys], ['b.flex', keys]])), 'NOT_THEME');
});

test('ZIPs as skin tools write them: no directory (sizes after the data), GB18030 names, stored files, macOS extras', async () => {
  const files = Object.entries(baidu());
  const scanned = unpack(zipOf(files, { descriptor: true }));
  assert.deepEqual(scanned.map((e) => e.name), files.map(([n]) => n));
  assert.deepEqual(scanned[0].bytes, files[0][1]);
  assert.deepEqual(unpack(zipOf(files, { stored: true })).map((e) => e.name), files.map(([n]) => n));
  // 皮肤 in GB18030, no UTF-8 flag
  const gb = unpack(zipOf([[Uint8Array.of(0xc6, 0xa4, 0xb7, 0xf4, 0x2e, 0x74, 0x78, 0x74), enc('x')]]));
  assert.equal(gb[0].name, '皮肤.txt');
  const backslash = unpack(zipOf([['a\\b.txt', enc('x')], ['a\\b.txt', enc('second')]]));
  assert.deepEqual(backslash.map((e) => [e.name, e.bytes.length]), [['a/b.txt', 1]], 'the first of a name twice');
  for (const bad of ['/etc/x', 'C:/x', 'a/../../x', 'a\u0001b']) await refused(unpacked(zipOf([[bad, enc('x')]])), 'UNSAFE_NAME');
  // a deflated file past the ratio: stopped as it inflates
  await refused(unpacked(zipOf([['big.bin', new Uint8Array(8 << 20)]])), 'UNPACKED_TOO_BIG');
  const { doc } = await openSkin('mac.zip');
  assert.equal(doc.xml, (await openSkin('sea.bds')).doc.xml, 'the Finder\'s files and the one folder taken off');
});

test("a picture past its bytes is halved till within them, as the app's SkinImport.png", async () => {
  const r = E.skinResized({ width: 4, height: 2, rgba: new Uint8ClampedArray(32).fill(255) }, 2, 1);
  assert.deepEqual([r.width, r.height, r.rgba.length, r.rgba[3]], [2, 1, 8, 255]);
  const { doc } = await openSkin('sea.bds');
  const lim = FORMAT.limits;
  for (const [n, b] of Object.entries(doc.files)) if (/\.png$/.test(n)) assert.ok(b.length <= lim.fileBytes, n);
  // a preview of noise, 600 a side: past its 500 KB as a PNG, within them at 300
  const noise = pixels(600, 600);
  const rnd = randomBytes(4 * 600 * 600);
  for (let i = 0; i < noise.argb.length; i++) noise.argb[i] = (0xff000000 | rnd.readUInt32LE(4 * i)) >>> 0;
  const big = png(noise);
  assert.ok(big.length > 500 * 1024);
  const halved = (await openSkin('noisy.bds', zipOf(Object.entries({ ...baidu(), 'demo.png': big })))).doc.files['preview.png'];
  const p = decodePng(halved);
  assert.deepEqual([p.width, p.height], [300, 300]);
  assert.ok(halved.length <= 500 * 1024, String(halved.length));
});

test('a ZIP that is not a theme, or a broken .theme, is refused as before where the page opens no skin', async () => {
  const theme = M.save(L, M.fromBuiltin(E, 'nord')).bytes;
  const cut = theme.subarray(0, theme.length - 30);
  const before = await M.open(E, L, FORMAT, cut).catch((e) => e);
  assert.ok(!before.reason && M.openError(before), 'the theme reader\'s own error');
  assert.equal(M.openError(before), '文件不完整，可能没下载完：重新下载再打开', 'the words ST-212 says');
  // the theme maker, a .theme: the theme's words, not a skin's
  assert.equal(M.openError(await openSkin('nord.theme', cut).catch((e) => e)), M.openError(before));
  // a broken .zip read as neither: the theme's words too
  assert.equal(M.openError(await openSkin('nord.zip', cut).catch((e) => e)), M.openError(before));
  // the layout maker (layout/ui.js): no file's name, no io; never the browser's words
  const plain = zipOf([['readme.txt', enc('hi')]]);
  for (const bytes of [cut, plain]) {
    const e = await M.open(E, L, FORMAT, bytes).catch((x) => x);
    assert.notEqual(e.reason, 'BROWSER');
    assert.ok(!e.reason, M.openError(e));
  }
  assert.ok(/M\.open\(E, L, TFORMAT, new Uint8Array\(await f\.arrayBuffer\(\)\)\)/.test(readFileSync(join(src, 'layout', 'ui.js'), 'utf8')), 'the layout maker opens with no name, no io');
});

test('entries whose sizes follow them are found in one pass: many of them and a long tail are quick', async () => {
  // 80 files of 400 KB that do not deflate: each found where it ends, not after a scan to the file's end
  const files = Array.from({ length: 80 }, (_, i) => ['f' + i + '.bin', new Uint8Array(randomBytes(400 << 10))]);
  for (const descriptor of ['loose', true]) {
    const z = zipOf(files, { descriptor });
    const t0 = Date.now();
    const got = unpack(z);
    assert.deepEqual(got.map((e) => e.name), files.map(([n]) => n), String(descriptor));
    assert.ok(Date.now() - t0 < 1500, descriptor + ': ' + (Date.now() - t0) + ' ms');
  }
  // one with no descriptor anywhere: read by its stream after one scan to the end
  const lost = zipOf([['a.txt', enc('x')]], { descriptor: true }).subarray(0, -16);
  const t0 = Date.now();
  assert.deepEqual(unpack(cat(lost, new Uint8Array(16 << 20))).map((e) => [e.name, e.bytes.length]), [['a.txt', 1]]);
  assert.ok(Date.now() - t0 < 1500);
});

test("bytes after a deflated stream's end are let be, as the app's Inflater does", async () => {
  const junk = enc('padding after the stream');
  const files = Object.entries(baidu());
  for (const opts of [{}, { descriptor: true }]) {
    const got = unpack(zipOf(files, { ...opts, junk }));
    assert.deepEqual(got.map((e) => [e.name, e.bytes.length]), files.map(([n, b]) => [n, b.length]), JSON.stringify(opts));
  }
  const payload = sogouPayload(Object.entries(sogou()));
  const sealed = sogouSeal(payload, payload.length, cat(deflateSync(payload), junk));
  assert.deepEqual((await openSkin('junk.ssf', sealed)).doc.xml, (await openSkin('warm.ssf')).doc.xml);
});

test('the fixtures are made afresh, none is kept in the repository', () => {
  assert.ok(Object.keys(skinFixtures()).length >= 9);
  assert.ok(!readdirSync(join(here, 'testdata')).some((n) => /\.(bds|bdi|bda|ssf|it|cskin|flex)$/.test(n)));
});

test('only the pictures the skin is drawn with are decoded', async () => {
  // four ahead of the skin's own, past what all may take together
  const big = png(pixels(3500, 3500));
  const spare = ['a1.png', 'a2.png', 'a3.png', 'a4.png'].map((n) => [n, big]);
  let bigs = 0;
  const io = { ...nodeIo, decode: (b) => { if (b.length === big.length) bigs++; return nodeIo.decode(b); } };
  const { doc, notes } = await openSkin('sea.bds', zipOf([...spare, ...Object.entries(baidu())]), io);
  const plain = await openSkin('sea.bds');
  assert.equal(doc.xml, plain.doc.xml);
  assert.deepEqual(notes, plain.notes);
  assert.equal(bigs, 0);
});

test('a font the browser does not open is left out and said', async () => {
  const io = { ...nodeIo, fontReads: async () => false };
  const files = sogou();
  for (const i of [1, 2]) {
    const ini = `1080/status${i}/phoneSkin.ini`;
    files[ini] = enc(new TextDecoder().decode(files[ini]).replace('[TextStyle_Qwerty]\n', '[TextStyle_Qwerty]\nTYPEFACE=letters.ttf\n'));
    files[`1080/status${i}/letters.ttf`] = new Uint8Array(readFileSync(join(here, 'testdata', 'tiny.ttf')));
  }
  const skin = zipOf(Object.entries(files));
  const kept = await openSkin('font.ssf', skin);
  assert.match(kept.doc.xml, /<font/);
  const { doc, notes } = await openSkin('font.ssf', skin, io);
  assert.doesNotMatch(doc.xml, /<font|font="skin"/);
  assert.ok(notes[0].lines.includes(M.SKIN_NOTES.FONT));
});

/** The engine with `answer(question, last)` run before each answer, `last` the request's last byte: what it throws, the engine falls by. */
function engineWith(answer, clock = performance) {
  const made = [];
  const wasm = {
    Module: WebAssembly.Module,
    Instance: class {
      constructor(m, i) {
        const e = new WebAssembly.Instance(m, i).exports;
        let of = [0, 0];
        made.push(this);
        this.exports = {
          memory: e.memory, answer_len: e.answer_len,
          request: (n) => (of = [e.request(n), n])[0],
          answer: () => {
            const b = new Uint8Array(e.memory.buffer, ...of);
            answer(new TextDecoder().decode(b.subarray(4, 4 + b[0])), b[b.length - 1]);
            return e.answer();
          },
        };
      }
    },
  };
  const module = { exports: {} };
  new Function('WebAssembly', 'performance', 'module', 'require', readFileSync(ENGINE, 'utf8'))(wasm, clock, module, createRequire(import.meta.url));
  return { engine: module.exports.YoumoEngine, made };
}
const opened = (engine, name) => M.open(engine, L, FORMAT, file(name), name, nodeIo);

test('a skin the engine falls over is a broken skin, in words, and the next one converts', async () => {
  let falls = true;
  const { engine, made } = engineWith((question) => { if (falls && question === 'convertSkin') throw new WebAssembly.RuntimeError('memory access out of bounds'); });
  const e = await opened(engine, 'sea.bds').then(() => assert.fail('converted'), (x) => x);
  assert.equal(e.reason, 'BROKEN');
  assert.equal(M.openError(e), string('exception_skin_not_zip'));
  falls = false;
  assert.equal((await opened(engine, 'sea.bds')).doc.xml, (await openSkin('sea.bds')).doc.xml);
  assert.equal(made.length, 3, 'one for each fall and one after');
});

test('a key layout the engine falls over is left out and said, the skin the same without it', async () => {
  const { engine } = engineWith((question, last) => { if (question === 'convertSkin' && last) throw new WebAssembly.RuntimeError('memory access out of bounds'); });
  const [whole, without] = [await openSkin('sea.bds'), await opened(engine, 'sea.bds')];
  assert.ok(Object.keys(whole.skin.layouts).length > 0);
  assert.deepEqual(Object.keys(without.skin.layouts), []);
  assert.equal(without.doc.xml, whole.doc.xml);
  assert.deepEqual(without.doc.files, whole.doc.files);
  assert.ok(without.notes[0].lines.includes(string('theme_pack_skin_note_layout')), without.notes[0].lines.join('\n'));
});

test('a skin the memory has no room for is told as that, and the next one converts', async () => {
  const words = '这个皮肤太大，浏览器内存不够';
  // the module's memory held to 128 MB; past the 2 GB one allocation takes, the same file many times over
  const said = execFileSync(process.execPath, ['--wasm-max-mem-pages=2048', '-e', `
    const { YoumoEngine: E } = require(${JSON.stringify(ENGINE)});
    const files = (n) => Array.from({ length: n }, (_, i) => ({ name: i + '.bin', bytes: new Uint8Array(24 << 20) }));
    const one = new Uint8Array(100 << 20);
    console.log(JSON.stringify([
      E.convertSkin(files(4), {}, 'a.ssf'), E.skinOpen(files(6), {}), E.convertSkin(Array.from({ length: 30 }, (_, i) => ({ name: i + '', bytes: one })), {}, 'a.ssf'),
      E.convertSkin([{ name: 'a', bytes: new Uint8Array(9) }], {}, 'a.txt'),
    ].map((r) => r.reason)));`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  const reasons = JSON.parse(said);
  assert.deepEqual(reasons.slice(0, 3), ['MEMORY', 'MEMORY', 'MEMORY']);
  assert.ok(!['MEMORY', 'BROKEN'].includes(reasons[3]), reasons[3]);
  assert.equal(M.skinError({ reason: 'MEMORY' }), words);

  // the page's own: an array the browser has no room for
  let asked = 0;
  const { engine } = engineWith((question) => { if (question === 'convertSkin') { asked++; throw new RangeError('Array buffer allocation failed'); } });
  const e = await opened(engine, 'sea.bds').then(() => assert.fail('converted'), (x) => x);
  assert.equal(M.openError(e), words);
  assert.equal(asked, 1, 'not tried again without its layouts');
});

test('a skin past its minute is given up', async () => {
  let now = 0;
  const { engine } = engineWith(() => {}, { now: () => (now += 61_000) });
  await assert.rejects(opened(engine, 'sea.bds'), (e) => e.reason === 'BROKEN' && /timed out/.test(e.detail));
});

test("what a big skin took of the engine's memory is not kept", async () => {
  const { engine, made } = engineWith(() => {});
  const big = zipOf([...Object.entries(sogou()), ['big.bin', randomBytes(20 << 20)]]);
  assert.ok((await M.open(engine, L, FORMAT, big, 'big.ssf', nodeIo)).doc.xml);
  const after = made.length;
  assert.ok(after > 1, 'let go');
  await opened(engine, 'sea.bds');
  assert.equal(made.length, after, 'a small one keeps its own');
});
