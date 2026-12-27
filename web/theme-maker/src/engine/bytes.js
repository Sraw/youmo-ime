// What crosses to the Rust engine and back, in lib/engine-rs/scene's wire encoding: little-endian numbers, a string as
// its UTF-8 length then bytes, a list as its count then items, an optional as 0 or 1 then the value.
class Writer {
  constructor() {
    this.parts = [];
    this.fresh();
  }

  fresh() {
    this.bytes = new Uint8Array(4096);
    this.view = new DataView(this.bytes.buffer);
    this.at = 0;
  }

  room(n) {
    if (this.at + n <= this.bytes.length) return;
    const more = new Uint8Array(Math.max(this.bytes.length * 2, this.at + n));
    more.set(this.bytes.subarray(0, this.at));
    this.bytes = more;
    this.view = new DataView(more.buffer);
  }

  u8(v) { this.room(1); this.bytes[this.at++] = v; return this; }
  bool(v) { return this.u8(v ? 1 : 0); }
  i32(v) { this.room(4); this.view.setInt32(this.at, v, true); this.at += 4; return this; }
  f64(v) { this.room(8); this.view.setFloat64(this.at, v, true); this.at += 8; return this; }
  blob(b) { this.i32(b.length); return this.raw(b); }
  raw(b) {
    if (b.length > 65536) {
      // a skin's pictures are tens of megabytes: the caller's own bytes, copied once, into the module
      this.parts = [...this.written(), b];
      this.fresh();
      return this;
    }
    this.room(b.length);
    this.bytes.set(b, this.at);
    this.at += b.length;
    return this;
  }

  text(s) { return this.blob(UTF8.encode(s)); }
  opt(v, write) { this.bool(v != null); if (v != null) write(v); return this; }
  list(items, write) { this.i32(items.length); items.forEach(write); return this; }
  map(entries) { return this.list(entries, ([k, v]) => this.text(k).text(v)); }
  /** What was written, in pieces one after another. */
  written() { return [...this.parts, this.bytes.subarray(0, this.at)]; }
}

const UTF8 = new TextEncoder();
// a text's own U+FEFF is kept: a layout's is the layout's
const FROM_UTF8 = new TextDecoder('utf-8', { ignoreBOM: true });
const STATES = ['pressed', 'shifted', 'locked', 'on', 'disabled', 'selected'];
const DIRECTIONS = ['vertical', 'horizontal'];

/** A scene of lib/engine-rs/scene's `wire::scene_bytes`, read in its order: a box `[left, top, right, bottom]`, a colour a whole ARGB. */
class SceneReader {
  constructor(bytes) {
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    this.at = 0;
  }

  u8() { return this.bytes[this.at++]; }
  bool() { return this.u8() !== 0; }
  i32() { this.at += 4; return this.view.getInt32(this.at - 4, true); }
  f64() { this.at += 8; return this.view.getFloat64(this.at - 8, true); }
  text() { const n = this.i32(); this.at += n; return FROM_UTF8.decode(this.bytes.subarray(this.at - n, this.at)); }
  opt(read) { return this.bool() ? read() : null; }
  list(read) { const out = []; for (let n = this.i32(); n > 0; n--) out.push(read()); return out; }
  some(n, read) { const out = []; for (; n > 0; n--) out.push(read()); return out; }

  maybeText() { return this.opt(() => this.text()); }
  map() { return Object.fromEntries(this.list(() => [this.text(), this.text()])); }
  box() { return this.some(4, () => this.f64()); }
  ops() { return this.list(() => this.op()); }
  states() { return this.list(() => STATES[this.u8()]); }
  transition() { return this.opt(() => ({ ms: this.i32(), easing: this.text() })); }

  shape() {
    if (this.u8() === 0) return { rect: this.box(), radii: this.some(4, () => this.f64()) };
    return { path: this.list(() => {
      const kind = this.u8();
      return kind === 2 ? ['Z'] : [kind === 0 ? 'M' : 'L', this.f64(), this.f64()];
    }) };
  }

  // an object's members are read in the order they are written
  op() {
    switch (this.u8()) {
      case 0: return { op: 'fill', shape: this.shape(), color: this.i32(), less: this.opt(() => this.shape()) };
      case 1: return { op: 'gradient', shape: this.shape(), angle: this.f64(), stops: this.list(() => [this.i32(), this.f64()]) };
      case 2: return {
        op: 'nine-slice', shape: this.shape(), file: this.text(), insets: this.list(() => this.i32()), pxPerDp: this.i32(), fallback: this.opt(() => this.i32()),
      };
      case 3: return {
        op: 'picture', shape: this.shape(), blurDp: this.opt(() => this.f64()), brightness: this.opt(() => this.f64()), over: this.opt(() => this.i32()),
      };
      case 4: return { op: 'shadow', shape: this.shape(), blur: this.f64(), color: this.i32() };
      case 5: return { op: 'inner-shadow', shape: this.shape(), hole: this.shape(), ring: this.box(), blur: this.f64(), color: this.i32() };
      case 6: return { op: 'stroke', shape: this.shape(), width: this.f64(), color: this.i32() };
      case 7: return { op: 'ripple', shape: this.shape(), color: this.i32() };
      case 8: return {
        op: 'text', text: this.text(), x: this.f64(), baseline: this.f64(), font: this.text(), weight: this.i32(), size: this.f64(), color: this.i32(),
        scaleX: this.f64(), rotation: this.f64(), letterSpacing: this.f64(), stroke: this.opt(() => ({ width: this.f64(), color: this.i32() })),
        shadow: this.opt(() => ({ dx: this.f64(), dy: this.f64(), blur: this.f64(), color: this.i32() })), part: this.maybeText(),
      };
      case 9: return { op: 'icon', name: this.text(), box: this.box(), tint: this.i32(), rotation: this.f64(), raster: this.bool(), tintMask: this.bool() };
      case 10: return { op: 'sticker', file: this.text(), box: this.box(), alpha: this.f64(), standIn: this.ops() };
      default: throw new Error('a scene of another format');
    }
  }

  key() {
    const k = {
      id: this.text(), copy: this.i32(), kind: this.text(), role: this.maybeText(), shape: this.shape(), bounds: this.box(), hit: this.shape(),
      anchor: [this.f64(), this.f64()], up: [this.f64(), this.f64()], states: this.states(),
    };
    const faces = new Map(this.list(() => [this.states().join(' '), this.ops()]));
    Object.assign(k, {
      a11y: this.text(), actions: this.map(), label: this.maybeText(), alt: this.maybeText(), altRaw: this.maybeText(),
      popup: this.opt(() => ({
        from: this.text(), preset: this.maybeText(), items: this.list(() => ({ text: this.text(), send: this.maybeText() })), options: this.map(),
      })),
      menu: this.list(() => ({ label: this.text(), icon: this.maybeText(), action: this.text() })),
      sound: this.text(), ownSound: this.maybeText(), shortcut: this.maybeText(), letters: this.opt(() => this.list(() => this.text())),
    });
    // what the page neither shows nor paints: lean, face, margin, the motion, the marks' fates, head and content
    this.bool();
    this.u8();
    this.bool();
    this.opt(() => this.motion());
    this.list(() => { this.bool(); if (this.u8() === 1) this.text(); });
    this.box();
    this.box();
    return { k, faces };
  }

  motion() {
    this.transition();
    this.transition();
    this.f64();
    this.f64();
    this.opt(() => {
      const particles = this.u8() === 1;
      this.text();
      if (particles) this.i32();
      this.f64();
      this.i32();
    });
    return true;
  }

  slot() {
    const s = { kind: this.text(), id: this.maybeText(), bounds: this.box() };
    const ops = this.ops();
    this.opt(() => [this.i32(), this.f64()]);
    return { s: Object.assign(s, { list: this.maybeText(), direction: DIRECTIONS[this.u8()], show: this.i32() }), ops };
  }

  /** `keys` and `slots` as a page reads them; `faces` each key's ops by its states, `slotOps` each slot's. */
  scene() {
    const width = this.f64();
    const height = this.f64();
    const base = this.ops();
    const keys = this.list(() => this.key());
    const slots = this.list(() => this.slot());
    return {
      width, height, base, keys: keys.map((k) => k.k), faces: keys.map((k) => k.faces), slots: slots.map((s) => s.s), slotOps: slots.map((s) => s.ops),
      board: this.box(), preview: this.bool(), popups: this.bool(), warnings: this.list(() => ({ line: this.i32(), message: this.text() })),
    };
  }
}

/** The ops of key [i] of [scene], pressed or not. */
function keyOps(scene, i, pressed) {
  const own = scene.keys[i].states;
  return scene.faces[i].get((pressed && !own.includes('pressed') ? ['pressed', ...own] : own).join(' '));
}
