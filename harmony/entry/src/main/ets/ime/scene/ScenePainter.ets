// A scene's ops drawn on an ArkUI canvas as the app's ScenePainter draws them: the port of web/theme-maker's
// CanvasPainter. A blur is the shadow of the shape put far off, as there. What the web lays on a layer (a fill less a
// hole, an inner shadow's ring) is one even-odd path here; a translucent text outline laid over its fill and the theme's
// picture without its file are not drawn: their stand-ins, logged once. A theme's images and fonts come from its PaintAssets.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { image } from '@kit.ImageKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SceneSize } from 'libyoumo_ohos.so';
import {
  Box, FillOp, GradientOp, IconOp, InnerShadowOp, Lacking, NineSliceOp, Op, PathStep, PictureOp, RippleOp, ShadowOp, Shape,
  StickerOp, StrokeOp, TextOp
} from './SceneBytes';

const DOMAIN = 0x5970;
const TAG = 'youmo';

const SIGMA_SCALE = 0.57735;
const SIGMA_BIAS = 0.5;
const MITER_LIMIT = 4.0;
const HALF_TURN = 180.0;
const FAR = 100000.0;
const OPAQUE = '#000000';
// a text's family where the theme gives none of its own
export const FAMILY = 'sans-serif';
const MAX_UPSCALE = 3.0;

/** A path of an app icon (youmo-engine-icons.json): filled in the tint, or its own colour, or stroked. */
export interface IconPath {
  d: string;
  stroke?: number;
  fill?: number;
  rule?: string;
  alpha?: number;
  transform?: string;
}

/** An app icon's view box and paths; vx/vy only for a theme's SVG, fitted alike rather than stretched. */
export interface IconData {
  vw: number;
  vh: number;
  vx?: number;
  vy?: number;
  paths: IconPath[];
}

export function css(argb: number): string {
  const a = (argb >>> 24) & 0xFF;
  return `rgba(${(argb >>> 16) & 0xFF},${(argb >>> 8) & 0xFF},${argb & 0xFF},${a / 255})`;
}

export function font(weight: number, size: number, family: string): string {
  return `${weight} ${size}px ${family}`;
}

// Android's font closes up full-width marks in a row (chws), which a canvas has no setting for here
const MARKS_TOGETHER = /^[，。、？！；：]{2,}$/;

/** Where each of such marks goes, its ink in the middle of half an em; undefined for any other text. c has the font. */
function together(c: CanvasRenderer, text: string, size: number): number[] | undefined {
  return !MARKS_TOGETHER.test(text) ? undefined : Array.from(text).map((mark: string, i: number) => {
    const m = c.measureText(mark);
    return (i + 0.5) * size / 2 - (m.actualBoundingBoxRight - m.actualBoundingBoxLeft) / 2;
  });
}

// the ink of a text an opening bracket starts is measured as if closed up to the line's start, and drawn where it is:
// the bracket's, its closing one's mirrored
const OPENING = '（〔［｛《〈「『【';
const CLOSING = '）〕］｝》〉」』】';

// a text the engine asks the size of, as [c] draws it
export function measured(c: CanvasRenderer, t: Lacking, family: string): SceneSize {
  c.font = font(t.weight, t.size, family);
  c.letterSpacing = `${t.letterSpacing * t.size}px`;
  const m = c.measureText(t.text);
  const marks = together(c, t.text, t.size);
  const n = marks === undefined ? 0 : marks.length;
  const last = n === 0 ? undefined : c.measureText(t.text.substring(n - 1));
  const first = t.text.charAt(0);
  const opens = OPENING.indexOf(first);
  const own = opens < 0 ? undefined : c.measureText(first);
  const shift = own === undefined ? 0 :
    own.width + c.measureText(CLOSING.charAt(opens)).actualBoundingBoxLeft - own.actualBoundingBoxRight;
  const size: SceneSize = {
    text: t.text,
    font: t.font,
    weight: t.weight,
    size: t.size,
    letterSpacing: t.letterSpacing,
    advance: n === 0 ? m.width : n * t.size / 2,
    inkLeft: (marks?.[0] ?? shift) - m.actualBoundingBoxLeft,
    inkTop: -m.actualBoundingBoxAscent,
    inkRight: last === undefined ? m.actualBoundingBoxRight + shift : marks![n - 1] + last.actualBoundingBoxRight,
    inkBottom: m.actualBoundingBoxDescent,
    top: -m.fontBoundingBoxAscent,
    bottom: m.fontBoundingBoxDescent
  };
  return size;
}

/** A theme's image decoded, with its size in px. */
export interface Picture {
  image: image.PixelMap;
  width: number;
  height: number;
  // its size over the file's, where it was decoded smaller
  shrunk: number;
}

/** A theme's files as the painter needs them: web CanvasPainter's PaintAssets. */
export interface PaintAssets {
  // the canvas family a text op's font is drawn in
  family(font: string): string;
  image(file: string): Picture | undefined;
  // the theme's raster icon of this name
  icon(name: string): Picture | undefined;
  // the theme's SVG icon of this name
  outline(name: string): IconData | undefined;
  // the theme's picture over the whole canvas, blurred and darkened as given (else the picture's own)
  picture(blurDp: number | undefined, brightness: number | undefined, width: number, height: number,
    density: number): ImageBitmap | undefined;
  // a bitmap made from the theme's files, kept by [key] while they are: made at each key's press, each would hold native
  // memory till a collection
  keep(key: string, make: () => ImageBitmap): ImageBitmap;
}

export class NoAssets implements PaintAssets {
  family(_font: string): string {
    return FAMILY;
  }

  image(_file: string): Picture | undefined {
    return undefined;
  }

  icon(_name: string): Picture | undefined {
    return undefined;
  }

  outline(_name: string): IconData | undefined {
    return undefined;
  }

  picture(_blurDp: number | undefined, _brightness: number | undefined, _width: number, _height: number,
    _density: number): ImageBitmap | undefined {
    return undefined;
  }

  keep(_key: string, make: () => ImageBitmap): ImageBitmap {
    return make();
  }
}

/** An image w×h scaled alike to sit in box, centred, never past 3 times its own size (a raster icon, a sticker). */
function fitted(w: number, h: number, box: Box): Box {
  const cx = (box.left + box.right) / 2;
  const cy = (box.top + box.bottom) / 2;
  if (w <= 0 || h <= 0) {
    return new Box(cx, cy, cx, cy);
  }
  const k = Math.min((box.right - box.left) / w, (box.bottom - box.top) / h, MAX_UPSCALE);
  return new Box(cx - w * k / 2, cy - h * k / 2, cx + w * k / 2, cy + h * k / 2);
}

class Piece {
  src: Box;
  dst: Box;

  constructor(src: Box, dst: Box) {
    this.src = src;
    this.dst = dst;
  }
}

function fit(a: number, b: number, room: number): number[] {
  if (a + b <= room) {
    return [a, b];
  }
  const k = room / (a + b);
  return [a * k, b * k];
}

// the edges between pieces on whole pixels, as the app's: two pieces meeting mid-pixel leave a seam; a side with no
// inset keeps the target's own edge
function inner(near: number, far: number, lo: number, hi: number): number[] {
  const x1 = near === 0 ? lo : Math.min(Math.max(Math.round(lo + near), lo), hi);
  return [x1, far === 0 ? hi : Math.min(Math.max(Math.round(hi - far), x1), hi)];
}

function hasSize(b: Box): boolean {
  return b.right > b.left && b.bottom > b.top;
}

// web/theme-maker's nineSliceCut (canvas.js); insets and pxPerDp are in the file's own pixels, srcW and srcH [shrunk] of
// them
export function nineSliceCut(srcW: number, srcH: number, shrunk: number, insets: number[], filePerDp: number, target: Box,
  density: number): Piece[] {
  const left = insets[0] * shrunk;
  const top = insets[1] * shrunk;
  const right = insets[2] * shrunk;
  const bottom = insets[3] * shrunk;
  const pxPerDp = filePerDp * shrunk;
  if (left === 0 && top === 0 && right === 0 && bottom === 0) {
    return [new Piece(new Box(0, 0, srcW, srcH), target)];
  }
  const scale = density / pxPerDp;
  const dh = fit(left * scale, right * scale, target.right - target.left);
  const dv = fit(top * scale, bottom * scale, target.bottom - target.top);
  const sh = fit(left, right, srcW);
  const sv = fit(top, bottom, srcH);
  const sx = [0, sh[0], srcW - sh[1], srcW];
  const sy = [0, sv[0], srcH - sv[1], srcH];
  const dx = [target.left].concat(inner(dh[0], dh[1], target.left, target.right)).concat([target.right]);
  const dy = [target.top].concat(inner(dv[0], dv[1], target.top, target.bottom)).concat([target.bottom]);
  const out: Piece[] = [];
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 3; c++) {
      const src = new Box(sx[c], sy[r], sx[c + 1], sy[r + 1]);
      const dst = new Box(dx[c], dy[r], dx[c + 1], dy[r + 1]);
      if (hasSize(src) && hasSize(dst)) {
        out.push(new Piece(src, dst));
      }
    }
  }
  return out;
}

function alphaOf(argb: number): number {
  return (argb >>> 24) & 0xFF;
}

function sigma(radius: number): number {
  return radius > 0 ? SIGMA_SCALE * radius + SIGMA_BIAS : 0;
}

const skipped: Set<string> = new Set();
// each icon path parsed once, not at each whole-canvas draw (each key's press); the app's icons and a theme's few
const PATHS: Map<string, Path2D> = new Map();
const PATHS_MOST = 1024;

function pathOf(d: string): Path2D {
  let p = PATHS.get(d);
  if (p === undefined) {
    if (PATHS.size >= PATHS_MOST) {
      PATHS.clear();
    }
    p = new Path2D(d);
    PATHS.set(d, p);
  }
  return p;
}

function skip(what: string): void {
  if (!skipped.has(what)) {
    skipped.add(what);
    hilog.warn(DOMAIN, TAG, 'scene: %{public}s not drawn yet', what);
  }
}

export class ScenePainter {
  private readonly c: CanvasRenderer;
  private readonly icons: Map<string, IconData>;
  private readonly density: number;
  assets: PaintAssets = new NoAssets();
  // the canvas's size in px, which the theme's picture covers
  width: number = 0;
  height: number = 0;
  // the picture covers the whole keyboard, the bar above the canvas too, as Android's PictureHost: the canvas's place in it
  pictureTop: number = 0;
  pictureHeight: number = 0;

  // CanvasRenderer: an on-screen context or an offscreen one of a fixed size, as the symbol faces use
  constructor(c: CanvasRenderer, icons: Map<string, IconData>, density: number) {
    this.c = c;
    this.icons = icons;
    this.density = density;
  }

  // the alpha of texts, icons and stickers: less on the keys written on
  faded: number = 1;
  // the alpha a face is drawn in, on the canvas too. Images are given it each time: while a canvas's alpha is not set,
  // drawImage keeps the last image's, which restore() does not take back
  alpha: number = 1;

  drawAll(ops: Op[]): void {
    for (const op of ops) {
      this.draw(op);
    }
  }

  draw(op: Op): void {
    const c = this.c;
    if (op instanceof FillOp) {
      const f = op as FillOp;
      if (f.less === undefined) {
        this.fill(f.shape, f.color);
      } else {
        // the hole inside the shape: even-odd leaves it out, as the web's cut does
        c.beginPath();
        this.add(f.shape);
        this.add(f.less);
        c.fillStyle = css(f.color);
        c.fill('evenodd');
      }
    } else if (op instanceof RippleOp) {
      const r = op as RippleOp;
      this.fill(r.shape, r.color);
    } else if (op instanceof ShadowOp) {
      const s = op as ShadowOp;
      this.blurred(s.blur, s.color, () => {
        this.trace(s.shape);
        c.fill();
      });
    } else if (op instanceof InnerShadowOp) {
      this.innerShadow(op as InnerShadowOp);
    } else if (op instanceof StrokeOp) {
      const s = op as StrokeOp;
      this.trace(s.shape);
      c.strokeStyle = css(s.color);
      c.lineWidth = s.width;
      // Paint's miter limit, not a canvas's 10
      c.miterLimit = MITER_LIMIT;
      c.lineJoin = 'miter';
      c.stroke();
    } else if (op instanceof GradientOp) {
      this.gradient(op as GradientOp);
    } else if (op instanceof NineSliceOp) {
      this.nineSlice(op as NineSliceOp);
    } else if (op instanceof PictureOp) {
      this.picture(op as PictureOp);
    } else if (op instanceof TextOp) {
      this.text(op as TextOp);
    } else if (op instanceof IconOp) {
      this.icon(op as IconOp);
    } else if (op instanceof StickerOp) {
      this.sticker(op as StickerOp);
    }
  }

  // the picture is the whole keyboard's: a shape filled with it shows its part
  private picture(op: PictureOp): void {
    const whole = Math.max(this.pictureHeight, this.height);
    const p = this.assets.picture(op.blurDp, op.brightness, this.width, whole, this.density);
    if (p !== undefined) {
      const c = this.c;
      c.save();
      this.trace(op.shape);
      c.clip();
      c.globalAlpha = this.alpha;
      c.drawImage(p, 0, -this.pictureTop, this.width, whole);
      c.restore();
    } else {
      skip('pictures');
    }
    if (op.over !== undefined) {
      this.fill(op.shape, op.over);
    }
  }

  private fill(shape: Shape, color: number): void {
    this.trace(shape);
    this.c.fillStyle = css(color);
    this.c.fill();
  }

  private innerShadow(op: InnerShadowOp): void {
    const c = this.c;
    c.save();
    this.trace(op.shape);
    c.clip();
    const r = op.ring;
    this.blurred(op.blur, op.color, () => {
      c.beginPath();
      c.rect(r.left, r.top, r.width, r.height);
      this.add(op.hole);
      c.fill('evenodd');
    });
    c.restore();
  }

  private blurred(radius: number, color: number, draw: () => void): void {
    const c = this.c;
    if (radius <= 0) {
      c.fillStyle = css(color);
      c.strokeStyle = css(color);
      draw();
      return;
    }
    c.save();
    c.shadowColor = css(color);
    c.shadowBlur = 2 * sigma(radius);
    // unlike a web canvas's, ArkUI's shadow offset and blur turn and scale with the canvas
    c.shadowOffsetX = FAR;
    c.translate(-FAR, 0);
    c.fillStyle = OPAQUE;
    c.strokeStyle = OPAQUE;
    draw();
    c.restore();
  }

  private gradient(op: GradientOp): void {
    const b = op.shape.bounds;
    const a = op.angle * Math.PI / HALF_TURN;
    const dx = Math.sin(a);
    const dy = -Math.cos(a);
    const half = Math.abs(b.width / 2 * dx) + Math.abs(b.height / 2 * dy);
    const g = this.c.createLinearGradient(b.centerX - dx * half, b.centerY - dy * half, b.centerX + dx * half,
      b.centerY + dy * half);
    for (let i = 0; i < op.colors.length; i++) {
      g.addColorStop(Math.min(1, Math.max(0, op.stops[i])), css(op.colors[i]));
    }
    this.trace(op.shape);
    this.c.fillStyle = g;
    this.c.fill();
  }

  private text(op: TextOp): void {
    const c = this.c;
    const rotated = op.rotation !== 0;
    if (rotated) {
      c.save();
      c.translate(op.x, op.baseline);
      c.rotate(op.rotation * Math.PI / HALF_TURN);
      c.translate(-op.x, -op.baseline);
    }
    const stroke = op.stroke;
    const shadow = op.shadow;
    if (shadow !== undefined) {
      this.blurred(shadow.blur, shadow.color, () => this.glyphs(op, op.x + shadow.dx, op.baseline + shadow.dy,
        stroke === undefined ? 0 : stroke.width, shadow.blur > 0));
    }
    if (stroke !== undefined) {
      c.fillStyle = css(stroke.color);
      c.strokeStyle = css(stroke.color);
      this.glyphs(op, op.x, op.baseline, stroke.width);
    }
    if (alphaOf(op.color) !== 0) {
      c.fillStyle = css(op.color);
      this.glyphs(op, op.x, op.baseline, 0);
    }
    if (rotated) {
      c.restore();
    }
  }

  private glyphs(op: TextOp, x: number, y: number, stroke: number, far: boolean = false): void {
    const c = this.c;
    const spacing = op.letterSpacing * op.size;
    c.save();
    c.globalAlpha = this.faded;
    c.font = font(op.weight, op.size, this.assets.family(op.font));
    c.letterSpacing = `${spacing}px`;
    c.textAlign = 'left';
    c.textBaseline = 'alphabetic';
    // Paint spaces letters half before each, a canvas all after
    c.translate(x + spacing * op.scaleX / 2, y);
    if (op.scaleX !== 1) {
      c.scale(op.scaleX, 1);
      if (far) {
        // the squeeze shortens the shadow's offset too
        c.shadowOffsetX = FAR / op.scaleX;
      }
    }
    const marks = together(c, op.text, op.size);
    const draw = (text: string, at: number): void => {
      if (stroke > 0) {
        c.lineWidth = 2 * stroke;
        c.lineJoin = 'round';
        c.strokeText(text, at, 0);
      }
      c.fillText(text, at, 0);
    };
    if (marks === undefined) {
      draw(op.text, 0);
    } else {
      marks.forEach((at: number, i: number) => draw(op.text.charAt(i), at));
    }
    c.restore();
  }

  private nineSlice(op: NineSliceOp): void {
    const picture = this.assets.image(op.file);
    if (picture === undefined) {
      if (op.fallback !== undefined) {
        this.fill(op.shape, op.fallback);
      }
      return;
    }
    const c = this.c;
    c.save();
    this.trace(op.shape);
    c.clip();
    c.globalAlpha = this.alpha;
    for (const p of nineSliceCut(picture.width, picture.height, picture.shrunk, op.insets, op.pxPerDp, op.shape.bounds,
      this.density)) {
      const sl = Math.trunc(p.src.left);
      const st = Math.trunc(p.src.top);
      const sw = Math.trunc(p.src.right) - sl;
      const sh = Math.trunc(p.src.bottom) - st;
      if (sw > 0 && sh > 0) {
        c.drawImage(picture.image, sl, st, sw, sh, p.dst.left, p.dst.top, p.dst.right - p.dst.left,
          p.dst.bottom - p.dst.top);
      }
    }
    c.restore();
  }

  private sticker(op: StickerOp): void {
    const picture = this.assets.image(op.file);
    if (picture === undefined) {
      this.drawAll(op.standIn);
      return;
    }
    if (op.alpha <= 0) {
      return;
    }
    const at = fitted(picture.width, picture.height, op.box);
    const c = this.c;
    c.save();
    c.globalAlpha = Math.min(op.alpha * this.faded, 1);
    c.drawImage(picture.image, at.left, at.top, at.right - at.left, at.bottom - at.top);
    c.restore();
  }

  private raster(op: IconOp, picture: Picture): void {
    const b = op.box;
    const at = fitted(picture.width, picture.height, b);
    const w = at.right - at.left;
    const h = at.bottom - at.top;
    const c = this.c;
    c.save();
    if (op.rotation !== 0) {
      const cx = (b.left + b.right) / 2;
      const cy = (b.top + b.bottom) / 2;
      c.translate(cx, cy);
      c.rotate(op.rotation * Math.PI / HALF_TURN);
      c.translate(-cx, -cy);
    }
    c.globalAlpha = alphaOf(op.tint) / 255 * this.faded;
    if (!op.tintMask) {
      c.drawImage(picture.image, at.left, at.top, w, h);
    } else {
      // its alpha alone, in the tint: the colour laid source-in on a layer, the layer laid at the tint's alpha
      const lw = Math.max(1, Math.ceil(w));
      const lh = Math.max(1, Math.ceil(h));
      const density = this.density;
      const tinted = this.assets.keep(`tint:${op.name}:${(op.tint | 0xFF000000) >>> 0}:${lw}x${lh}@${density}`, () => {
        // its size is in vp whatever unit it draws in, as ThemeFiles.picture's
        const layer = new OffscreenCanvasRenderingContext2D(lw / density, lh / density,
          new RenderingContextSettings(true), LengthMetricsUnit.PX);
        layer.drawImage(picture.image, 0, 0, lw, lh);
        layer.globalCompositeOperation = 'source-in';
        layer.fillStyle = css((op.tint | 0xFF000000) >>> 0);
        layer.fillRect(0, 0, lw, lh);
        return layer.transferToImageBitmap();
      });
      c.drawImage(tinted, at.left, at.top, lw, lh);
    }
    c.restore();
  }

  private icon(op: IconOp): void {
    if (op.raster) {
      const picture = this.assets.icon(op.name);
      if (picture !== undefined) {
        if (alphaOf(op.tint) !== 0) {
          this.raster(op, picture);
        }
        return;
      }
    }
    const icon = this.assets.outline(op.name) ?? this.icons.get(op.name);
    if (icon === undefined) {
      skip(`the icon ${op.name}`);
      return;
    }
    if (alphaOf(op.tint) === 0) {
      return;
    }
    const c = this.c;
    const b = op.box;
    const left = Math.round(b.left);
    const top = Math.round(b.top);
    const w = Math.round(b.right) - left;
    const h = Math.round(b.bottom) - top;
    c.save();
    c.globalAlpha = this.faded;
    c.translate(left, top);
    if (op.rotation !== 0) {
      c.translate(w / 2, h / 2);
      c.rotate(op.rotation * Math.PI / HALF_TURN);
      c.translate(-w / 2, -h / 2);
    }
    if (icon.vx === undefined || icon.vy === undefined) {
      // the app's own icons stretch to the box as VectorDrawable bounds do
      c.scale(w / icon.vw, h / icon.vh);
    } else {
      // a theme's SVG scaled alike and centred, as SvgSubset.Icon.fit
      const s = Math.min(w / icon.vw, h / icon.vh);
      c.translate((w - icon.vw * s) / 2 - icon.vx * s, (h - icon.vh * s) / 2 - icon.vy * s);
      c.scale(s, s);
    }
    const tint = css(op.tint);
    for (const p of icon.paths) {
      c.save();
      if (p.transform !== undefined) {
        this.transform(p.transform);
      }
      if (p.alpha !== undefined) {
        c.globalAlpha = p.alpha * this.faded;
      }
      const path = pathOf(p.d);
      if (p.stroke !== undefined) {
        c.strokeStyle = tint;
        c.lineWidth = p.stroke;
        // an earlier op may have left other stroke settings
        c.lineCap = 'butt';
        c.lineJoin = 'miter';
        c.miterLimit = MITER_LIMIT;
        c.stroke(path);
      } else {
        if (p.fill !== undefined) {
          const f = p.fill;
          const a = Math.round(alphaOf(f) * alphaOf(op.tint) / 255);
          c.fillStyle = css(((a << 24) | (f & 0xFFFFFF)) >> 0);
        } else {
          c.fillStyle = tint;
        }
        c.fill(path, p.rule === 'evenodd' ? 'evenodd' : 'nonzero');
      }
      c.restore();
    }
    c.restore();
  }

  private transform(t: string): void {
    const step = new RegExp('(translate|rotate|scale)\\(([^)]*)\\)', 'g');
    let m = step.exec(t);
    while (m !== null) {
      const v = m[2].trim().split(new RegExp('[\\s,]+')).filter((s) => s.length > 0).map((s) => Number(s));
      if (m[1] === 'translate') {
        this.c.translate(v[0], v.length > 1 ? v[1] : 0);
      } else if (m[1] === 'rotate') {
        this.c.rotate(v[0] * Math.PI / HALF_TURN);
      } else {
        this.c.scale(v[0], v.length > 1 ? v[1] : v[0]);
      }
      m = step.exec(t);
    }
  }

  private trace(shape: Shape): void {
    this.c.beginPath();
    this.add(shape);
  }

  private add(shape: Shape): void {
    const c = this.c;
    if (shape.path !== undefined) {
      for (const o of shape.path) {
        if (o.step === PathStep.MoveTo) {
          c.moveTo(o.x, o.y);
        } else if (o.step === PathStep.LineTo) {
          c.lineTo(o.x, o.y);
        } else {
          c.closePath();
        }
      }
      return;
    }
    const b = shape.bounds;
    const radii = shape.radii;
    if (radii === undefined || radii.every((r) => r <= 0)) {
      c.rect(b.left, b.top, b.width, b.height);
    } else {
      this.roundRect(b, radii);
    }
  }

  // radii too large for a side all scaled down alike, as Skia does
  private roundRect(b: Box, radii: number[]): void {
    const c = this.c;
    const k = [1, b.width / (radii[0] + radii[1]), b.width / (radii[2] + radii[3]), b.height / (radii[0] + radii[3]),
      b.height / (radii[1] + radii[2])].filter((x) => Number.isFinite(x) && x > 0).reduce((a, x) => Math.min(a, x), 1);
    const r = radii.map((x) => Math.max(0, x) * k);
    const tl = r[0];
    const tr = r[1];
    const br = r[2];
    const bl = r[3];
    c.moveTo(b.left + tl, b.top);
    c.lineTo(b.right - tr, b.top);
    if (tr > 0) {
      c.arc(b.right - tr, b.top + tr, tr, -Math.PI / 2, 0);
    }
    c.lineTo(b.right, b.bottom - br);
    if (br > 0) {
      c.arc(b.right - br, b.bottom - br, br, 0, Math.PI / 2);
    }
    c.lineTo(b.left + bl, b.bottom);
    if (bl > 0) {
      c.arc(b.left + bl, b.bottom - bl, bl, Math.PI / 2, Math.PI);
    }
    c.lineTo(b.left, b.top + tl);
    if (tl > 0) {
      c.arc(b.left + tl, b.top + tl, tl, Math.PI, Math.PI * 3 / 2);
    }
    c.closePath();
  }
}
