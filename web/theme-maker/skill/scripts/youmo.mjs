#!/usr/bin/env node
// The theme and layout maker's own checks and drawing, for an agent with a command line: Node alone, no packages, no
// network. It reads the files it is given and writes the one it is told to. `node youmo.mjs help` lists what it does.
import { closeSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, rmdirSync, statSync, writeFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import { homedir, tmpdir } from 'node:os';
import { basename, dirname, extname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import vm from 'node:vm';

const HERE = dirname(fileURLToPath(import.meta.url));
const LIB = join(HERE, 'lib');
const EXAMPLES = join(HERE, '..', 'assets', 'examples');
// in this order: each takes what the ones before it left on globalThis
const PAGE_SCRIPTS = ['lib.js', 'form.js', 'maker.js', 'layout-maker.js'];

const HELP = `用法：node youmo.mjs <命令> …

  list                                  能从哪些示例、内置主题、内置键盘开始
  new theme <文件夹> --from <名字> [--name 主题名]
  new layout <文件.layout> --from <名字> --id <id> --name <显示的名字>
  keys <内置键盘 | 文件.layout>          这块键盘每个键的 id、种类、角色、class、按键名，和它什么时候出现（when=）
  check <文件 | 文件夹> [--theme 主题]     按 App 导入的规则检查；有错误时退出码是 1，命令没做成是 2
  pack <文件夹> <文件.theme>              检查通过才打包（最低版本自动写上）；写到别处，不写进这个文件夹
  pack <文件.layout> <另一个文件.layout>   检查通过才写出（最低版本自动写上）
  unpack <文件.theme> <文件夹>
  preview <文件 | 文件夹> <图.png | 页.html> [选项]
      不加选项：一张图里浅色、深色各画几块键盘。加了下面任何一项：只画那一块，原大
      --board qwerty|nine|k14|k18|luan17|zhuyin|zhuyin-nine|stroke|number|symbols（只给主题；看布局不用写）
      --dark  --landscape  --split  --compact  --floating  --flat（后四个只能用一个）
      --shift once|lock  --field password|url|number|email
      --ime pinyin|shuangpin|english|wubi|wubipinyin|cangjie|ziranma|erbi|stroke
      --composing（正在打字：⇧ 换成 分词，码表的 ⏎ 换成 确定）  --looking-up（二笔、仓颉、自然码的「拼」开着）
      --bar typing|idle|none  --show preview|keys|menu  --pressed <键 id>
      --theme <主题>（布局用哪个主题画）  --layout <文件.layout>（主题画在这块布局上）
      --browser <程序>  --no-sandbox
  svg2png <图.svg> <图.png> <宽>x<高>      用本机的浏览器把 SVG 画成图（贴纸、宠物帧图；背景图写 .jpg，小得多）

<文件夹> 是主题的文件夹：最上层有 theme.xml 和它用到的文件。`;

class Told extends Error {}
const stop = (message) => { throw new Told(message); };
const firstLine = (e) => String((e && e.message) || e).split('\n')[0];

const FORMS = ['split', 'compact', 'floating', 'flat'];
const FLAGS = ['dark', 'landscape', ...FORMS, 'composing', 'looking-up', 'no-sandbox'];
const VALUES = ['from', 'name', 'id', 'theme', 'layout', 'board', 'shift', 'ime', 'field', 'bar', 'show', 'pressed', 'browser'];

function argumentsOf(argv) {
  const words = [];
  const opts = {};
  for (let i = 0; i < argv.length; i++) {
    const m = /^--([a-z-]+)(?:=([\s\S]*))?$/.exec(argv[i]);
    if (!m) { words.push(argv[i]); continue; }
    if (FLAGS.includes(m[1])) opts[m[1]] = true;
    else if (VALUES.includes(m[1])) {
      opts[m[1]] = m[2] ?? argv[++i];
      if (opts[m[1]] == null) stop('--' + m[1] + ' 后面要有一个值');
    } else stop('没有 --' + m[1] + ' 这个选项。node youmo.mjs help 看用法');
  }
  return { words, opts };
}

// ---- the maker's code ----

const text = (f) => readFileSync(join(LIB, f), 'utf8');
const json = (f) => JSON.parse(text(f));

function maker() {
  // Path2D is the browser's: an icon is read here, never painted
  globalThis.Path2D ??= class { constructor(d) { this.d = d; } };
  globalThis.YoumoPanels = [];
  for (const f of ['lib.js', 'form.js', 'widgets.js', 'maker.js', 'pet.js', 'layout-maker.js']) vm.runInThisContext(text(f), { filename: f });
  return {
    E: createRequire(import.meta.url)(join(LIB, 'engine.cjs')).YoumoEngine,
    L: globalThis.YoumoLib, F: globalThis.YoumoForm, M: globalThis.YoumoMaker, LM: globalThis.YoumoLayoutMaker,
    FORMAT: json('youmo-format.json'),
  };
}
const K = maker();
const APP = K.E.layoutFormat().version;

// ---- files ----

const MOST = 80 * 1024 * 1024;

function bytesOf(path) {
  if (!existsSync(path)) stop('没有这个文件：' + path);
  if (!statSync(path).isFile()) stop(path + ' 不是文件');
  if (statSync(path).size > MOST) stop(path + ' 太大：主题包最多 64 MB');
  return new Uint8Array(readFileSync(path));
}

/** The theme in the folder [dir]: `{doc, notes, problems}`, the files theme.xml does not name left out as the app does. */
function folder(dir) {
  const { M, F } = K;
  if (!existsSync(join(dir, 'theme.xml'))) stop(dir + ' 里没有 theme.xml');
  if (lstatSync(join(dir, 'theme.xml')).isSymbolicLink()) stop(dir + ' 里的 theme.xml 是链接，没有读：换成文件本身');
  const files = {};
  const layouts = {};
  const notes = [];
  const problems = [];
  const xml = new TextDecoder().decode(bytesOf(join(dir, 'theme.xml'))).replace(/^\uFEFF/, '');
  for (const name of readdirSync(dir).sort()) {
    if (name === 'theme.xml' || name.startsWith('.')) continue;
    const at = join(dir, name);
    const what = lstatSync(at);
    if (what.isSymbolicLink()) { notes.push(name + ' 是链接，没有读'); continue; }
    if (what.isDirectory()) {
      if (name !== 'layouts') { problems.push('文件夹 ' + name + '/：主题包里只能有 layouts/ 一个文件夹，图片、字体都放最上层'); continue; }
      for (const n of readdirSync(at).sort()) {
        if (n.startsWith('.')) continue;
        if (lstatSync(join(at, n)).isFile()) layouts[n] = new TextDecoder().decode(bytesOf(join(at, n)));
        else notes.push('layouts/' + n + ' 不是文件，没有读');
      }
      continue;
    }
    if (F.isNamed(xml, name)) files[name] = bytesOf(at);
    else notes.push(name + ' 没有被 theme.xml 提到：不会打进包里');
  }
  return { doc: M.doc(xml, files, layouts), notes, problems };
}

const isKeyboard = (t) => /^\s*(?:<\?xml[^>]*>)?\s*(?:<!--[\s\S]*?-->\s*)*<keyboard\b/.test(t);

/** What [path] is: `{kind: 'theme', doc, notes, problems}` or `{kind: 'layout', xml}`. */
async function open(path) {
  const { E, L, M, LM, FORMAT } = K;
  if (existsSync(path) && statSync(path).isDirectory()) return { kind: 'theme', ...folder(path) };
  if (basename(path) === 'theme.xml') return { kind: 'theme', ...folder(dirname(resolve(path))) };
  const bytes = bytesOf(path);
  if (extname(path) === '.layout' || (bytes[0] !== 0x50 && isKeyboard(new TextDecoder().decode(bytes.subarray(0, 65536)).replace(/^\uFEFF/, '')))) {
    try {
      return { kind: 'layout', xml: LM.openText(bytes, E.layoutFormat().limits.bytes) };
    } catch (e) {
      stop(path + '：' + e.message);
    }
  }
  try {
    const { doc, notes } = await M.open(E, L, FORMAT, bytes, extname(path) === '.zip' ? 'x.theme' : basename(path), null);
    return {
      kind: 'theme', doc, problems: [],
      notes: notes.map((n) => (n.kind === 'dropped' ? '包里这些文件 App 不收，已去掉：' + n.names.join('、')
        : n.kind === 'converted' ? '是 ' + n.from + ' 的旧主题，已换算成 4.0'
          : n.kind === 'min-app' ? M.minAppNotice(n.version) : null)).filter(Boolean),
    };
  } catch (e) {
    if (e.reason === 'BROWSER') stop(path + ' 是别的输入法的皮肤，这里不转：在网页制作页里打开它、保存成 .theme，再 unpack');
    return stop(path + ' 打不开：' + M.openError(e));
  }
}

/** A theme to draw or check a layout with: a file, a folder, or a built-in's name. */
async function themeGiven(name) {
  const { E, M } = K;
  if (!name) return M.doc(E.themeSource('material'));
  if (E.themes().includes(name)) return M.doc(E.themeSource(name));
  const got = await open(name);
  return got.kind === 'theme' ? got.doc : stop(name + ' 不是主题');
}

/** [path] whole or as it was. */
function writeNew(path, bytes) {
  if (existsSync(path) && statSync(path).isDirectory()) stop(path + ' 是文件夹');
  mkdirSync(dirname(resolve(path)), { recursive: true });
  const part = path + '.' + process.pid + '.part';
  try {
    writeFileSync(part, bytes);
    renameSync(part, path);
  } finally {
    rmSync(part, { force: true });
  }
}

/** Refuses [out] unless a folder can be made there: nothing yet, or empty. */
function emptyFolder(out) {
  if (!existsSync(out)) return;
  if (!statSync(out).isDirectory()) stop(out + ' 不是文件夹');
  if (readdirSync(out).length) stop(out + ' 已经有东西了：换一个空文件夹');
}

/** Puts [files] (a name with `/` → its bytes) in the folder [out], all of them or none: one that fails takes the others away. */
function writeAll(out, files) {
  const made = [];
  const folderAt = (d) => {
    if (existsSync(d)) return;
    folderAt(dirname(d));
    mkdirSync(d);
    made.push(() => rmdirSync(d));
  };
  try {
    folderAt(resolve(out));
    for (const [name, bytes] of files) {
      const at = join(resolve(out), ...name.split('/'));
      folderAt(dirname(at));
      // wx: a.png is not written over A.png where the disk takes them for one
      closeSync(openSync(at, 'wx'));
      made.push(() => rmSync(at, { force: true }));
      writeFileSync(at, bytes);
    }
  } catch (e) {
    for (const undo of made.reverse()) undo();
    throw e;
  }
}

// a package's names are written on any system: what Windows reads as a path, a drive or a device is refused on all
const RESERVED = /^(?:con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³]|conin\$|conout\$) *(?:\.|$)/i;
const safeName = (n, base) => n !== '' && !/[/\\:\p{Cc}]/u.test(n) && !/[. ]$/.test(n) && !RESERVED.test(n) && dirname(resolve(base, n)) === resolve(base);

/** [path] with its links followed, as far as it is there. */
function real(path) {
  const p = resolve(path);
  if (existsSync(p)) return realpathSync.native(p);
  return dirname(p) === p ? p : join(real(dirname(p)), basename(p));
}
function within(path, dir) {
  const way = relative(real(dir), real(path));
  return way !== '..' && !way.startsWith('..' + sep) && !isAbsolute(way);
}

// ---- can it be read: the text's colours on what is under them ----

const rgba = (c) => [(c >>> 24) / 255, (c >>> 16) & 255, (c >>> 8) & 255, c & 255];
const over = (c, under) => { const [a, ...v] = rgba(c); return v.map((x, i) => x * a + under[i] * (1 - a)); };
const light = (v) => { const [r, g, b] = v.map((x) => { const s = x / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const ratio = (a, b) => { const [x, y] = [light(a), light(b)]; return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const hex = (v) => '#' + v.map((x) => Math.round(x).toString(16).padStart(2, '0')).join('');

/** Whether [shape]'s box has the point ([x], [y]): a corner's curve or a path's inside is not looked at. */
function covers(shape, x, y) {
  const points = shape.path ? shape.path.filter((p) => p.length > 1).map((p) => [p[1], p[2]]) : [[shape.rect[0], shape.rect[1]], [shape.rect[2], shape.rect[3]]];
  const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
  return x >= Math.min(...xs) && x <= Math.max(...xs) && y >= Math.min(...ys) && y <= Math.max(...ys);
}

/** The colours that may be at ([x], [y]) once [ops] are drawn on [under]; null where a picture is (its colours are not read here). */
function ground(ops, under, x, y) {
  let at = under;
  for (const op of ops) {
    if (op.op === 'sticker') at = null;
    if (!['picture', 'nine-slice', 'fill', 'gradient'].includes(op.op) || !covers(op.shape, x, y)) continue;
    if (op.op === 'picture' || op.op === 'nine-slice') { at = null; continue; }
    const colours = op.op === 'fill' ? [op.color] : op.stops.map((s) => s[0]);
    if (colours.every((c) => c >>> 24 === 255)) at = colours.map((c) => over(c, [0, 0, 0]));
    else at = at && colours.flatMap((c) => at.map((u) => over(c, u)));
  }
  return at;
}

// a letter's own size on a key is large text (WCAG: 3:1), a candidate's and a small label's is not far from it
const LEAST = 3;

/** Texts and icons of [scene] too near what is under them: `{out: [{what, ink, on, ratio}], pictures}`, pictures how many are over one. */
function faint(scene, under, name) {
  const out = [];
  let pictures = 0;
  const look = (ops, below, what) => ops.forEach((op, i) => {
    if (op.op !== 'text' && (op.op !== 'icon' || (op.raster && !op.tintMask))) return;
    const [x, y] = op.op === 'text' ? [op.x + op.size / 4, op.baseline - op.size / 3] : [(op.box[0] + op.box[2]) / 2, (op.box[1] + op.box[3]) / 2];
    const at = ground([...below, ...ops.slice(0, i)], under, x, y);
    if (!at) { pictures++; return; }
    const c = op.op === 'icon' ? op.tint : op.color;
    const worst = at.map((u) => ({ on: u, ink: over(c, u) })).map((v) => ({ ...v, r: ratio(v.ink, v.on) })).sort((a, b) => a.r - b.r)[0];
    if (worst.r < LEAST) out.push({ what: what || op.text || op.name, ink: hex(worst.ink), on: hex(worst.on), ratio: worst.r });
  });
  look(scene.base, [], null);
  scene.keys.forEach((k, i) => {
    // the first text or icon of a key is what it says; the rest are its corner marks, faint on purpose
    const ops = scene.faces[i].get(k.states.join(' ')) || [];
    const first = ops.findIndex((o) => o.op === 'text' || o.op === 'icon');
    look(first < 0 ? [] : ops.slice(0, first + 1), scene.base, name || k.label || k.role || k.id);
  });
  return { out, pictures };
}

/** What a reader of the theme [d] would find hard to read, by the version it is in. */
function readability(d) {
  const { E, M } = K;
  const read = E.readTheme(d.xml, null, null);
  if (!read.ok) return [];
  const lines = [];
  let pictures = 0;
  for (const variant of read.theme.variants) {
    const dark = variant === 'dark';
    const env = Object.assign({}, M.ENV, { dark });
    const found = new Map();
    const add = (where, r) => {
      pictures += r.pictures;
      for (const f of r.out) {
        const key = where + '|' + f.ink + '|' + f.on;
        if (!found.has(key)) found.set(key, { where, ...f, whats: new Set() });
        found.get(key).whats.add(f.what);
      }
    };
    let under = null;
    for (const board of ['qwerty', 'nine', 'number']) {
      const e = M.envJson(E, env);
      if (board === 'number') e.input = { field: 'number', ime: 'pinyin', pad: 'full' };
      const r = M.check(E, d, board, e, null);
      if (!r.scene) continue;
      under ??= ground(r.scene.scene.base, null, 1, 1);
      add('键', faint(r.scene.scene, null));
    }
    const envj = M.envJson(E, env);
    const bar = E.buildBar(read.theme, envj);
    if (bar.ok) add('候选栏', faint(bar.scene.scene, under));
    for (const [where, req] of [
      ['按键气泡', { kind: 'preview', text: 'a', keyWidth: 100 }],
      ['长按弹出', { kind: 'keys', labels: ['一', '二'], rows: [[0, 1]], columns: 2, selected: 1 }],
      ['菜单', { kind: 'menu', cells: [{ label: '一' }, { label: '二' }], order: [0, 1], selected: 0 }],
    ]) {
      const p = E.buildPopup(read.theme, envj, req);
      if (p.ok) add(where, faint(p.scene.scene, under));
    }
    const looks = E.looks(read.theme, envj);
    // the bar's own ground over the keyboard's (none known where it is a picture), then the icons'
    let on = looks.ok && under && bar.ok ? ground(bar.scene.scene.base, under, 1, 1) : null;
    if (on && looks.looks.toolbar.fill) on = on.map((u) => over(parseInt(looks.looks.toolbar.fill.slice(1), 16), u));
    if (on) {
      const icon = parseInt(looks.looks.toolbar.icon.slice(1), 16);
      const worst = on.map((u) => ({ u, r: ratio(over(icon, u), u) })).sort((a, b) => a.r - b.r)[0];
      if (worst.r < LEAST) found.set('toolbar', { where: '工具栏', ink: hex(over(icon, worst.u)), on: hex(worst.u), ratio: worst.r, whats: new Set(['图标']) });
    }
    for (const f of found.values()) {
      const whats = [...f.whats];
      lines.push((dark ? '深色' : '浅色') + '，' + f.where + '：' + whats.slice(0, 6).join(' ') + (whats.length > 6 ? ' 等 ' + whats.length + ' 个' : '')
        + ' 是 ' + f.ink + ' 画在 ' + f.on + ' 上，对比度 ' + (Math.floor(f.ratio * 10) / 10).toFixed(1) + '，低于 ' + LEAST + '，不好认');
    }
  }
  if (pictures) lines.push('有的字画在图片上，这里算不出对比度：看预览图');
  return lines;
}

// ---- what the app tells a keyboard ----

const { TABLES } = K.M;
const IME_NAMES = { pinyin: '拼音', shuangpin: '双拼', english: 'English', wubi: '五笔', wubipinyin: '五笔拼音', cangjie: '仓颉', ziranma: '自然码', erbi: '二笔', stroke: '笔画' };
const kindOf = (ime) => (TABLES[ime] ? 'table' : ime);

/** The engine's EnvJson for [shot] on a keyboard of [family]. */
function envOf(shot, family) {
  const { E, M } = K;
  const e = M.envJson(E, Object.assign({}, M.ENV, { dark: !!shot.dark, landscape: !!shot.landscape, form: shot.form || 'normal', shift: shot.shift || 'none', ime: shot.ime || 'pinyin', field: shot.field || 'text' }));
  if (family === 'number') {
    e.input = { field: 'number', ime: 'pinyin', pad: 'full' };
    return e;
  }
  const ime = shot.ime || 'pinyin';
  e.input = Object.assign({ field: shot.field || 'text', ime }, e.input);
  // 微软's asks the most of a layout: a ; key
  if (ime === 'shuangpin' && family !== 'luan17') e.input.schemeTypes = ['semicolon'];
  if (shot.composing) e.input.composing = true;
  if (shot.lookingUp) e.input.lookingUp = true;
  const marks = (e.texts || {}).punctuation || {};
  e.texts = Object.assign({}, e.texts, { imeName: IME_NAMES[ime] || ime, comma: marks[','] || ',', period: marks['.'] || '.' });
  return M.tellBoard(e, family);
}

// the states in which the app's own keyboards show other keys
const STATES = [
  { title: '平时' }, { title: '打拼音时', composing: true, typing: true }, { title: '打五笔时', ime: 'wubi', composing: true, typing: true },
  { title: '五笔', ime: 'wubi' }, { title: '二笔', ime: 'erbi' }, { title: '二笔开着「拼」时', ime: 'erbi', lookingUp: true }, { title: '仓颉', ime: 'cangjie' },
  { title: '双拼（微软）', ime: 'shuangpin' }, { title: '英文', ime: 'english' }, { title: '网址框', field: 'url' }, { title: '邮箱框', field: 'email' },
];

/** The keys of [layout] (a built-in's name, or one read) in each of STATES that [ims] have (none: a board of no input method): `[{...state, keys, classes}]`. */
function inStates(layout, family, ims) {
  const { E } = K;
  const theme = E.readTheme(E.themeSource('material'), null, null).theme;
  const out = [];
  for (const state of ims.length ? STATES : STATES.slice(0, 1)) {
    const ime = state.ime || (ims.includes('pinyin') || !ims.length ? 'pinyin' : ims[0]);
    if (ims.length && !ims.includes(kindOf(ime))) continue;
    const env = envOf({ ...state, ime }, family);
    const s = E.buildScene(layout, theme, env);
    if (s.ok) out.push({ ...state, keys: s.scene.json().keys, classes: E.keyClasses(layout, theme, env).classes || {} });
    else if (!out.length) stop(s.problems.map((p) => p.message).join('；'));
  }
  return out;
}
const ALL_IMS = ['pinyin', 'shuangpin', 'english', 'table'];

// keys the app's keyboards show one at a time in one place
const PLACES = [['shift', 'apostrophe', 'reset', 'lookup', 'lookup-on'], ['enter', 'confirm'], ['comma', 'slash', 'at'], ['period', 'dot']];

/** What [states] (inStates) show of a place whose keys are no longer in one place, or that is left empty while typing. */
function movedApart(states) {
  const what = (k) => k.role || k.id;
  const lines = [];
  for (const place of PLACES) {
    const shows = (s, name) => s.keys.some((k) => what(k) === name);
    // one there together with another of the place has a place of its own: the nine keys' 拼, beside 重输
    const seen = place.map((name) => ({ name, state: states.find((s) => shows(s, name)) }))
      .filter((x, i) => x.state && !place.slice(0, i).some((name) => states.some((s) => shows(s, name) && shows(s, x.name))));
    if (!seen.length) continue;
    const others = (s) => s.keys.filter((k) => !place.includes(what(k))).map((k) => k.id);
    // its place among the keys both states show, so one that is there in one of them alone (; or .com) moves nothing
    const rank = (x, y) => {
      const there = new Set(others(y.state));
      return x.state.keys.slice(0, x.state.keys.findIndex((k) => what(k) === x.name)).filter((k) => !place.includes(what(k)) && there.has(k.id)).length;
    };
    const [first, ...rest] = seen;
    const both = (x, y) => [x, y].some((s) => s.state.keys.some((k) => what(k) === x.name) && s.state.keys.some((k) => what(k) === y.name));
    const away = rest.filter((x) => !both(first, x) && rank(first, x) !== rank(x, first));
    if (away.length) lines.push('同一个位置轮流出现的键分开了：' + first.name + '（' + first.state.title + '）和 ' + away.map((x) => x.name + '（' + x.state.title + '）').join('、') + '。App 里它们在一个位置，分开以后换状态时别的键会跳走；有意的可以留，不然整组挪到一起');
    const empty = (s) => !place.some((name) => shows(s, name));
    const gone = states.find((s) => s.typing && empty(s) && !empty(states.find((x) => !x.typing && x.ime === s.ime)));
    if (gone) lines.push('同一个位置轮流出现的键缺了一个：' + seen.map((x) => x.name).join('、') + ' 平时在，' + gone.title + '不见了，要补上 ' + place.filter((n) => !seen.some((x) => x.name === n)).join(' 或 '));
  }
  return lines;
}

// ---- the commands ----

const said = (level, at, p) => level + ' ' + (p.line ? at + ':' + p.line + ' ' : '') + p.message;

/** `{errors, lines, doc|xml}`: [got] checked as its page checks it before saving. */
async function checked(got, opts) {
  const { E, L, M, LM, FORMAT } = K;
  const lines = [];
  if (got.kind === 'theme') {
    const has = new Set(E.layouts());
    const r = M.exportCheck(E, L, FORMAT, got.doc, M.BOARDS.filter((b) => has.has(b)), M.envJson(E, M.ENV));
    const errors = [...got.problems.map((message) => ({ message })), ...r.errors];
    for (const p of errors) lines.push(said('错误', 'theme.xml', p));
    for (const p of r.warnings) lines.push(said('警告', 'theme.xml', p));
    for (const n of got.notes) lines.push('提示 ' + n);
    if (r.minApp) lines.push('提示 ' + M.minAppNotice(r.minApp.version) + '（打包时写进 <meta min-app>）');
    if (!errors.length) for (const l of readability(got.doc)) lines.push('建议 ' + l);
    return { errors: errors.length, warnings: r.warnings.length, lines, doc: r.minApp ? r.minApp.doc : got.doc, name: M.themeName(got.doc.xml) };
  }
  const theme = E.readTheme((await themeGiven(opts.theme)).xml, null, null);
  if (!theme.ok) stop('--theme 的主题读不出：' + theme.problems[0].message);
  const r = LM.check(E, got.xml, LM.ENV, theme.theme, null, APP);
  const save = LM.saveCheck(E, got.xml, APP, theme.theme);
  // a row too wide everywhere is said once: the check names the screen it saw it on
  const errors = r.problems.filter((p, i) => p.level === 'error' && !r.problems.some((x, j) => j < i && x.line === p.line && x.message.split('：').pop() === p.message.split('：').pop()));
  for (const p of save.errors) if (!errors.some((x) => x.message === p.message)) errors.push(p);
  const warnings = r.problems.filter((p) => p.level !== 'error');
  // the page names a field, a file's writer needs the attribute
  const named = (p) => (p.attr && p.attr !== 'popup' && !p.message.includes(p.attr) ? { ...p, message: p.message + '（' + p.attr + '=）' } : p);
  for (const p of errors) lines.push(said('错误', '第', named(p)));
  for (const p of warnings) lines.push(said('警告', '第', named(p)));
  if (!errors.length && r.report) {
    lines.push('提示 能给这些输入法用：' + (Array.from(r.report.ims || []).join('、') || '无（数字键盘、符号面板是全局的）'));
    if (LM.tablesWords(r.report)) lines.push('提示 ' + LM.tablesWords(r.report));
    if (r.report.minApp) lines.push('提示 要 App ' + r.report.minApp + ' 或更新');
    if (r.layout) for (const l of movedApart(inStates(r.layout, r.layout.family, Array.from(r.report.ims || [])))) lines.push('建议 ' + l);
  }
  return { errors: errors.length, warnings: warnings.length, lines, xml: save.xml, name: (r.info || {}).name };
}

function report(got, r) {
  console.log((got.kind === 'theme' ? '主题' : '布局') + '「' + (r.name ?? '？') + '」，按幽默输入法 ' + APP + ' 的规则检查');
  for (const l of r.lines) console.log(l.replace(/ 第:(\d+) /, ' 第 $1 行 '));
  console.log(r.errors ? '结果：App 会拒收，' + r.errors + ' 个错误要改' : '结果：App 能导入' + (r.warnings ? '，' + r.warnings + ' 条警告' : ''));
}

const examplesOf = (file) => JSON.parse(readFileSync(join(EXAMPLES, file), 'utf8'));

/** The keys written in the layout [xml], those of the app's rows it includes in their place: `[{a, when}]`, [when] its row's too. */
function written(xml, outer = []) {
  const { E, F } = K;
  const parts = ['row', 'include', 'key'].flatMap((name) => F.elements(xml, name).map((e) => ({ name, start: e.start, a: Object.fromEntries(e.attrs) }))).sort((x, y) => x.start - y.start);
  const ends = [...xml.replace(/<!--[\s\S]*?-->/g, (c) => ' '.repeat(c.length)).matchAll(/<\/row\s*>/g)].map((m) => m.index);
  const out = [];
  let row = null;
  for (const p of parts) {
    if (row && ends.some((e) => e > row.start && e < p.start)) row = null;
    if (p.name === 'row') { row = p; continue; }
    const when = [...outer, row && row.a.when && '整行 when="' + row.a.when + '"', p.a.when && 'when="' + p.a.when + '"'].filter(Boolean);
    if (p.name === 'include') out.push(...written(E.layoutSource(p.a.src) || '', when));
    else out.push({ a: p.a, when: when.join('，并且 ') });
  }
  return out;
}

const COMMANDS = {
  help() { console.log(HELP); },

  list() {
    const { E, LM } = K;
    console.log('幽默输入法 ' + APP + '，主题格式 4.0\n\n主题示例（new theme --from）：');
    for (const e of examplesOf('examples.json')) console.log('  ' + e.id + '  ' + e.label + '：' + e.note);
    console.log('内置主题：\n  ' + E.themes().join('  '));
    console.log('\n布局示例（new layout --from）：');
    for (const e of examplesOf('layouts/layouts.json')) console.log('  ' + e.id + '  ' + e.note);
    console.log('内置键盘：');
    for (const b of E.layoutFormat().bases) console.log('  ' + b + '  ' + LM.BASE_LABEL[b]);
  },

  new([kind, out], opts) {
    const { E, F, M, LM } = K;
    if (!['theme', 'layout'].includes(kind) || !out || !opts.from) stop('用法：new theme <文件夹> --from <名字>，或 new layout <文件.layout> --from <名字> --id <id> --name <名字>');
    if (kind === 'theme') {
      emptyFolder(out);
      const example = examplesOf('examples.json').some((e) => e.id === opts.from) && opts.from;
      if (!example && !E.themes().includes(opts.from)) stop('没有叫 ' + opts.from + ' 的示例或内置主题：node youmo.mjs list');
      const d = example ? folder(join(EXAMPLES, example)).doc : M.fromBuiltin(E, opts.from);
      let xml = d.xml.replace(/<!--[\s\S]*?-->\n?/, '');
      if (opts.name) xml = M.withName(xml, opts.name);
      writeAll(out, [['theme.xml', xml], ...Object.entries(d.files)]);
      console.log('写好了 ' + join(out, 'theme.xml') + (Object.keys(d.files).length ? '，和 ' + Object.keys(d.files).join('、') : ''));
      return;
    }
    const format = E.layoutFormat();
    if (existsSync(out)) stop(out + ' 已经有了：换个文件名');
    const example = examplesOf('layouts/layouts.json').some((e) => e.id === opts.from) && opts.from;
    if (!example && !format.bases.includes(opts.from)) stop('没有叫 ' + opts.from + ' 的示例或内置键盘：node youmo.mjs list');
    const why = !opts.id || !opts.name ? '--id 和 --name 都要给' : LM.idProblem(opts.id, format) || LM.nameProblem(opts.name, format);
    if (why) stop(why);
    const xml = example
      ? LM.fromExample(E, { id: example, xml: readFileSync(join(EXAMPLES, 'layouts', example + '.layout'), 'utf8') }, opts.id, opts.name)
      : LM.fromBuiltin(E, opts.from, opts.id, opts.name);
    writeNew(out, xml);
    console.log('写好了 ' + out);
  },

  async keys([what]) {
    const { E, M, LM } = K;
    if (!what) stop('用法：keys <内置键盘 | 文件.layout>');
    let layout = what;
    let xml = E.layouts().includes(what) ? E.layoutSource(what) : null;
    if (!xml) {
      const got = await open(what);
      if (got.kind !== 'layout') stop(what + ' 不是布局');
      const r = E.readOwnLayout(got.xml);
      if (!r.ok) stop('读不出：' + r.problems.map((p) => '第 ' + p.line + ' 行 ' + p.message).join('；'));
      layout = r.layout;
      xml = got.xml;
    }
    const own = typeof layout !== 'string';
    const family = own ? layout.family : E.layout(layout).family;
    const states = inStates(layout, family, own ? Array.from(E.checkLayout(xml, APP, null).ims || []) : family === 'letters' ? ALL_IMS : []);
    console.log('选择器写 ' + (own ? layout.id : layout) + '/<id>。同一个 id 可以有几行，由 when= 决定出哪一个');
    console.log('id | 种类 | 角色 | class | 显示 | 按键名 | 什么时候出现（没写：一直在）');
    for (const { a, when } of written(xml)) {
      const state = states.find((s) => s.keys.some((k) => k.id === a.id));
      const k = state && state.keys.find((x) => x.id === a.id);
      const label = (k && k.label) || (a.label && !a.label.includes('{') ? a.label : null) || (a.icon ? '（图标）' : a.label || '（图标）');
      console.log([a.id, (k && k.kind) || a.kind || '-', a.role || '-', ((state && state.classes[a.id]) || []).join(' ') || a.class || '-', label.replace(/\n/g, ' '), a.shortcut || (k && k.shortcut) || '-', when || '-'].join(' | '));
    }
  },

  async check([path], opts) {
    if (!path) stop('用法：check <文件 | 文件夹>');
    const got = await open(path);
    const r = await checked(got, opts);
    report(got, r);
    if (r.errors) process.exitCode = 1;
  },

  async pack([path, out], opts) {
    const { L, M } = K;
    if (!path || !out) stop('用法：pack <文件夹> <文件.theme>，或 pack <文件.layout> <另一个文件.layout>');
    const got = await open(path);
    const suffix = got.kind === 'theme' ? '.theme' : '.layout';
    if (extname(out) !== suffix) stop('写出的文件要以 ' + suffix + ' 结尾，App 按它认');
    const source = basename(path) === 'theme.xml' ? dirname(resolve(path)) : path;
    if (statSync(source).isDirectory() && within(out, source)) stop(out + ' 在主题自己的文件夹里：写到别处');
    if (real(out) === real(path)) stop(out + ' 就是原来的文件：换个名字');
    const r = await checked(got, opts);
    report(got, r);
    if (r.errors) { process.exitCode = 1; console.log('没有写 ' + out); return; }
    const bytes = got.kind === 'theme' ? M.save(L, r.doc).bytes : new TextEncoder().encode(r.xml);
    writeNew(out, bytes);
    console.log('写好了 ' + out + '，' + Math.ceil(bytes.length / 1024) + ' KB');
  },

  async unpack([path, out]) {
    if (!path || !out) stop('用法：unpack <文件.theme> <文件夹>');
    emptyFolder(out);
    const got = await open(path);
    if (got.kind !== 'theme') stop('布局不用解包：.layout 就是一个 XML 文件');
    const [files, layouts] = [Object.keys(got.doc.files), Object.keys(got.doc.layouts)];
    const names = [...files, ...layouts];
    const bad = files.find((n) => !safeName(n, out)) ?? layouts.find((n) => !safeName(n, join(out, 'layouts')));
    if (bad != null) stop('包里有不能用的文件名，没有解包：' + JSON.stringify(bad));
    writeAll(out, [['theme.xml', got.doc.xml], ...Object.entries(got.doc.files), ...Object.entries(got.doc.layouts).map(([n, t]) => ['layouts/' + n, t])]);
    for (const n of got.notes) console.log('提示 ' + n);
    console.log('解到 ' + out + '：theme.xml' + names.map((n) => '、' + n).join(''));
  },

  async preview([path, out], opts) {
    if (!path || !/\.(png|html)$/.test(out || '')) stop('用法：preview <文件 | 文件夹> <图.png | 页.html> [选项]');
    choices(opts);
    const got = await open(path);
    if (got.kind === 'layout' && opts.layout != null) stop('--layout 是给主题用的：' + path + ' 自己就是布局');
    if (got.kind === 'theme' && opts.theme != null) stop('--theme 是给布局用的：' + path + ' 自己就是主题');
    if (opts.board != null && (got.kind === 'layout' || opts.layout != null)) stop('--board 画的是 App 自带的键盘，和自己的布局只能用一样：去掉 --board，画的就是你的布局');
    let d = got.doc;
    let own = null;
    if (got.kind === 'layout') {
      own = got.xml;
      d = await themeGiven(opts.theme);
    } else if (opts.layout) {
      const l = await open(opts.layout);
      if (l.kind !== 'layout') stop(opts.layout + ' 不是布局');
      own = l.xml;
    }
    const { E, F } = K;
    const read = E.readTheme(d.xml, null, null);
    if (!read.ok) stop('主题读不出，先跑 check：第 ' + read.problems[0].line + ' 行 ' + read.problems[0].message);
    if (own) {
      const r = E.readOwnLayout(own);
      if (!r.ok) stop('布局读不出，先跑 check：第 ' + r.problems[0].line + ' 行 ' + r.problems[0].message);
    }
    const files = Object.fromEntries(Object.entries(d.files).filter(([n]) => /\.(png|jpe?g|webp|ttf|otf|svg)$/i.test(n) || F.isNamed(d.xml, n)).map(([n, b]) => [n, Buffer.from(b).toString('base64')]));
    const mine = own && E.readOwnLayout(own).layout;
    const shots = shotsOf(read.theme, own ? { family: mine.family, ims: Array.from(E.checkLayout(own, APP, null).ims || []) } : null, opts, got.kind === 'layout');
    for (const shot of shots.list) {
      const board = shot.board === '@own' ? mine : shot.board;
      shot.env = envOf(shot, typeof board === 'string' ? E.layout(board).family : board.family);
      const drawn = K.M.check(E, d, board, shot.env, null);
      if (!drawn.scene) stop((shot.title || '这块键盘') + ' 画不出：' + drawn.problems.map((p) => p.message).join('；'));
      if (shot.pressed && !drawn.scene.json().keys.some((k) => k.id === shot.pressed)) stop('这块键盘这时没有 id 是 ' + shot.pressed + ' 的键：node youmo.mjs keys 看有哪些、什么时候出现');
    }
    const job = { xml: d.xml, files, layouts: { ...d.layouts }, own, shots };
    const html = pageOf(job);
    if (out.endsWith('.html')) {
      writeNew(out, html);
      console.log('写好了 ' + out + '：用浏览器打开就能看');
      return;
    }
    const png = await inBrowser(html, 'globalThis.youmoShown', opts, () => {
      const name = out.replace(/\.png$/, '');
      let page = name + '.html';
      for (let n = 2; existsSync(page); n++) page = name + '-' + n + '.html';
      writeNew(page, html);
      return '改写成了 ' + page + '：让用户用浏览器打开它看，或者把做好的文件在网页制作页里打开看';
    });
    writeNew(out, png);
    console.log('写好了 ' + out);
  },

  async svg2png([path, out, size], opts) {
    const m = /^(\d{1,4})x(\d{1,4})$/.exec(size || '');
    const jpeg = /\.jpe?g$/.test(out || '');
    if (!path || !(jpeg || /\.png$/.test(out || '')) || !m) stop('用法：svg2png <图.svg> <图.png 或 .jpg> <宽>x<高>，如 192x48');
    const svg = Buffer.from(bytesOf(path)).toString('base64');
    const html = `<!doctype html><meta charset="utf-8">${CSP}<script>
globalThis.youmoShown = (async () => {
  const i = new Image();
  i.src = 'data:image/svg+xml;base64,${svg}';
  await i.decode();
  const c = Object.assign(document.createElement('canvas'), { width: ${m[1]}, height: ${m[2]} });
  c.getContext('2d').drawImage(i, 0, 0, c.width, c.height);
  return c.toDataURL('image/${jpeg ? 'jpeg' : 'png'}', 0.88);
})();</script>`;
    writeNew(out, await inBrowser(html, 'globalThis.youmoShown', opts, () => '用别的办法画 PNG（Python 的 Pillow、ImageMagick，或者自己用 Node 的 zlib 写）'));
    console.log('写好了 ' + out + '，' + m[1] + '×' + m[2]);
  },
};

// ---- pictures ----

// one keyboard's: any of these given draws it alone
const ONE = ['board', 'dark', 'landscape', ...FORMS, 'shift', 'ime', 'composing', 'looking-up', 'field', 'bar', 'show', 'pressed'];

/** Refuses what [opts] ask a picture of and there is none of: drawn as something else it would be believed. */
function choices(opts) {
  const { M } = K;
  const all = { board: M.BOARDS, shift: ['none', 'once', 'lock'], ime: M.IMES, field: M.FIELDS, bar: ['typing', 'idle', 'none'], show: ['preview', 'keys', 'menu'] };
  for (const [k, list] of Object.entries(all)) if (opts[k] != null && !list.includes(opts[k])) stop('--' + k + ' 没有 ' + (opts[k] || '空的') + ' 这一种。有 ' + list.join('、'));
  if (FORMS.filter((f) => opts[f]).length > 1) stop('--' + FORMS.join('、--') + ' 只能用一个');
  if (opts.composing && ['english', 'stroke'].includes(opts.ime)) stop('--composing：打' + IME_NAMES[opts.ime] + '时键盘上的键不变，去掉它');
  if (opts['looking-up'] && !(TABLES[opts.ime] || {}).tableLookUp) stop('--looking-up 要和 --ime 一起用，只有这几种码表有「拼」键：' + Object.keys(TABLES).filter((t) => TABLES[t].tableLookUp).join('、'));
}

function shotsOf(theme, layout, opts, ofLayout) {
  // one the layout is for: 乱序17's is 双拼
  const first = layout && layout.ims.length && !layout.ims.includes('pinyin') ? layout.ims[0] : 'pinyin';
  if (ONE.some((k) => opts[k])) {
    const ime = opts.ime || first;
    if (layout && layout.ims.length && !layout.ims.includes(kindOf(ime))) stop('这块布局不能给 ' + IME_NAMES[ime] + '（' + ime + '）用，能给 ' + layout.ims.map((i) => (i === 'table' ? '码表（' + Object.keys(TABLES).join('、') + '）' : i)).join('、'));
    const board = opts.board || (layout ? '@own' : ime === 'stroke' ? 'stroke' : 'qwerty');
    if (opts.composing && (layout ? !layout.ims.length : ['number', 'symbols'].includes(board))) stop('--composing：数字键盘、符号面板打字时不变，去掉它');
    return { columns: 1, scale: 1, list: [{ board, title: '', dark: !!opts.dark, landscape: !!opts.landscape, form: FORMS.find((f) => opts[f]) || 'normal', shift: opts.shift || 'none', ime, composing: !!opts.composing, lookingUp: !!opts['looking-up'], field: opts.field || 'text', bar: opts.bar === 'none' ? '' : opts.bar || 'typing', show: opts.show || '', pressed: opts.pressed || null }] };
  }
  const list = [];
  const tones = ofLayout ? [theme.variants[0] === 'dark'] : theme.variants.map((v) => v === 'dark');
  const rows = layout ? [
    { title: '竖屏', bar: 'idle' },
    { title: first === 'pinyin' ? '打拼音时' : '打字时', bar: 'typing', composing: true, any: true },
    { title: '按了 ⇧', bar: 'idle', shift: 'once', of: 'letters' },
    { title: '英文', bar: 'idle', ime: 'english' },
    { title: '打双拼时（微软方案，多一个 ; 键）', bar: 'typing', ime: 'shuangpin', composing: true, of: 'letters' },
    { title: '打五笔、五笔拼音时', bar: 'typing', ime: 'wubi', composing: true },
    { title: '二笔（多一个 ; 键，⇧ 是「拼」）', bar: 'idle', ime: 'erbi' },
    { title: '网址框', bar: 'idle', field: 'url', any: true },
    { title: '横屏', bar: 'typing', landscape: true, composing: true },
    { title: '横屏分体', bar: 'typing', landscape: true, form: 'split', composing: true },
  ].filter((r) => (!r.of || r.of === layout.family) && (!r.any || layout.ims.length) && (!r.ime || layout.ims.includes(kindOf(r.ime))))
    .map((r) => ({ board: '@own', ime: first, ...r, composing: !!r.composing && layout.ims.length > 0 })) : [
    { board: 'qwerty', title: '26 键，按住一个键', bar: 'typing', show: 'preview', pressed: 'b' },
    { board: 'qwerty', title: '26 键，长按', bar: 'idle', show: 'keys', shift: 'once' },
    { board: 'nine', title: '九键', bar: 'typing' },
    { board: 'number', title: '数字，菜单', bar: 'idle', show: 'menu' },
    { board: 'qwerty', title: '横屏', bar: 'typing', landscape: true },
  ];
  for (const r of rows) for (const dark of tones) list.push({ form: 'normal', shift: 'none', ime: 'pinyin', field: 'text', show: '', pressed: null, landscape: false, ...r, dark, title: (ofLayout ? '' : dark ? '深色 · ' : '浅色 · ') + r.title });
  return { columns: ofLayout ? 2 : tones.length, scale: 0.6, list };
}

const CSP = `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src blob: data:; font-src blob: data:; style-src 'unsafe-inline'; script-src 'unsafe-inline' 'wasm-unsafe-eval'; connect-src blob: data:">`;
const FONTS = [['Youmo Latin', 400, 'latin-400'], ['Youmo Latin', 700, 'latin-700'], ['Youmo Han', 400, 'han-400'], ['Youmo Han', 700, 'han-700']];

/** One page that draws [job] by itself: the engine, the fonts and the theme all in it. */
function pageOf(job) {
  const faces = FONTS.map(([family, weight, f]) => `@font-face { font-family: "${family}"; font-weight: ${weight}; src: url(data:font/woff2;base64,${readFileSync(join(LIB, 'fonts', f + '.woff2')).toString('base64')}) format("woff2"); }`).join('\n');
  const data = JSON.stringify({ ...job, format: K.FORMAT, icons: json('youmo-engine-icons.json'), barIcons: json('youmo-bar-icons.json') }).replace(/</g, '\\u003c');
  const scripts = [...PAGE_SCRIPTS.map(text), text('drawn.js'), text('engine.cjs'), 'globalThis.youmoJob = ' + data + ';', readFileSync(join(HERE, 'preview.js'), 'utf8')];
  return `<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">${CSP}<title>预览</title>
<style>body { margin: 16px; background: #888; } canvas { max-width: 100%; height: auto; }
${faces}</style></head><body>
${scripts.map((s) => '<script>' + s + '</script>').join('\n')}
</body></html>`;
}

/** The Chromium browsers this machine may have: Firefox and Safari cannot be driven this way. */
function browsers(given) {
  if (given) return [given];
  const env = [process.env.YOUMO_BROWSER, process.env.CHROMIUM, process.env.CHROME_PATH, process.env.PUPPETEER_EXECUTABLE_PATH].filter(Boolean);
  const mac = ['Google Chrome', 'Microsoft Edge', 'Chromium', 'Brave Browser', 'Vivaldi'].flatMap((n) => ['/Applications', join(homedir(), 'Applications')].map((d) => join(d, n + '.app', 'Contents', 'MacOS', n)));
  const windows = [process.env.PROGRAMFILES, process.env['PROGRAMFILES(X86)'], process.env.LOCALAPPDATA].filter(Boolean)
    .flatMap((d) => [join(d, 'Microsoft', 'Edge', 'Application', 'msedge.exe'), join(d, 'Google', 'Chrome', 'Application', 'chrome.exe')]);
  const path = (process.env.PATH || '').split(process.platform === 'win32' ? ';' : ':').filter(Boolean);
  const linux = ['google-chrome-stable', 'google-chrome', 'chromium', 'chromium-browser', 'microsoft-edge', 'brave-browser', 'chrome', 'chrome-headless-shell'].flatMap((n) => path.map((d) => join(d, n)));
  const cached = [];
  for (const dir of [process.env.PLAYWRIGHT_BROWSERS_PATH, join(homedir(), 'Library', 'Caches', 'ms-playwright'), join(homedir(), '.cache', 'ms-playwright'), join(homedir(), 'AppData', 'Local', 'ms-playwright'), '/opt/pw-browsers', join(homedir(), '.cache', 'puppeteer', 'chrome'), join(homedir(), '.cache', 'puppeteer', 'chrome-headless-shell')]) {
    if (!dir || !existsSync(dir)) continue;
    for (const v of readdirSync(dir).filter((x) => !/firefox|webkit|ffmpeg/.test(x)).sort().reverse()) {
      const at = join(dir, v);
      if (!statSync(at).isDirectory()) continue;
      for (const sub of readdirSync(at)) {
        for (const exe of ['chrome', 'chrome.exe', 'headless_shell', 'headless_shell.exe', 'chrome-headless-shell', 'chrome-headless-shell.exe', join('Chromium.app', 'Contents', 'MacOS', 'Chromium'), join('Google Chrome for Testing.app', 'Contents', 'MacOS', 'Google Chrome for Testing')]) cached.push(join(at, sub, exe));
      }
    }
  }
  return [...env, ...mac, ...windows, ...linux, ...cached].filter((p) => existsSync(p));
}

const WAIT_MS = 60000;

/** The PNG [expression] (a promise of a data: URL) gives in [html], run in a browser of this machine; none: [without] says what then. */
async function inBrowser(html, expression, opts, without) {
  const asRoot = !!process.getuid && process.getuid() === 0;
  const noSandbox = opts['no-sandbox'] || asRoot;
  const found = browsers(opts.browser);
  if (!found.length) stop('这台机器上没找到 Chrome、Edge 或 Chromium，画不出 PNG。' + without() + '。有的话用 --browser <程序> 指给它');
  if (noSandbox) console.log('提示 浏览器没有开沙盒（' + (opts['no-sandbox'] ? '--no-sandbox' : '用 root 运行时它开不了') + '）：只画自己信得过的文件');
  const dir = mkdtempSync(join(tmpdir(), 'youmo-preview-'));
  let last = null;
  try {
    writeFileSync(join(dir, 'page.html'), html);
    for (const exe of found) {
      try {
        const url = await driven(exe, dir, pathToFileURL(join(dir, 'page.html')).href, expression, noSandbox);
        return Buffer.from(url.slice(url.indexOf(',') + 1), 'base64');
      } catch (e) {
        if (e instanceof Told) throw e;
        last = exe + '：' + firstLine(e);
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
  return stop('浏览器没画出来（' + last + '）。在容器里可以加 --no-sandbox 再试。' + without());
}

/** DevTools over a pipe: no port is opened, and the browser is told to reach no host. */
async function driven(exe, dir, url, expression, noSandbox) {
  const proc = spawn(exe, ['--headless', '--disable-gpu', ...(noSandbox ? ['--no-sandbox'] : []), '--remote-debugging-pipe', '--user-data-dir=' + join(dir, 'profile'),
    '--no-first-run', '--no-default-browser-check', '--disable-background-networking', '--disable-component-update', '--disable-sync', '--disable-extensions',
    '--host-resolver-rules=MAP * ~NOTFOUND', '--force-color-profile=srgb', 'about:blank'], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
  const gone = new Promise((_, fail) => { proc.once('error', fail); proc.once('exit', (code) => fail(new Error('退出了，退出码 ' + code))); });
  gone.catch(() => {});
  let clock;
  const late = new Promise((_, fail) => { clock = setTimeout(() => fail(new Error('等了 ' + WAIT_MS / 1000 + ' 秒没有结果')), WAIT_MS); });
  const waiting = new Map();
  let id = 0;
  let rest = [];
  proc.stdio[4].on('data', (chunk) => {
    let at = 0;
    for (let end; (end = chunk.indexOf(0, at)) >= 0; at = end + 1) {
      const m = JSON.parse(Buffer.concat([...rest, chunk.subarray(at, end)]).toString('utf8'));
      rest = [];
      if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); }
    }
    rest.push(chunk.subarray(at));
  });
  proc.stdio[3].on('error', () => {});
  const send = (method, params = {}, sessionId) => Promise.race([gone, late, new Promise((done, fail) => {
    waiting.set(++id, (m) => (m.error ? fail(new Error(method + ': ' + m.error.message)) : done(m.result)));
    proc.stdio[3].write(JSON.stringify({ id, method, params, sessionId }) + '\0');
  })]);
  try {
    const { targetId } = await send('Target.createTarget', { url });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    // the page is another document until it is loaded: asked again until its own promise is there
    for (;;) {
      const r = await send('Runtime.evaluate', { expression: `document.readyState === 'complete' && location.href !== 'about:blank' ? (${expression} ?? Promise.reject(new Error('页面没有画'))) : null`, awaitPromise: true, returnByValue: true }, sessionId);
      if (r.exceptionDetails) stop('画的时候出错：' + firstLine(r.exceptionDetails.exception?.description || r.exceptionDetails.text));
      if (typeof r.result.value === 'string') return r.result.value;
      await new Promise((ok) => setTimeout(ok, 50));
    }
  } finally {
    clearTimeout(clock);
    const exited = proc.exitCode != null || proc.signalCode != null ? null : new Promise((ok) => proc.once('exit', ok));
    proc.kill();
    if (exited) await Promise.race([exited, new Promise((ok) => setTimeout(ok, 5000).unref())]);
  }
}

try {
  const { words: [command = 'help', ...words], opts } = argumentsOf(process.argv.slice(2));
  if (!Object.hasOwn(COMMANDS, command)) stop('没有 ' + command + ' 这个命令。node youmo.mjs help 看用法');
  await COMMANDS[command](words, opts);
} catch (e) {
  // a file system's error names the call and the path; a broken file may bring out any other
  console.error(e instanceof Told ? e.message : (e && e.syscall ? '读写文件时出错：' : '出错了：') + firstLine(e));
  process.exitCode = 2;
}
