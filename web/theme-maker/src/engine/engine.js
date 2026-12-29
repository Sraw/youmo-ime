// YoumoEngine, the theme maker's library: the Rust engine (lib/engine-rs/ffi-web, WASM: its module gzipped, in base64)
// draws, checks and converts skins and 3.0 themes. Here the page's values are checked and written as the engine's bytes.
// Fallible answers are `{ok, problems: [{line, message}], warnings, …}`, never a throw: a user's file is data. The plain
// ones throw only on a wrongly typed value, the page's fault.
const DEFAULT_FAMILY = '"Youmo Latin", "Youmo Han", sans-serif';

class NotOfType extends Error {}

const wrong = (message) => { throw new NotOfType(message); };
const text = (v, what) => (typeof v === 'string' ? v : wrong(what + ': not a string'));
const optionalText = (v, what) => (v == null ? null : text(v, what));
const number = (v, what) => (Number.isFinite(v) ? v : wrong(what + ': not a number'));
const whole = (v, what) => (Number.isInteger(number(v, what)) && Math.abs(v) <= 0x7fffffff ? v : wrong(what + ': not a whole number'));
const array = (v, what) => (Array.isArray(v) ? v : wrong(what + ': not a list'));
const keysOf = (o, what) => (typeof o === 'object' ? Object.keys(o) : wrong(what + ': not an object'));
const textMap = (o, what, each) => (o == null ? [] : keysOf(o, what).map((k) => [k, text(o[k], each + ' ' + k)]));
const member = (o, name) => (o == null || o[name] == null ? null : o[name]);
const of = (v, type, what) => (v instanceof type ? v : wrong(what));
const context = (ctx, method) => {
  if (ctx == null || typeof ctx[method] !== 'function') wrong('ctx: not a 2D context');
};
// no instanceof: the page's realm may not be ours
const bytesOf = (v, what) => {
  if (v == null || typeof v.byteLength !== 'number') wrong(what + ': not a Uint8Array');
  return v.buffer == null ? new Uint8Array(v) : new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
};

const failed = (message) => ({ ok: false, problems: [{ line: 0, message }], warnings: [] });
const done = (members) => ({ ok: true, problems: [], warnings: [], ...members });

/** [answer]'s, or a wrongly typed value as its problem. */
function checked(answer) {
  try {
    return answer();
  } catch (e) {
    if (e instanceof NotOfType) return failed(e.message);
    throw e;
  }
}

// ------------------------------------------------------------------ the module

let compiled = null;
let running = null;
// made ahead: an old Chromium refuses an instance made at once on the page's thread
let spare = null;
let preparing = false;
let measuring = null;
let faultSaid = '';
// a skin's conversion, a crafted one's too, ends by then: SkinPlatform.stopped
let until = Infinity;
const SKIN_MS = 60_000;
// memory an instance grew to for a skin is never given back while it runs
const KEPT_BYTES = 64 << 20;

function imports() {
  const own = { exports: null };
  const read = (at, n) => FROM_UTF8.decode(new Uint8Array(own.exports.memory.buffer, at >>> 0, n));
  own.page = {
    measure(textAt, textLen, fontAt, fontLen, weight, size, out) {
      const m = measuring.measure(read(textAt, textLen), read(fontAt, fontLen), weight, size);
      // the view after the measure, as memory may have grown since the last
      const view = new DataView(own.exports.memory.buffer);
      m.forEach((v, i) => view.setFloat64((out >>> 0) + 8 * i, v, true));
    },
    legacy_text(at, n) {
      own.text = UTF8.encode(new TextDecoder('gb18030').decode(new Uint8Array(own.exports.memory.buffer, at >>> 0, n)));
      return own.text.length;
    },
    take_text(out) { new Uint8Array(own.exports.memory.buffer).set(own.text, out >>> 0); },
    late: () => (performance.now() > until ? 1 : 0),
    fault(at, n) {
      const said = read(at, n);
      console.error(said);
      // where in the Rust source is the first line: the console's, not the user's
      faultSaid = said.slice(said.indexOf('\n') + 1);
    },
  };
  return own;
}

function instanceNow() {
  const own = imports();
  own.exports = new WebAssembly.Instance(compiled, { page: own.page }).exports;
  return own.exports;
}

async function instanceLater() {
  const own = imports();
  own.exports = (await WebAssembly.instantiate(compiled, { page: own.page })).exports;
  return own.exports;
}

/** In a page only: node makes one when it is asked for. */
async function prepareSpare() {
  if (spare || preparing || typeof document === 'undefined') return;
  preparing = true;
  try {
    spare = await instanceLater();
  } catch (e) {
    console.error(e);
  } finally {
    preparing = false;
  }
}

/** Whether what stopped the engine is memory it could not have: Rust's allocator says nothing before its trap, a panic does. */
const outOfMemory = (e) => (faultSaid ? /capacity overflow/.test(faultSaid) : /unreachable|out of memory|allocation/i.test(e.message));

/** Question [name] as [write] writes what it takes: `{json, rest}`, the answer and the bytes after it; `rest` null where the engine fell, `memory` whether for want of it. */
function ask(name, write = () => {}) {
  const w = new Writer().text(name);
  write(w);
  const request = w.written();
  const length = request.reduce((n, b) => n + b.length, 0);
  try {
    if (!running) {
      running = spare || instanceNow();
      spare = null;
      prepareSpare();
    }
    const e = running;
    // the buffer after the call, which may grow the memory; an address past 2 GB comes negative
    const at = e.request(length) >>> 0;
    const into = new Uint8Array(e.memory.buffer, at, length);
    request.reduce((n, b) => (into.set(b, n), n + b.length), 0);
    const from = e.answer() >>> 0;
    const bytes = new Uint8Array(e.memory.buffer, from, e.answer_len()).slice();
    const n = new DataView(bytes.buffer).getInt32(0, true);
    return { json: JSON.parse(FROM_UTF8.decode(bytes.subarray(4, 4 + n))), rest: bytes.subarray(4 + n) };
  } catch (e) {
    // a fault of ours leaves the instance as it fell: the next question has a new one
    running = null;
    prepareSpare();
    const said = faultSaid || e.message || String(e);
    const memory = outOfMemory(e);
    faultSaid = '';
    return { json: failed('the engine failed: ' + said), rest: null, memory };
  }
}

/** A question of a skin's: `{json, rest}`, the engine's fall told as a broken file, which is what such a skin is, or as one too big for the memory there is. */
function askSkin(name, write) {
  until = performance.now() + SKIN_MS;
  try {
    const { json, rest, memory } = ask(name, write);
    return rest ? { json, rest } : { json: { ...json, reason: memory ? 'MEMORY' : 'BROKEN', detail: json.problems[0].message }, rest };
  } finally {
    until = Infinity;
  }
}

/** The next question has an instance of its own where a skin's took this one past what is worth keeping. */
function letGo() {
  if (running && running.memory.buffer.byteLength > KEPT_BYTES) {
    running = null;
    prepareSpare();
  }
}

/** [json], or [none] where it could not be given. */
const answered = (json, none) => (json && json.ok === false && json.problems ? none : json);

/** An answer that is a value: one that could not be given is thrown. */
function value(name, write) {
  const { json } = ask(name, write);
  if (json && json.ok === false && json.problems) throw new Error(json.problems.map((p) => p.message).join('; '));
  return json;
}

// ------------------------------------------------------------------ what the page holds

class YoumoTheme {
  constructor(source, read) {
    Object.assign(this, { source, name: read.name, variants: read.variants });
  }

  write(w) {
    const s = this.source;
    w.text(s.text).map(s.light).map(s.dark).opt(s.app, (v) => w.text(v));
  }

  /** Colours by name (`#aarrggbb`, the [dark] version where it has one), fonts and icons by name, sounds, picture, meta. */
  info(dark) { return value('themeInfo', (w) => { this.write(w); w.bool(dark); }); }
}

/** [write]: how the engine is told which. */
class YoumoLayout {
  constructor(write, read) {
    Object.assign(this, { write, id: read.id, name: read.name, family: read.family });
  }
}

class YoumoMeasurer {
  constructor(measurer) { this.measurer = measurer; }
}

const FIXED = new YoumoMeasurer(null);

class YoumoScene {
  constructor(write, measurer, density, scene, shown) {
    Object.assign(this, { write, measurer, density, scene, shown, width: scene.width, height: scene.height });
  }

  /** As a page reads it, never its ops, and only reads: its lists are the ones painted from; a column's slot with the category shown and its items. */
  json() {
    const { width, height, board, preview, popups, warnings, keys, slots } = this.scene;
    return {
      width, height, board, preview, popups, warnings,
      keys: keys.map(({ altRaw, ...k }) => ({ ...k, states: [...k.states].sort() })),
      slots: slots.map((s, i) => ({ ...s, ...this.shown[i] })),
    };
  }

  // as Kotlin's, never a throw: a pointer's handler asks these, and a scene not built again is nothing there
  text() { return measured(this.measurer, () => answered(ask('text', this.write).json, '')); }

  keyAt(x, y) {
    // a canvas not laid out yet scales by 0 into NaN or Infinity: no key there
    if (typeof x === 'number' && typeof y === 'number' && !(Number.isFinite(x) && Number.isFinite(y))) return -1;
    const [at, down] = [number(x, 'x'), number(y, 'y')];
    return measured(this.measurer, () => answered(ask('keyAt', (w) => { w.f64(at).f64(down); this.write(w); }).json, -1));
  }
}

let pageMeasurer = null;

/** [m]'s, or none given the page canvas's; the fixed font where there is no page. */
function measurerOf(m) {
  if (m != null) return of(m, YoumoMeasurer, 'measurer: not a measurer').measurer;
  if (typeof document === 'undefined') return null;
  return pageMeasurer ||= new CanvasMeasurer(document.createElement('canvas').getContext('2d'), families(null));
}

function measured(measurer, answer) {
  measuring = measurer;
  try {
    return answer();
  } finally {
    measuring = null;
  }
}

function envText(v) {
  if (typeof v === 'string') return v;
  if (typeof v !== 'object') wrong('env: not an object or its text');
  return v === null ? wrong('env: none') : JSON.stringify(v);
}

const themeOf = (t) => of(t, YoumoTheme, 'theme: not a theme');
const builtIn = (id) => (w) => w.u8(0).text(id);
const layoutWriter = (l) => (typeof l === 'string' ? builtIn(l) : of(l, YoumoLayout, 'layout: not a layout').write);

/** A scene of [kind] (0 a board, 1 the bar, 2 a popup), what it is of written by [before] and [after] the theme and env. */
function buildScene(kind, theme, env, measurer, before, after) {
  const e = envText(env);
  const t = themeOf(theme);
  const m = measurerOf(measurer);
  const write = (w) => {
    w.u8(kind).bool(m === null);
    if (before) before(w);
    t.write(w);
    w.text(e);
    if (after) after(w);
  };
  const { json, rest } = measured(m, () => ask('scene', write));
  if (!json.ok) return json;
  const { slots, density, ...said } = json;
  return { ...said, scene: new YoumoScene(write, m, density, new SceneReader(rest).scene(), slots) };
}

function readLayout(write) {
  const { json } = ask('readLayout', write);
  return json.ok ? { ...json, layout: new YoumoLayout(write, json.layout) } : { ...json, ignored: [] };
}

function popupWriter(r) {
  if (r == null || typeof r !== 'object') wrong('request: not an object');
  if (r.kind === 'preview') {
    const words = r.size === 'words';
    const size = r.size == null || words ? null : number(r.size, 'size');
    const [shown, width] = [text(r.text, 'text'), number(r.keyWidth, 'keyWidth')];
    return (w) => w.u8(0).text(shown).f64(width).opt(size, (v) => w.f64(v)).bool(words);
  }
  const wholes = (list, what) => array(list, what).map((v, i) => whole(v, what + '[' + i + ']'));
  if (r.kind === 'keys') {
    const labels = array(r.labels, 'labels').map((v, i) => text(v, 'labels[' + i + ']'));
    const rows = array(r.rows, 'rows').map((row, i) => wholes(row, 'rows[' + i + ']'));
    const room = r.room == null ? null : number(r.room, 'room');
    const [columns, selected] = [whole(r.columns, 'columns'), whole(r.selected, 'selected')];
    return (w) => w.u8(1).list(labels, (l) => w.text(l)).list(rows, (row) => w.list(row, (v) => w.i32(v))).i32(columns).opt(room, (v) => w.f64(v)).i32(selected);
  }
  if (r.kind === 'menu') {
    const cells = array(r.cells, 'cells').map((c, i) => {
      if (c == null || typeof c !== 'object') wrong('cells[' + i + ']: not an object');
      return [text(c.label, 'cells[' + i + '].label'), optionalText(c.icon, 'cells[' + i + '].icon')];
    });
    const order = wholes(r.order, 'order');
    const disabled = r.disabled == null ? [] : wholes(r.disabled, 'disabled');
    const selected = whole(r.selected, 'selected');
    return (w) => w.u8(2).list(cells, ([label, icon]) => w.text(label).opt(icon, (v) => w.text(v)))
      .list(order, (v) => w.i32(v)).i32(selected).list(disabled, (v) => w.i32(v));
  }
  return wrong('no popup of kind "' + r.kind + '"');
}

// ------------------------------------------------------------------ skins

const names = (list) => (list == null ? [] : array(list, 'names').map((n, i) => text(n, 'names[' + i + ']')));

/** A skin's files `[{name, bytes}]` as the engine takes them. */
function entriesWriter(entries) {
  const own = array(entries, 'entries').map((e, i) => [text(member(e, 'name'), 'entries[' + i + '].name'), bytesOf(member(e, 'bytes'), 'entries[' + i + '].bytes')]);
  return { own, write: (w) => w.list(own, ([n, b]) => w.text(n).blob(b)) };
}

/** `{width, height, data}` (RGBA, ImageData's), or null where it is not one. */
function imageOf(d, what) {
  const data = member(d, 'data');
  if (data == null || typeof member(d, 'width') !== 'number' || typeof member(d, 'height') !== 'number') return null;
  return { width: whole(d.width, 'width'), height: whole(d.height, 'height'), data: bytesOf(data, what) };
}

/** What the page read of a skin's file: an image, a font (`{font: whether it opens}`), or null, neither. */
function readWriter(name, d) {
  const font = member(d, 'font');
  if (font !== null) return (w) => w.text(name).u8(2).bool(font !== false);
  const image = imageOf(d, 'decoded ' + name);
  return (w) => (image ? w.text(name).u8(1).i32(image.width).i32(image.height).blob(image.data) : w.text(name).u8(0));
}

const rgbaOf = (rest, [from, to]) => new Uint8ClampedArray(rest.buffer, rest.byteOffset + from, to - from);

// a pet's state as the page has it written (its panel's `numbers`)
const petState = (w, s) => w.text(text(s.name, 'state')).i32(whole(s.frames, 'frames')).i32(whole(s.columns, 'columns')).i32(whole(s.fps, 'fps')).bool(s.loop);

function families(fonts) {
  const own = new Map(fonts == null ? [] : keysOf(fonts, 'fonts').map((k) => [k, text(fonts[k], 'fonts.' + k)]));
  return (name) => (own.has(name) ? own.get(name) + ', ' + DEFAULT_FAMILY : DEFAULT_FAMILY);
}

function assetsOf(state) {
  return {
    family: families(member(state, 'fonts')),
    image: (file) => member(member(state, 'images'), file),
    picture: (blurDp, brightness) => { const make = member(state, 'picture'); return make && make(blurDp, brightness); },
    icon: (name) => member(member(state, 'icons'), name),
  };
}

const YoumoEngine = {
  DEFAULT_FAMILY,

  /** `system()` colours from [systemColors] (`{light: {primary: "#…"}, dark: {…}}`): `{ok, problems, warnings, theme}`. */
  readTheme: (xml, systemColors, appVersion) => checked(() => {
    if (systemColors != null && typeof systemColors !== 'object') wrong('systemColors: not an object');
    const side = (which) => textMap(member(systemColors, which), 'systemColors.' + which, 'system colour');
    const source = { light: side('light'), dark: side('dark'), text: text(xml, 'theme'), app: optionalText(appVersion, 'appVersion') };
    const { json } = ask('readTheme', (w) => YoumoTheme.prototype.write.call({ source }, w));
    if (!json.ok) return json;
    const { name, variants, ...said } = json;
    return { ...said, theme: new YoumoTheme(source, { name, variants }) };
  }),

  /** Read as a pack's file for app board [board], its keys' held and swiped actions are the app's; `ignored` lists `[{file, line, what}]`. */
  readLayout: (xml, fragments, board = null) => checked(() => {
    const own = textMap(fragments, 'fragments', 'fragment');
    const layout = text(xml, 'layout');
    const id = optionalText(board, 'board');
    return readLayout((w) => w.u8(1).text(layout).map(own).opt(id, (v) => w.text(v)));
  }),

  /** As the app reads a user's own `.layout`, by `based-on=`; answers as readLayout. */
  readOwnLayout: (xml) => checked(() => {
    const layout = text(xml, 'layout');
    return readLayout((w) => w.u8(2).text(layout));
  }),

  /**
   * The app's own lists for the layout maker's page: `version`, `families`, `bases`, `pads`, `prefixes`, `builtIn`,
   * `limits`, `keys`, and the scroll columns' `scroll` (`lists`, `families`, `most` a board, `maxShow`).
   */
  layoutFormat: () => value('layoutFormat'),
  scrollDefaults: () => value('scrollDefaults'),
  screenLandscape: (turned, widthDp) => value('screenLandscape', (w) => w.bool(turned).i32(whole(widthDp, 'widthDp'))),
  replaces: (id) => value('replaces', (w) => w.text(text(id, 'id'))),

  /** Where [theme] leaves Shift, Backspace, Space or Return blank: the first as text, `[]` for none, `["*"]` for too many scenes. */
  blankKeys(theme, layouts) {
    const files = textMap(layouts, 'layouts', 'layout').map(([name, xml]) => [name.replace(/\.xml$/, ''), xml]);
    return value('blankKeys', (w) => { themeOf(theme).write(w); w.map(files); });
  },

  /** The marks [layout] draws with no user setting, firsts shown as [punctuation] maps them: EnvJson's `marks`. */
  defaultMarks: (layout, punctuation) =>
    value('defaultMarks', (w) => { layoutWriter(layout)(w); w.map(textMap(punctuation, 'punctuation', 'punctuation')); }),

  layouts: () => value('layouts'),

  layout(id) {
    const r = readLayout(builtIn(id));
    return r.ok ? r.layout : null;
  },

  refuses: (id, own) => value('refuses', (w) => { layoutWriter(own)(w); w.text(id); }),
  layoutSource: (id) => value('layoutSource', (w) => w.text(text(id, 'id'))),
  themes: () => value('themes'),
  themeSource: (id) => value('themeSource', (w) => w.text(text(id, 'id'))),

  /** Text measured before its font loads uses the fallback and is not cached: await `document.fonts.ready` first. */
  canvasMeasurer: (ctx, fonts) => checked(() => {
    context(ctx, 'measureText');
    return done({ measurer: new YoumoMeasurer(new CanvasMeasurer(ctx, families(fonts))) });
  }),

  fixedMeasurer: () => FIXED,

  /** [env] is EnvJson, an object or its text; [measurer] none: a page canvas, else the fixed font. `{ok, problems, warnings, scene}`. */
  buildScene: (layout, theme, env, measurer) => checked(() => buildScene(0, theme, env, measurer, layoutWriter(layout))),

  /** The app draws its bar with views; BarThemeTest holds them to this scene. */
  buildBar: (theme, env, measurer) => checked(() => buildScene(1, theme, env, measurer)),

  /** [request] `{kind: "preview"|"keys"|"menu", …}` (a long press's [rows] bottom first, -1 a gap): `{ok, problems, scene}`. */
  buildPopup: (theme, env, request, measurer) => checked(() => buildScene(2, theme, env, measurer, null, popupWriter(request))),

  /** `{ok, problems, sources: [{property, line, order}]}`: each property's winning style; [target] `{widget: "key", key, part?, states?}`. */
  sources: (layout, theme, env, target) => checked(() => {
    const widget = optionalText(member(target, 'widget'), 'widget') || 'key';
    if (widget !== 'key') return failed('sources of a ' + widget + ': only keys so far');
    const states = array(member(target, 'states') || [], 'states').map((s) => text(s, 'a state'));
    const key = text(member(target, 'key'), 'key');
    const part = optionalText(member(target, 'part'), 'part');
    const [l, t, e] = [layoutWriter(layout), themeOf(theme), envText(env)];
    return ask('sources', (w) => { l(w); t.write(w); w.text(e).text(key).opt(part, (v) => w.text(v)).list(states, (s) => w.text(s)); }).json;
  }),

  /** `{ok, classes: {<key id>: [class…]}}`: each key's own `class=` names where [env] shows [layout] (the maker's 一组键). */
  keyClasses: (layout, theme, env) => checked(() => {
    const [l, t, e] = [layoutWriter(layout), themeOf(theme), envText(env)];
    return ask('keyClasses', (w) => { l(w); t.write(w); w.text(e); }).json;
  }),

  /** What the app's own views take of [theme] in [env]. */
  looks: (theme, env) => checked(() => {
    const [t, e] = [themeOf(theme), envText(env)];
    return ask('looks', (w) => { t.write(w); w.text(e); }).json;
  }),

  /** [bytes] as the theme sound [name]: `{ok, info: {format, channels, rate, ms, decoded}}` or `{ok: false, problems}`. */
  readSound: (name, bytes) => checked(() => {
    const [b, n] = [bytesOf(bytes, 'bytes'), text(name, 'name')];
    // past the 100 KB it takes it looks at the size alone, and the module's memory never shrinks
    return ask('readSound', (w) => w.text(n).blob(b.subarray(0, 1 << 20))).json;
  }),

  /** [source] as a theme `<icon>`: `{ok, icon: {vw, vh, vx, vy, paths: [{d, rule, alpha, fill}]}}` as `paint`'s `icons` takes it. */
  readIcon: (source) => checked(() => {
    const s = text(source, 'source');
    return ask('readIcon', (w) => w.text(s)).json;
  }),

  /** `{lengthDp, offsetDp, borderDp, blurDp, depthDp, scale, spacingEm, stops}`: what a form offers. */
  limits: () => value('limits'),
  /** The other state of the button whose icon is [name]: one size written is both's. */
  iconTwin: (name) => value('iconTwin', (w) => w.text(name)),

  /** [state]: `pressed`, `fonts`, `images`, `picture`, `icons` (from youmo-engine-icons); nothing drawn where it is not that. */
  paint: (scene, ctx, state) => checked(() => {
    const { scene: s, density } = of(scene, YoumoScene, 'scene: not a scene');
    context(ctx, 'fill');
    // the painter sizes its layers by the context's canvas
    if (ctx.canvas == null) wrong('ctx: a context with no canvas');
    const p = member(state, 'pressed');
    const pressed = new Set(p == null ? [] : typeof p === 'string' ? [p] : array(p, 'pressed').map((v, i) => text(v, 'pressed[' + i + ']')));
    for (const [name, type] of [['images', 'object'], ['icons', 'object'], ['picture', 'function']]) {
      const v = member(state, name);
      if (v != null && typeof v !== type) wrong(name + ': not ' + (type === 'object' ? 'an object' : 'a function'));
    }
    const painter = new CanvasPainter(ctx, assetsOf(state), density, s.width, s.height);
    painter.draw(s.base);
    s.slotOps.forEach((ops) => painter.draw(ops));
    s.keys.forEach((k, i) => painter.draw(keyOps(s, i, pressed.has(k.id))));
    return done();
  }),

  /** Uses the painter's own op, so it matches a key's icon; an unknown icon draws nothing. [theme]: whose raster icons are masks. */
  paintIcon: (ctx, state, name, x, y, size, tint, rotation, theme = null) => checked(() => {
    context(ctx, 'fill');
    if (ctx.canvas == null) wrong('ctx: a context with no canvas');
    if (!/^#[0-9a-fA-F]{8}$/.test(text(tint, 'tint'))) wrong('tint: not #aarrggbb');
    const [left, top, side] = [number(x, 'x'), number(y, 'y'), number(size, 'size')];
    const t = theme == null ? null : themeOf(theme);
    const op = {
      op: 'icon', name: text(name, 'name'), box: [left, top, left + side, top + side], tint: parseInt(tint.slice(1), 16) | 0, rotation: number(rotation, 'rotation'),
      tintMask: t !== null && value('tintMask', (w) => { t.write(w); w.text(name); }),
    };
    new CanvasPainter(ctx, assetsOf(state), 1, left + side, top + side).draw([op]);
    return done();
  }),

  writeTheme: (theme) => value('writeTheme', (w) => themeOf(theme).write(w)).xml,

  /** Whether app [version] is newer than [app] (false where either is not three numbers). */
  newer: (version, app) => value('newer', (w) => w.text(text(version, 'version')).text(text(app, 'app'))),

  /** `{ok, errors, warnings, family, ims, tables, pads, commits, minApp}`, each finding `{line, key, args}`; `tables`: each code table's keys the layout lacks. */
  checkLayout: (xml, appVersion, theme) => checked(() => {
    const t = theme == null ? null : themeOf(theme);
    const [layout, app] = [text(xml, 'layout'), text(appVersion, 'appVersion')];
    return ask('checkLayout', (w) => w.text(layout).text(app).opt(t, () => t.write(w))).json;
  }),

  /** As the app's import; `ok` false with `why` where it is not made one. */
  convertPackLayout: (theme, meta, id, xml, fragments, appVersion) => checked(() => {
    const own = textMap(fragments, 'fragments', 'fragment');
    const m = meta == null ? null : [optionalText(meta.author, 'author'), optionalText(meta.license, 'license')];
    const given = [text(theme, 'theme'), text(id, 'id'), text(xml, 'layout')];
    const app = text(appVersion, 'appVersion');
    return ask('convertPackLayout', (w) => {
      given.forEach((v) => w.text(v));
      w.map(own).text(app).opt(m, () => m.forEach((v) => w.opt(v, () => w.text(v))));
    }).json;
  }),

  writeLayout: (layout) => value('writeLayout', layoutWriter(layout)),

  /** `{ok, problems, xml, name, dark, files: [[path in the 3.0 file, name in the 4.0]]}`. */
  convert30: (json) => checked(() => {
    const source = text(json, 'json');
    return ask('convert30', (w) => w.text(source)).json;
  }),

  /** What a skin's file is held to before the engine has it, and Sogou's cipher in hex. */
  skinFormat: () => value('skinLimits'),

  /** The id of a format told apart by [fileName] and [names] (none: by the name alone) and not converted, else null. */
  skinUnsupported: (fileName, list) => value('skinUnsupported', (w) => w.text(text(fileName, 'fileName')).list(names(list), (n) => w.text(n))),

  /** The skin file [bytes], named [fileName], unpacked as the apps' import does: `{ok, entries: [{name, bytes}]}`, else `{ok: false, reason, detail}`. */
  skinUnpack: (bytes, fileName) => checked(() => {
    const [own, file] = [bytesOf(bytes, 'bytes'), text(fileName, 'fileName')];
    const { json, rest } = askSkin('skinUnpack', (w) => w.blob(own).text(file));
    letGo();
    return json.ok ? { ...json, entries: json.entries.map(({ name, at }) => ({ name, bytes: rest.subarray(...at) })) } : json;
  }),

  /**
   * [entries] (`[{name, bytes}]`, a skin's files) as a reader takes them: `{ok, entries}`, else `{ok: false, reason,
   * detail}`. [prepared] `{name: payload}` (no prototype: a name is a skin's): a Sogou container's, decrypted and
   * inflated by the page (WebCrypto is asynchronous), `"too-big"` where its stated length is past what is left to open.
   */
  skinOpen: (entries, prepared) => checked(() => {
    const files = entriesWriter(entries);
    const plain = Object.entries(prepared || {}).filter(([, p]) => p != null).map(([n, p]) => [n, typeof p === 'string' ? null : bytesOf(p, 'prepared ' + n)]);
    const { json, rest } = askSkin('skinOpen', (w) => { files.write(w).list(plain, ([n, p]) => w.text(n).opt(p, (b) => w.blob(b))); });
    if (!json.ok) {
      letGo();
      return json;
    }
    const given = new Map([...files.own].reverse());
    return { ...json, entries: json.entries.map(({ name, of: from, at }) => ({ name, bytes: at ? rest.subarray(...at) : given.get(from) })) };
  }),

  /**
   * [entries] as [skinOpen] gave them, converted; [decoded] by name what the page read of its files: an image as
   * `{width, height, data}` (RGBA not premultiplied, ImageData's), a font as `{font: whether it opens}`, null what reads
   * as neither; [fileName] the file's own name. Files asked for that [decoded] does not tell of are all that is
   * answered, `{ok: false, wanted: [name]}`: to be read and asked again, so a skin's other pictures never are.
   * `{ok, name, themeXml, themeXmlWithLayouts, files: [{name, bytes} | {name, width, height, rgba, maxBytes, shrink}],
   * layouts: [{id, xml}], notes: [{id, args}]}`, else `{ok: false, reason, detail}`.
   */
  convertSkin: (entries, decoded, fileName) => checked(() => {
    const files = entriesWriter(entries);
    const file = text(fileName, 'fileName');
    const read = Object.keys(decoded).filter((n) => decoded[n] !== undefined).map((n) => readWriter(n, decoded[n]));
    const convert = (layouts) => askSkin('convertSkin', (w) => { files.write(w).list(read, (one) => one(w)).text(file).bool(layouts); });
    let { json, rest } = convert(true);
    // the app catches what a bad key layout throws and leaves only the layout out; wasm falls whole
    if (!rest && json.reason !== 'MEMORY') ({ json, rest } = convert(false));
    if (!json.wanted) letGo();
    if (!json.ok) return json;
    return { ...json, files: json.files.map(({ at, ...f }) => (f.width ? { ...f, rgba: rgbaOf(rest, at) } : { ...f, bytes: rest.slice(...at) })) };
  }),

  /** [image] (`{width, height, rgba}`, as [convertSkin] gives one) at [width]×[height], as the app halves a skin's picture. */
  skinResized(image, width, height) {
    const own = image && imageOf({ width: image.width, height: image.height, data: image.rgba }, 'rgba');
    if (!own) wrong('image: not {width, height, rgba}');
    const [toWidth, toHeight] = [whole(width, 'width'), whole(height, 'height')];
    const { json, rest } = askSkin('skinResized', (w) => w.i32(own.width).i32(own.height).blob(own.data).i32(toWidth).i32(toHeight));
    letGo();
    if (json.problems) throw Object.assign(new Error(json.problems[0].message), { reason: json.reason });
    return { ...json, rgba: rgbaOf(rest, [0, rest.length]) };
  },

  /** The versions (`light`, `dark`) of [theme] whose letters the app says are hard to read: as `drawn`, and `bare`, without its picture. */
  lowContrast: (theme) => value('lowContrast', (w) => themeOf(theme).write(w)),

  /**
   * What the keyboard shows [ms] after one key that plays [name], none after it: `{state, frame, next}`, next the ms its
   * frame next changes, null where it never does; null for a pet without idle. [states]: `[{name, frames, columns, fps, loop}]`.
   */
  petFrame: (states, name, ms) =>
    value('petFrame', (w) => w.list(array(states, 'states'), (s) => petState(w, s)).text(text(name, 'name')).f64(number(ms, 'ms'))),

  /** What the app refuses [state]'s sheet for, `{id, args}`, or null: [width]×[height] px (0: no image), [bytes] long. */
  petSheet: (state, width, height, bytes, animated) =>
    // a PNG's header can say a side past an i32: past every limit all the same
    value('petSheet', (w) => petState(w, state).i32(whole(Math.min(width, 0x7fffffff), 'width')).i32(whole(Math.min(height, 0x7fffffff), 'height')).i32(whole(bytes, 'bytes')).bool(animated)),
};

const engine = { YoumoEngine, ready: null };

/** YoumoEngine once its module is in; undefined where the browser cannot run it. */
async function load() {
  try {
    const packed = Uint8Array.from(atob(WASM), (c) => c.charCodeAt(0));
    const bytes = await new Response(new Blob([packed]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    compiled = await WebAssembly.compile(bytes);
    running = await instanceLater();
    prepareSpare();
    return YoumoEngine;
  } catch (e) {
    console.error(e);
    return undefined;
  }
}

if (typeof document === 'undefined') {
  compiled = new WebAssembly.Module(require('zlib').gunzipSync(Buffer.from(WASM, 'base64')));
  engine.ready = Promise.resolve(YoumoEngine);
} else {
  engine.ready = load();
}
