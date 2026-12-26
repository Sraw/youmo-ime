// The Rust scene's bytes (youmo-scene's wire.rs, the same order) read into what ScenePainter draws and the page hit-tests:
// the port of engine-binding's SceneBytes.kt. Fields nothing here uses yet are read past, never kept.
import { util } from '@kit.ArkTS';
import { SceneLayout, SceneMeasurer, SceneSize, SceneTheme, sceneBuild } from 'libyoumo_ohos.so';

// wire.rs FORMAT: changed on both sides with the bytes
const FORMAT = 2;
// as Android's RustScenes: a build still lacking sizes after this many rounds fails
export const MAX_ROUNDS = 32;

export class Box {
  left: number;
  top: number;
  right: number;
  bottom: number;

  constructor(left: number, top: number, right: number, bottom: number) {
    this.left = left;
    this.top = top;
    this.right = right;
    this.bottom = bottom;
  }

  get width(): number {
    return this.right - this.left;
  }

  get height(): number {
    return this.bottom - this.top;
  }

  get centerX(): number {
    return (this.left + this.right) / 2;
  }

  get centerY(): number {
    return (this.top + this.bottom) / 2;
  }
}

export enum PathStep { MoveTo, LineTo, Close }

export class PathOp {
  step: PathStep;
  x: number;
  y: number;

  constructor(step: PathStep, x: number, y: number) {
    this.step = step;
    this.x = x;
    this.y = y;
  }
}

/** A rectangle (radii clockwise from the top left, all 0: square corners) or a path. */
export class Shape {
  bounds: Box;
  radii: number[] | undefined;
  path: PathOp[] | undefined;

  constructor(bounds: Box, radii: number[] | undefined, path: PathOp[] | undefined) {
    this.bounds = bounds;
    this.radii = radii;
    this.path = path;
  }
}

/** Colours are ARGB in a signed 32-bit number, as the bytes carry them. */
export class Op {
}

export class FillOp extends Op {
  shape: Shape;
  color: number;
  less: Shape | undefined;

  constructor(shape: Shape, color: number, less: Shape | undefined) {
    super();
    this.shape = shape;
    this.color = color;
    this.less = less;
  }
}

export class GradientOp extends Op {
  shape: Shape;
  angle: number;
  colors: number[];
  stops: number[];

  constructor(shape: Shape, angle: number, colors: number[], stops: number[]) {
    super();
    this.shape = shape;
    this.angle = angle;
    this.colors = colors;
    this.stops = stops;
  }
}

export class NineSliceOp extends Op {
  shape: Shape;
  file: string;
  insets: number[];
  pxPerDp: number;
  fallback: number | undefined;

  constructor(shape: Shape, file: string, insets: number[], pxPerDp: number, fallback: number | undefined) {
    super();
    this.shape = shape;
    this.file = file;
    this.insets = insets;
    this.pxPerDp = pxPerDp;
    this.fallback = fallback;
  }
}

export class PictureOp extends Op {
  shape: Shape;
  blurDp: number | undefined;
  brightness: number | undefined;
  over: number | undefined;

  constructor(shape: Shape, blurDp: number | undefined, brightness: number | undefined, over: number | undefined) {
    super();
    this.shape = shape;
    this.blurDp = blurDp;
    this.brightness = brightness;
    this.over = over;
  }
}

export class ShadowOp extends Op {
  shape: Shape;
  blur: number;
  color: number;

  constructor(shape: Shape, blur: number, color: number) {
    super();
    this.shape = shape;
    this.blur = blur;
    this.color = color;
  }
}

export class InnerShadowOp extends Op {
  shape: Shape;
  hole: Shape;
  ring: Box;
  blur: number;
  color: number;

  constructor(shape: Shape, hole: Shape, ring: Box, blur: number, color: number) {
    super();
    this.shape = shape;
    this.hole = hole;
    this.ring = ring;
    this.blur = blur;
    this.color = color;
  }
}

export class StrokeOp extends Op {
  shape: Shape;
  width: number;
  color: number;

  constructor(shape: Shape, width: number, color: number) {
    super();
    this.shape = shape;
    this.width = width;
    this.color = color;
  }
}

export class RippleOp extends Op {
  shape: Shape;
  color: number;

  constructor(shape: Shape, color: number) {
    super();
    this.shape = shape;
    this.color = color;
  }
}

export class TextStroke {
  width: number;
  color: number;

  constructor(width: number, color: number) {
    this.width = width;
    this.color = color;
  }
}

export class TextShadow {
  dx: number;
  dy: number;
  blur: number;
  color: number;

  constructor(dx: number, dy: number, blur: number, color: number) {
    this.dx = dx;
    this.dy = dy;
    this.blur = blur;
    this.color = color;
  }
}

export class TextOp extends Op {
  text: string = '';
  x: number = 0;
  baseline: number = 0;
  font: string = '';
  weight: number = 400;
  size: number = 0;
  color: number = 0;
  scaleX: number = 1;
  rotation: number = 0;
  letterSpacing: number = 0;
  stroke: TextStroke | undefined = undefined;
  shadow: TextShadow | undefined = undefined;
}

export class IconOp extends Op {
  name: string;
  box: Box;
  tint: number;
  rotation: number;
  raster: boolean;
  tintMask: boolean;

  constructor(name: string, box: Box, tint: number, rotation: number, raster: boolean, tintMask: boolean) {
    super();
    this.name = name;
    this.box = box;
    this.tint = tint;
    this.rotation = rotation;
    this.raster = raster;
    this.tintMask = tintMask;
  }
}

export class StickerOp extends Op {
  file: string;
  box: Box;
  alpha: number;
  standIn: Op[];

  constructor(file: string, box: Box, alpha: number, standIn: Op[]) {
    super();
    this.file = file;
    this.box = box;
    this.alpha = alpha;
    this.standIn = standIn;
  }
}

// youmo-scene's KeyState::ALL order
const PRESSED = 0;

// anti-aliasing, a border, a letter's overhang
const REACH_LEAST = 24;

// what the theme placed or cut past the key's bounds
function boxOf(op: Op): Box | undefined {
  return op instanceof FillOp || op instanceof GradientOp || op instanceof NineSliceOp || op instanceof StrokeOp ||
    op instanceof RippleOp ? op.shape.bounds : op instanceof StickerOp || op instanceof IconOp ? op.box : undefined;
}

/** How far past [bounds] (px) [ops] draw: their shadows, whose blur is gone within twice its radius, and what is larger
 *  than the key. */
export function reachOf(bounds: Box, ops: Op[]): number {
  let far = REACH_LEAST;
  for (const op of ops) {
    if (op instanceof ShadowOp) {
      const s = op as ShadowOp;
      const b = s.shape.bounds;
      const out = Math.max(bounds.left - b.left, bounds.top - b.top, b.right - bounds.right, b.bottom - bounds.bottom);
      far = Math.max(far, out + 2 * s.blur + 2);
    } else if (op instanceof TextOp) {
      const s = (op as TextOp).shadow;
      if (s !== undefined) {
        far = Math.max(far, Math.hypot(s.dx, s.dy) + 2 * s.blur + 2);
      }
    } else {
      const b = boxOf(op);
      if (b !== undefined) {
        far = Math.max(far, REACH_LEAST + Math.max(bounds.left - b.left, bounds.top - b.top, b.right - bounds.right, b.bottom - bounds.bottom));
      }
    }
  }
  return Math.ceil(far);
}

export class KeyNode {
  id: string = '';
  copy: number = 0;
  kind: string = '';
  role: string | undefined = undefined;
  bounds: Box = new Box(0, 0, 0, 0);
  // its face's, which a ripple is clipped to
  shape: Shape = new Shape(new Box(0, 0, 0, 0), undefined, undefined);
  hit: Shape = new Shape(new Box(0, 0, 0, 0), undefined, undefined);
  /** Indices in KeyState::ALL order. */
  states: number[] = [];
  faces: Map<string, Op[]> = new Map();
  a11y: string = '';
  actions: Map<string, string> = new Map();
  label: string | undefined = undefined;
  // its name for the app's lists (`full/q`), and the long press its layout writes: `<popup from= >` and its items
  shortcut: string | undefined = undefined;
  popupFrom: string | undefined = undefined;
  popupItems: string[] = [];
  // its layout's `<menu>` items' actions (Return's `newline`, `picker:`)
  menu: string[] = [];
  // a key of several letters': theirs
  letters: string = '';
  // how each way the user set is drawn (up true): 'set', 'short:<its shorter text>', 'sign' or 'dropped'
  fates: Map<boolean, string> = new Map();
  // its layout's `sound=`, and the theme's effect a press plays
  sound: string = '';
  // the file the theme gives this key alone
  ownSound: string | undefined = undefined;
  effect: KeyEffect | undefined = undefined;
  // the theme's press motion, where it has one
  press: PressMotion | undefined = undefined;

  private far: number | undefined = undefined;
  private within: Box | undefined = undefined;

  /** Where any of its faces is drawn, on whole px: a clip through a pixel would leave a seam. */
  drawnIn(): Box {
    const far = this.reach();
    const b = this.bounds;
    this.within ??= new Box(Math.floor(b.left) - far, Math.floor(b.top) - far, Math.ceil(b.right) + far, Math.ceil(b.bottom) + far);
    return this.within;
  }

  /** How far past [bounds] any of its faces is drawn (px): [reachOf]. */
  reach(): number {
    if (this.far === undefined) {
      let far = REACH_LEAST;
      this.faces.forEach((ops: Op[]) => {
        far = Math.max(far, reachOf(this.bounds, ops));
      });
      this.far = far;
    }
    return this.far;
  }

  /** The face drawn for the key's states, pressed or not. */
  ops(pressed: boolean): Op[] {
    const s = pressed && !this.states.includes(PRESSED) ? this.states.concat([PRESSED]) : this.states;
    return this.faces.get(faceKey(s)) ?? this.faces.get(faceKey(this.states)) ?? [];
  }
}

/** A transition's time and its easing's name (`linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`). */
export class KeyTime {
  ms: number;
  easing: string;

  constructor(ms: number, easing: string) {
    this.ms = ms;
    this.easing = easing;
  }
}

/**
 * A theme's press motion (scene's Motion): the pressed face scaled by `scale` about the key's centre and sunk `sink` px
 * over `press`'s time; let go, it fades out and goes back over `fade`'s (its `transition`).
 */
export class PressMotion {
  press: KeyTime | undefined = undefined;
  fade: KeyTime | undefined = undefined;
  scale: number = 1;
  sink: number = 0;
}

/** A ripple (radius px) or particles (count, spread px), its image `file`, over `ms`. */
export class KeyEffect {
  ripple: boolean = true;
  file: string = '';
  radius: number = 0;
  count: number = 0;
  spread: number = 0;
  ms: number = 0;
}

export class SlotNode {
  kind: string = '';
  id: string | undefined = undefined;
  bounds: Box = new Box(0, 0, 0, 0);
  ops: Op[] = [];
  // a scroll slot's list and how many of its items are in view at once
  list: string | undefined = undefined;
  show: number = 0;
  // a scroll slot's items go side by side, scrolled left and right
  across: boolean = false;

  // a list over it shows its items here, not in the keys' gap around it, as Android's ScrollColumn padded by the gap:
  // its fills (the look's face and depth), else its border line, else the slot inset by the gap [keys] are inset by
  // (a borderless theme fills nothing)
  face(keys: KeyNode[] = []): Box {
    const o = this.bounds;
    const drawn = spanned(o, this.ops, filled) ?? spanned(o, this.ops, stroked);
    if (drawn !== undefined) {
      return drawn;
    }
    let h = Infinity;
    let v = Infinity;
    for (const k of keys) {
      const f = k.shape.bounds;
      if (f.width > 0 && f.height > 0 && f.left >= k.bounds.left && f.top >= k.bounds.top) {
        h = Math.min(h, f.left - k.bounds.left);
        v = Math.min(v, f.top - k.bounds.top);
      }
    }
    h = h === Infinity ? 0 : h;
    v = v === Infinity ? 0 : v;
    const g = new Box(o.left + h, o.top + v, o.right - h, o.bottom - v);
    return g.width > 0 && g.height > 0 ? g : o;
  }
}

// the union of the shapes [of] picks among [ops], within [o]; undefined where there is none
function spanned(o: Box, ops: Op[], of: (op: Op) => Shape | undefined): Box | undefined {
  let l = Infinity;
  let t = Infinity;
  let r = -Infinity;
  let b = -Infinity;
  for (const op of ops) {
    const s = of(op);
    if (s !== undefined) {
      l = Math.min(l, s.bounds.left);
      t = Math.min(t, s.bounds.top);
      r = Math.max(r, s.bounds.right);
      b = Math.max(b, s.bounds.bottom);
    }
  }
  const f = new Box(Math.max(l, o.left), Math.max(t, o.top), Math.min(r, o.right), Math.min(b, o.bottom));
  return f.width > 0 && f.height > 0 ? f : undefined;
}

function filled(op: Op): Shape | undefined {
  if (op instanceof FillOp) {
    return op.shape;
  }
  if (op instanceof GradientOp) {
    return op.shape;
  }
  if (op instanceof NineSliceOp) {
    return op.shape;
  }
  return op instanceof PictureOp ? op.shape : undefined;
}

function stroked(op: Op): Shape | undefined {
  return op instanceof StrokeOp ? op.shape : undefined;
}

export class Problem {
  line: number;
  message: string;

  constructor(line: number, message: string) {
    this.line = line;
    this.message = message;
  }
}

export class Scene {
  width: number = 0;
  height: number = 0;
  base: Op[] = [];
  keys: KeyNode[] = [];
  slots: SlotNode[] = [];
  board: Box = new Box(0, 0, 0, 0);
  // whether its keys show a bubble and a long press's keys at all
  preview: boolean = true;
  popups: boolean = true;
  warnings: Problem[] = [];

  /** ⌫ in the top row, as youmo-scene's Scene::backspace_on_top: the expanded candidates' side has its own on top then. */
  get backspaceOnTop(): boolean {
    const b = this.keys.find((k: KeyNode) => k.role === 'backspace')?.bounds;
    return b !== undefined && b.top - Math.min(...this.keys.map((k: KeyNode) => k.bounds.top)) < b.height / 2;
  }
}

/** A popup's answer (wire's PopupAnswer): its scene or numbers, or the problems that refused it. */
export class PopupAnswer {
  scene: Scene | undefined = undefined;
  numbers: number[] = [];
  problems: Problem[] = [];
}

/** The scene, or the problems that refused it. */
export class Built {
  scene: Scene | undefined;
  problems: Problem[];

  constructor(scene: Scene | undefined, problems: Problem[]) {
    this.scene = scene;
    this.problems = problems;
  }
}

/** A text the build lacks the size of, as sceneBuild asked. */
export class Lacking {
  text: string;
  font: string;
  weight: number;
  size: number;
  letterSpacing: number;

  constructor(text: string, font: string, weight: number, size: number, letterSpacing: number) {
    this.text = text;
    this.font = font;
    this.weight = weight;
    this.size = size;
    this.letterSpacing = letterSpacing;
  }
}

function faceKey(states: number[]): string {
  return states.slice().sort((a, b) => a - b).join(',');
}

const decoder: util.TextDecoder = util.TextDecoder.create('utf-8');

/** UTF-8 bytes to a string: the system's decoder, or a test's (the local test runner's decodes nothing). */
export type Utf8 = (bytes: Uint8Array) => string;

function systemUtf8(bytes: Uint8Array): string {
  return decoder.decodeToString(bytes);
}

export class SceneBytes {
  private readonly v: DataView;
  private readonly bytes: Uint8Array;
  private readonly utf8: Utf8;
  private at: number = 0;

  private constructor(buffer: ArrayBuffer, utf8: Utf8) {
    this.v = new DataView(buffer);
    this.bytes = new Uint8Array(buffer);
    this.utf8 = utf8;
  }

  private u8(): number {
    return this.v.getUint8(this.at++);
  }

  private bool(): boolean {
    return this.u8() !== 0;
  }

  private i32(): number {
    const x = this.v.getInt32(this.at, true);
    this.at += 4;
    return x;
  }

  private f64(): number {
    const x = this.v.getFloat64(this.at, true);
    this.at += 8;
    return x;
  }

  private str(): string {
    const n = this.i32();
    const s = n === 0 ? '' : this.utf8(this.bytes.subarray(this.at, this.at + n));
    this.at += n;
    return s;
  }

  private optStr(): string | undefined {
    return this.u8() === 0 ? undefined : this.str();
  }

  private optF64(): number | undefined {
    return this.u8() === 0 ? undefined : this.f64();
  }

  private optI32(): number | undefined {
    return this.u8() === 0 ? undefined : this.i32();
  }

  private box(): Box {
    return new Box(this.f64(), this.f64(), this.f64(), this.f64());
  }

  private shape(): Shape {
    const t = this.u8();
    if (t === 0) {
      const box = this.box();
      const radii = [this.f64(), this.f64(), this.f64(), this.f64()];
      return new Shape(box, radii.every((r) => r === 0) ? undefined : radii, undefined);
    }
    if (t !== 1) {
      throw new Error(`shape ${t}`);
    }
    const n = this.i32();
    const path: PathOp[] = [];
    let l = Infinity;
    let tp = Infinity;
    let r = -Infinity;
    let b = -Infinity;
    for (let i = 0; i < n; i++) {
      const o = this.u8();
      if (o === 2) {
        path.push(new PathOp(PathStep.Close, 0, 0));
        continue;
      }
      if (o !== 0 && o !== 1) {
        throw new Error(`path op ${o}`);
      }
      const x = this.f64();
      const y = this.f64();
      l = Math.min(l, x);
      tp = Math.min(tp, y);
      r = Math.max(r, x);
      b = Math.max(b, y);
      path.push(new PathOp(o === 0 ? PathStep.MoveTo : PathStep.LineTo, x, y));
    }
    return new Shape(n === 0 ? new Box(0, 0, 0, 0) : new Box(l, tp, r, b), undefined, path);
  }

  private optShape(): Shape | undefined {
    return this.u8() === 0 ? undefined : this.shape();
  }

  private ops(): Op[] {
    const n = this.i32();
    const out: Op[] = [];
    for (let i = 0; i < n; i++) {
      out.push(this.op());
    }
    return out;
  }

  private op(): Op {
    const t = this.u8();
    switch (t) {
      case 0:
        return new FillOp(this.shape(), this.i32(), this.optShape());
      case 1: {
        const shape = this.shape();
        const angle = this.f64();
        const n = this.i32();
        const colors: number[] = [];
        const stops: number[] = [];
        for (let i = 0; i < n; i++) {
          colors.push(this.i32());
          stops.push(this.f64());
        }
        return new GradientOp(shape, angle, colors, stops);
      }
      case 2: {
        const shape = this.shape();
        const file = this.str();
        const n = this.i32();
        const insets: number[] = [];
        for (let i = 0; i < n; i++) {
          insets.push(this.i32());
        }
        return new NineSliceOp(shape, file, insets, this.i32(), this.optI32());
      }
      case 3:
        return new PictureOp(this.shape(), this.optF64(), this.optF64(), this.optI32());
      case 4:
        return new ShadowOp(this.shape(), this.f64(), this.i32());
      case 5:
        return new InnerShadowOp(this.shape(), this.shape(), this.box(), this.f64(), this.i32());
      case 6:
        return new StrokeOp(this.shape(), this.f64(), this.i32());
      case 7:
        return new RippleOp(this.shape(), this.i32());
      case 8: {
        const o = new TextOp();
        o.text = this.str();
        o.x = this.f64();
        o.baseline = this.f64();
        o.font = this.str();
        o.weight = this.i32();
        o.size = this.f64();
        o.color = this.i32();
        o.scaleX = this.f64();
        o.rotation = this.f64();
        o.letterSpacing = this.f64();
        o.stroke = this.u8() === 0 ? undefined : new TextStroke(this.f64(), this.i32());
        o.shadow = this.u8() === 0 ? undefined : new TextShadow(this.f64(), this.f64(), this.f64(), this.i32());
        this.optStr(); // part
        return o;
      }
      case 9:
        return new IconOp(this.str(), this.box(), this.i32(), this.f64(), this.bool(), this.bool());
      case 10:
        return new StickerOp(this.str(), this.box(), this.f64(), this.ops());
      default:
        throw new Error(`op ${t}`);
    }
  }

  private states(): number[] {
    const n = this.i32();
    const out: number[] = [];
    for (let i = 0; i < n; i++) {
      out.push(this.u8());
    }
    return out;
  }

  private transition(): KeyTime | undefined {
    if (this.u8() === 0) {
      return undefined;
    }
    const ms = this.i32();
    return new KeyTime(ms, this.str());
  }

  private stringMap(): Map<string, string> {
    const m = new Map<string, string>();
    const n = this.i32();
    for (let i = 0; i < n; i++) {
      const k = this.str();
      m.set(k, this.str());
    }
    return m;
  }

  private key(): KeyNode {
    const k = new KeyNode();
    k.id = this.str();
    k.copy = this.i32();
    k.kind = this.str();
    k.role = this.optStr();
    k.shape = this.shape();
    k.bounds = this.box();
    k.hit = this.shape();
    this.box(); // anchor, up
    k.states = this.states();
    const faces = this.i32();
    for (let i = 0; i < faces; i++) {
      const s = this.states();
      k.faces.set(faceKey(s), this.ops());
    }
    k.a11y = this.str();
    k.actions = this.stringMap();
    k.label = this.optStr();
    this.optStr(); // alt
    this.optStr(); // altRaw
    if (this.u8() !== 0) { // popup
      k.popupFrom = this.str();
      this.optStr();
      const n = this.i32();
      for (let i = 0; i < n; i++) {
        k.popupItems.push(this.str());
        this.optStr();
      }
      this.stringMap();
    }
    const menu = this.i32();
    for (let i = 0; i < menu; i++) {
      this.str();
      this.optStr();
      k.menu.push(this.str());
    }
    k.sound = this.str();
    k.ownSound = this.optStr();
    k.shortcut = this.optStr();
    if (this.u8() !== 0) { // letters
      const n = this.i32();
      for (let i = 0; i < n; i++) {
        k.letters += this.str();
      }
    }
    this.bool(); // lean
    this.u8(); // face
    this.bool(); // margin
    if (this.u8() !== 0) { // motion
      const m = new PressMotion();
      m.fade = this.transition();
      m.press = this.transition();
      m.scale = this.f64();
      m.sink = this.f64();
      k.press = m;
      if (this.u8() !== 0) {
        const e = this.u8();
        const fx = new KeyEffect();
        fx.file = this.str();
        if (e === 0) {
          fx.radius = this.f64();
          fx.ms = this.i32();
        } else if (e === 1) {
          fx.ripple = false;
          fx.count = this.i32();
          fx.spread = this.f64();
          fx.ms = this.i32();
        } else {
          throw new Error(`effect ${e}`);
        }
        k.effect = fx;
      }
    }
    const fates = this.i32();
    for (let i = 0; i < fates; i++) {
      const up = this.bool();
      const f = this.u8();
      if (f === 1) {
        k.fates.set(up, `short:${this.str()}`);
      } else if (f > 3) {
        throw new Error(`mark fate ${f}`);
      } else {
        k.fates.set(up, f === 0 ? 'set' : f === 2 ? 'sign' : 'dropped');
      }
    }
    this.box(); // head
    this.box(); // content
    return k;
  }

  private slot(): SlotNode {
    const s = new SlotNode();
    s.kind = this.str();
    s.id = this.optStr();
    s.bounds = this.box();
    s.ops = this.ops();
    if (this.u8() !== 0) { // ink
      this.i32();
      this.f64();
    }
    s.list = this.optStr();
    s.across = this.u8() === 1;
    s.show = this.i32();
    return s;
  }

  private problems(): Problem[] {
    const n = this.i32();
    const out: Problem[] = [];
    for (let i = 0; i < n; i++) {
      out.push(new Problem(this.i32(), this.str()));
    }
    return out;
  }

  private scene(): Scene {
    const s = new Scene();
    s.width = this.f64();
    s.height = this.f64();
    s.base = this.ops();
    const keys = this.i32();
    for (let i = 0; i < keys; i++) {
      s.keys.push(this.key());
    }
    const slots = this.i32();
    for (let i = 0; i < slots; i++) {
      s.slots.push(this.slot());
    }
    s.board = this.box();
    s.preview = this.bool();
    s.popups = this.bool();
    s.warnings = this.problems();
    return s;
  }

  /** A popup's answer, as read does a scene's. */
  static readPopup(buffer: ArrayBuffer, lacking: Lacking[], utf8: Utf8 = systemUtf8): PopupAnswer | undefined {
    const r = new SceneBytes(buffer, utf8);
    const format = r.u8();
    if (format !== FORMAT) {
      throw new Error(`the popup's bytes are format ${format}, not ${FORMAT}`);
    }
    const tag = r.u8();
    const out = new PopupAnswer();
    if (tag === 0) {
      const kind = r.u8();
      if (kind === 0) {
        out.scene = r.scene();
      } else if (kind === 2) {
        const n = r.i32();
        for (let i = 0; i < n; i++) {
          out.numbers.push(r.f64());
        }
      } else {
        throw new Error(`popup answer ${kind}`);
      }
    } else if (tag === 1) {
      out.problems = r.problems();
    } else if (tag === 2) {
      r.lacking(lacking);
      return undefined;
    } else {
      throw new Error(`answer ${tag}`);
    }
    if (r.at !== buffer.byteLength) {
      throw new Error(`${buffer.byteLength - r.at} of the popup's bytes not read`);
    }
    return out;
  }

  private lacking(lacking: Lacking[]): void {
    const n = this.i32();
    for (let i = 0; i < n; i++) {
      lacking.push(new Lacking(this.str(), this.str(), this.i32(), this.f64(), this.f64()));
    }
  }

  /** The scene or its problems; undefined where the build lacked sizes, each pushed to lacking to be measured. */
  static read(buffer: ArrayBuffer, lacking: Lacking[], utf8: Utf8 = systemUtf8): Built | undefined {
    const r = new SceneBytes(buffer, utf8);
    const format = r.u8();
    if (format !== FORMAT) {
      throw new Error(`the scene's bytes are format ${format}, not ${FORMAT}`);
    }
    const tag = r.u8();
    let out: Built | undefined = undefined;
    if (tag === 0) {
      out = new Built(r.scene(), []);
    } else if (tag === 1) {
      out = new Built(undefined, r.problems());
    } else if (tag === 2) {
      const n = r.i32();
      for (let i = 0; i < n; i++) {
        lacking.push(new Lacking(r.str(), r.str(), r.i32(), r.f64(), r.f64()));
      }
    } else {
      throw new Error(`answer ${tag}`);
    }
    if (r.at !== buffer.byteLength) {
      throw new Error(`${buffer.byteLength - r.at} of the scene's bytes not read`);
    }
    return out;
  }
}

/**
 * Asks until every text's size is known, as Android's RustScenes does: each round's lacking texts measured and told
 * at once; undefined if they are still not all known after MAX_ROUNDS.
 */
export function untilSized<T>(ask: (lacking: Lacking[]) => T | undefined, tell: (sizes: SceneSize[]) => void,
  measure: (t: Lacking) => SceneSize): T | undefined {
  for (let round = 0; round < MAX_ROUNDS; round++) {
    const lacking: Lacking[] = [];
    const answer = ask(lacking);
    if (answer !== undefined) {
      return answer;
    }
    tell(lacking.map(measure));
  }
  return undefined;
}

export function buildScene(theme: SceneTheme, layout: SceneLayout, envJson: string, measurer: SceneMeasurer,
  measure: (t: Lacking) => SceneSize): Built {
  return untilSized((lacking: Lacking[]) => SceneBytes.read(sceneBuild(theme, layout, envJson, measurer), lacking),
    (sizes: SceneSize[]) => measurer.tell(sizes), measure) ??
    new Built(undefined, [new Problem(0, `the scene's text sizes were not all known after ${MAX_ROUNDS} builds`)]);
}

/** A popup asked until every text's size is known, as buildScene builds. */
export function askPopup(ask: () => ArrayBuffer, measurer: SceneMeasurer, measure: (t: Lacking) => SceneSize): PopupAnswer {
  const answer = untilSized((lacking: Lacking[]) => SceneBytes.readPopup(ask(), lacking),
    (sizes: SceneSize[]) => measurer.tell(sizes), measure);
  if (answer !== undefined) {
    return answer;
  }
  const out = new PopupAnswer();
  out.problems = [new Problem(0, `the popup's text sizes were not all known after ${MAX_ROUNDS} asks`)];
  return out;
}
