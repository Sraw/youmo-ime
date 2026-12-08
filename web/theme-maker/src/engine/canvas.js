// The page's text measurer and painter on a 2D canvas, as the app's ScenePainter draws; the ops are bytes.js's.
const css = (c) => 'rgba(' + (c >> 16 & 255) + ',' + (c >> 8 & 255) + ',' + (c & 255) + ',' + (c >>> 24) / 255 + ')';
const opaque = (c) => c | 0xff000000;
const alphaOf = (c) => c >>> 24;
const cssFont = (weight, size, family) => weight + ' ' + size + 'px ' + family;
const radians = (degrees) => degrees * Math.PI / 180;
const within = (v, lo, hi) => Math.min(Math.max(v, lo), hi);
// Kotlin's round, as the app's: a half to the even
const roundEven = (v) => { const f = Math.floor(v); const d = v - f; return d < 0.5 || (d === 0.5 && f % 2 === 0) ? f : f + 1; };

/**
 * The page's fonts' extents per em, [regular, bold] of [yMax, -yMin] of their head tables: the sources' (Robolectric's
 * Roboto and Noto Sans CJK SC, tools/subset-fonts.py), not the subsets', whose boxes the subsetting made the kept
 * glyphs'. Android's FontMetrics top and bottom of the same fonts.
 */
const EXTENTS = {
  '"Youmo Latin"': [[2163 / 2048, 555 / 2048], [2163 / 2048, 555 / 2048]],
  '"Youmo Han"': [[1.808, 1.048], [1.806, 1.046]],
};

// none (node, a worker without one) is a yes, a font it cannot read a no
function fontLoaded(font) {
  const set = typeof document !== 'undefined' ? document.fonts : (typeof self !== 'undefined' ? self.fonts : null);
  if (!set) return true;
  try { return set.check(font); } catch (e) { return false; }
}

/**
 * A 2D context's measureText as the engine's TextMeasurer: [advance, the ink's box, top, bottom]. A browser gives no
 * yMax, so the page's own two fonts have theirs in EXTENTS. A text measured before its font is in is the fallback
 * font's, and not kept: the scene built once the fonts are in is theirs.
 */
class CanvasMeasurer {
  constructor(ctx, family, loaded = fontLoaded, limit = 1024) {
    Object.assign(this, { ctx, family, loaded, limit, kept: new Map() });
  }

  measure(text, font, weight, size) {
    const key = font + '\u0000' + weight + '\u0000' + size + '\u0000' + text;
    const had = this.kept.get(key);
    if (had) {
      // the last asked for at the end: the first is the one longest not asked for
      this.kept.delete(key);
      this.kept.set(key, had);
      return had;
    }
    const families = this.family(font);
    const asked = cssFont(weight, size, families);
    this.ctx.font = asked;
    this.ctx.letterSpacing = '0px';
    const m = this.ctx.measureText(text);
    // a browser that gives no box (none known now): a Latin font's usual proportions
    const n = (v, fallback) => (Number.isFinite(v) ? v : fallback);
    const advance = n(m.width, 0);
    const extent = (EXTENTS[families.split(',')[0].trim()] || [])[weight >= 600 ? 1 : 0];
    const metrics = [
      advance,
      -n(m.actualBoundingBoxLeft, 0), -n(m.actualBoundingBoxAscent, size * 0.7), n(m.actualBoundingBoxRight, advance), n(m.actualBoundingBoxDescent, 0),
      extent ? -extent[0] * size : -n(m.fontBoundingBoxAscent, size * 1.05),
      extent ? extent[1] * size : n(m.fontBoundingBoxDescent, size * 0.3),
    ];
    if (this.loaded(asked)) {
      if (this.kept.size >= this.limit) this.kept.delete(this.kept.keys().next().value);
      this.kept.set(key, metrics);
    }
    return metrics;
  }
}

/**
 * A nine-slice image cut as the app cuts it (ime-core's NineSliceLayout): its corners [insets] (left, top, right, bottom)
 * source pixels at [pxPerDp], drawn at the screen's [density]; corners wider than the target, or than the image, shrunk
 * alike to fit; no insets, the whole image. `[{src, dst}]`, each a box.
 */
function nineSliceCut(width, height, [left, top, right, bottom], pxPerDp, target, density) {
  if (!left && !top && !right && !bottom) return [{ src: [0, 0, width, height], dst: target }];
  const fit = (a, b, room) => (a + b <= room ? [a, b] : [a * (room / (a + b)), b * (room / (a + b))]);
  // the edges between pieces on whole pixels, as the app's: two pieces meeting mid-pixel leave a seam; a side with no
  // inset keeps the target's own edge
  const inner = (near, far, lo, hi) => {
    const first = near === 0 ? lo : within(roundEven(lo + near), lo, hi);
    return [lo, first, far === 0 ? hi : within(roundEven(hi - far), first, hi), hi];
  };
  const scale = density / pxPerDp;
  const [sl, sr] = fit(left, right, width);
  const [st, sb] = fit(top, bottom, height);
  const sx = [0, sl, width - sr, width];
  const sy = [0, st, height - sb, height];
  const dx = inner(...fit(left * scale, right * scale, target[2] - target[0]), target[0], target[2]);
  const dy = inner(...fit(top * scale, bottom * scale, target[3] - target[1]), target[1], target[3]);
  const hasSize = (b) => b[2] > b[0] && b[3] > b[1];
  const out = [];
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 3; c++) {
      const src = [sx[c], sy[r], sx[c + 1], sy[r + 1]];
      const dst = [dx[c], dy[r], dx[c + 1], dy[r + 1]];
      if (hasSize(src) && hasSize(dst)) out.push({ src, dst });
    }
  }
  return out;
}

function boundsOf(shape) {
  if (shape.rect) return shape.rect;
  const points = shape.path.filter((p) => p.length > 1);
  const xs = points.map((p) => p[1]);
  const ys = points.map((p) => p[2]);
  return points.length ? [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)] : [0, 0, 0, 0];
}

const widthOf = (b) => b[2] - b[0];
const heightOf = (b) => b[3] - b[1];

/** An image [w]×[h] scaled alike to sit in [box], centred, never past 3 times its own size (a raster icon, a sticker). */
function fitted(w, h, box) {
  const cx = (box[0] + box[2]) / 2;
  const cy = (box[1] + box[3]) / 2;
  if (w <= 0 || h <= 0) return [cx, cy, cx, cy];
  const k = Math.min(widthOf(box) / w, heightOf(box) / h, 3);
  return [cx - w * k / 2, cy - h * k / 2, cx + w * k / 2, cy + h * k / 2];
}

// Android's BlurMaskFilter: a radius as a Gaussian's sigma
const sigma = (radius) => (radius > 0 ? 0.57735 * radius + 0.5 : 0);
const FAR = 100000;
const BLACK = '#000000';
// Paint's, not a canvas's 10
const MITER_LIMIT = 4;
// weak: a canvas let go takes its layer with it
const LAYERS = new WeakMap();

function newCanvas(like, w, h) {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  const c = like.ownerDocument.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

/**
 * A scene's ops drawn as the app's ScenePainter draws them, so the page shows what the phone does. A blur is drawn as the
 * shadow of the shape put far off (shadow blur is in every browser, `filter` is not); what Android draws as one shape is
 * drawn on a layer and laid once, so a translucent colour is not laid twice. [assets]: `family(font)`, `image(file)`,
 * `picture(blurDp, brightness)`, `icon(name)` (an app icon's or a theme SVG's paths, or a raster icon `{image, width, height}`).
 */
class CanvasPainter {
  constructor(ctx, assets, density, width, height) {
    // fail here, not midway through a scene
    if (!ctx.canvas) throw new Error('a painter needs a context with a canvas');
    // a canvas without the context's letterSpacing (Safari before 18.4, Firefox before 115) has letters set one by one
    Object.assign(this, { ctx, c: ctx, assets, density, width, height, spaces: 'letterSpacing' in ctx });
  }

  draw(ops) { ops.forEach((op) => this.one(op)); }

  one(op) {
    const c = this.c;
    switch (op.op) {
      case 'fill': return op.less ? this.fillLess(op) : this.fill(op.shape, op.color);
      case 'ripple': return this.fill(op.shape, op.color);
      case 'shadow': return this.blurred(op.blur, op.color, () => { this.trace(op.shape); c.fill(); });
      case 'inner-shadow': return this.innerShadow(op);
      case 'stroke':
        this.trace(op.shape);
        c.strokeStyle = css(op.color);
        c.lineWidth = op.width;
        c.miterLimit = MITER_LIMIT;
        c.lineJoin = 'miter';
        return c.stroke();
      case 'gradient': return this.gradient(op);
      case 'nine-slice': return this.nineSlice(op);
      case 'picture': return this.picture(op);
      case 'text': return this.text(op);
      case 'icon': return this.icon(op);
      case 'sticker': return this.sticker(op);
    }
  }

  fill(shape, color) {
    this.trace(shape);
    this.c.fillStyle = css(color);
    this.c.fill();
  }

  fillLess(op) {
    this.laid(this.area(boundsOf(op.shape)), op.color, 0, () => {
      this.trace(op.shape);
      this.c.fill();
      this.cut(op.less);
    });
  }

  innerShadow(op) {
    const c = this.c;
    c.save();
    this.trace(op.shape);
    c.clip();
    this.laid(this.area(op.ring), op.color, op.blur, () => {
      this.c.beginPath();
      this.c.rect(op.ring[0], op.ring[1], widthOf(op.ring), heightOf(op.ring));
      this.c.fill();
      this.cut(op.hole);
    });
    c.restore();
  }

  cut(shape) {
    this.c.globalCompositeOperation = 'destination-out';
    this.trace(shape);
    this.c.fillStyle = BLACK;
    this.c.fill();
    this.c.globalCompositeOperation = 'source-over';
  }

  /** Self-overlap (a stroke and its fill) is not laid twice, and cut-outs are gone before the blur. */
  laid([x, y, w, h], color, radius, draw) {
    if (w === 0 || h === 0) return;
    const canvas = this.c;
    const l = this.layer();
    const scale = this.deviceScale();
    const m = canvas.getTransform();
    l.save();
    l.setTransform(1, 0, 0, 1, 0, 0);
    l.clearRect(x, y, w, h);
    l.setTransform(m);
    const solid = radius > 0 ? BLACK : css(opaque(color));
    l.fillStyle = solid;
    l.strokeStyle = solid;
    this.c = l;
    try {
      draw();
    } finally {
      this.c = canvas;
      l.restore();
    }
    canvas.save();
    canvas.setTransform(1, 0, 0, 1, 0, 0);
    const lay = () => canvas.drawImage(l.canvas, x, y, w, h, x, y, w, h);
    if (radius > 0) {
      this.blurred(radius, color, lay, scale);
    } else {
      canvas.globalAlpha = alphaOf(color) / 255;
      lay();
    }
    canvas.restore();
  }

  layer() {
    const canvas = this.ctx.canvas;
    const kept = LAYERS.get(canvas);
    if (kept && kept.canvas.width === canvas.width && kept.canvas.height === canvas.height) return kept;
    const l = newCanvas(canvas, canvas.width, canvas.height).getContext('2d');
    LAYERS.set(canvas, l);
    return l;
  }

  /** [box]'s device pixels on the canvas, a pixel round them: [left, top, width, height]. */
  area(box) {
    const t = this.c.getTransform();
    const corners = [[box[0], box[1]], [box[2], box[1]], [box[2], box[3]], [box[0], box[3]]];
    const xs = corners.map(([x, y]) => t.a * x + t.c * y + t.e);
    const ys = corners.map(([x, y]) => t.b * x + t.d * y + t.f);
    const left = Math.max(0, Math.floor(Math.min(...xs)) - 1);
    const top = Math.max(0, Math.floor(Math.min(...ys)) - 1);
    const right = Math.min(this.ctx.canvas.width, Math.ceil(Math.max(...xs)) + 1);
    const bottom = Math.min(this.ctx.canvas.height, Math.ceil(Math.max(...ys)) + 1);
    return [left, top, Math.max(0, right - left), Math.max(0, bottom - top)];
  }

  blurred(radius, color, draw, scale = this.deviceScale()) {
    const c = this.c;
    if (radius <= 0) {
      c.fillStyle = css(color);
      c.strokeStyle = css(color);
      draw();
      return;
    }
    c.save();
    const [a, b] = this.deviceX();
    c.shadowColor = css(color);
    c.shadowBlur = 2 * sigma(radius) * scale;
    c.shadowOffsetX = a * FAR;
    c.shadowOffsetY = b * FAR;
    c.translate(-FAR, 0);
    c.fillStyle = BLACK;
    c.strokeStyle = BLACK;
    draw();
    c.restore();
  }

  deviceX() {
    if (!this.c.getTransform) return [1, 0];
    const m = this.c.getTransform();
    return [m.a, m.b];
  }

  deviceScale() {
    const [a, b] = this.deviceX();
    return Math.sqrt(a * a + b * b);
  }

  gradient(op) {
    const b = boundsOf(op.shape);
    const dx = Math.sin(radians(op.angle));
    const dy = -Math.cos(radians(op.angle));
    const half = Math.abs(widthOf(b) / 2 * dx) + Math.abs(heightOf(b) / 2 * dy);
    const x = (b[0] + b[2]) / 2;
    const y = (b[1] + b[3]) / 2;
    const g = this.c.createLinearGradient(x - dx * half, y - dy * half, x + dx * half, y + dy * half);
    for (const [color, at] of op.stops) g.addColorStop(within(at, 0, 1), css(color));
    this.trace(op.shape);
    this.c.fillStyle = g;
    this.c.fill();
  }

  nineSlice(op) {
    const c = this.c;
    const image = this.assets.image(op.file);
    if (!image) {
      if (op.fallback != null) this.fill(op.shape, op.fallback);
      return;
    }
    const pieces = nineSliceCut(image.width, image.height, op.insets, op.pxPerDp, boundsOf(op.shape), this.density);
    c.save();
    this.trace(op.shape);
    c.clip();
    for (const { src, dst } of pieces) {
      const [sl, st, sr, sb] = src.map(Math.trunc);
      if (sr > sl && sb > st) c.drawImage(image.image, sl, st, sr - sl, sb - st, dst[0], dst[1], widthOf(dst), heightOf(dst));
    }
    c.restore();
  }

  picture(op) {
    const c = this.c;
    const p = this.assets.picture(op.blurDp == null ? null : Math.round(op.blurDp), op.brightness == null ? null : Math.round(op.brightness));
    if (p) {
      c.save();
      this.trace(op.shape);
      c.clip();
      c.drawImage(p, 0, 0, this.width, this.height);
      c.restore();
    }
    if (op.over != null) this.fill(op.shape, op.over);
  }

  text(op) {
    const c = this.c;
    const { stroke, shadow } = op;
    if (op.rotation !== 0) {
      c.save();
      this.turn(op.rotation, op.x, op.baseline);
    }
    if (shadow) {
      const x = op.x + shadow.dx;
      const y = op.baseline + shadow.dy;
      if (stroke) this.laid(this.textArea(op, x, y, stroke.width, shadow.blur), shadow.color, shadow.blur, () => this.glyphs(op, x, y, stroke));
      else this.blurred(shadow.blur, shadow.color, () => this.glyphs(op, x, y, null));
    }
    if (stroke) this.laid(this.textArea(op, op.x, op.baseline, stroke.width, 0), stroke.color, 0, () => this.glyphs(op, op.x, op.baseline, stroke));
    if (alphaOf(op.color) !== 0) {
      c.fillStyle = css(op.color);
      this.glyphs(op, op.x, op.baseline, null);
    }
    if (op.rotation !== 0) c.restore();
  }

  turn(degrees, x, y) {
    this.c.translate(x, y);
    this.c.rotate(radians(degrees));
    this.c.translate(-x, -y);
  }

  // what a layer clears and lays, not the whole canvas (a theme outlining every key's words laid the canvas once per key)
  textArea(op, x, y, stroke, blur) {
    const c = this.c;
    c.save();
    c.font = cssFont(op.weight, op.size, this.assets.family(op.font));
    const m = c.measureText(op.text);
    c.restore();
    // marks stacked past the generous ascent or descent (Thai, Vietnamese, some emoji fonts)
    const ascent = Math.max(op.size * 1.25, m.actualBoundingBoxAscent || 0);
    const descent = Math.max(op.size * 0.5, m.actualBoundingBoxDescent || 0);
    const width = (m.width + op.letterSpacing * op.size * op.text.length) * op.scaleX;
    const pad = stroke + blur * 3;
    const lean = op.size * 0.25;
    return this.area([x - pad - lean, y - ascent - pad, x + width + pad + lean, y + descent + pad]);
  }

  glyphs(op, x, y, stroke) {
    const c = this.c;
    const spacing = op.letterSpacing * op.size;
    c.save();
    c.font = cssFont(op.weight, op.size, this.assets.family(op.font));
    if (this.spaces) c.letterSpacing = spacing + 'px';
    c.textAlign = 'left';
    c.textBaseline = 'alphabetic';
    // Paint spaces letters half before each, a canvas all after
    c.translate(x + spacing * op.scaleX / 2, y);
    if (op.scaleX !== 1) c.scale(op.scaleX, 1);
    if (stroke) {
      c.lineWidth = 2 * stroke.width;
      c.lineJoin = 'round';
    }
    const set = (text, at) => {
      if (stroke) c.strokeText(text, at, 0);
      c.fillText(text, at, 0);
    };
    if (this.spaces || spacing === 0) {
      set(op.text, 0);
    } else {
      let at = 0;
      for (const letter of op.text) {
        set(letter, at);
        at += c.measureText(letter).width + spacing;
      }
    }
    c.restore();
  }

  // not decoded (yet): the words and icon it hides, as the app draws them until its own decode is in
  sticker(op) {
    const c = this.c;
    const image = this.assets.image(op.file);
    if (!image) return this.draw(op.standIn);
    if (op.alpha <= 0) return;
    const at = fitted(image.width, image.height, op.box);
    c.save();
    c.globalAlpha = Math.min(op.alpha, 1);
    c.drawImage(image.image, at[0], at[1], widthOf(at), heightOf(at));
    c.restore();
  }

  raster(op, image) {
    const at = fitted(image.width, image.height, op.box);
    const cx = (op.box[0] + op.box[2]) / 2;
    const cy = (op.box[1] + op.box[3]) / 2;
    const turned = op.rotation !== 0;
    const draw = () => {
      if (turned) this.turn(op.rotation, cx, cy);
      if (!op.tintMask) this.c.globalAlpha = alphaOf(op.tint) / 255;
      this.c.drawImage(image.image, at[0], at[1], widthOf(at), heightOf(at));
    };
    if (!op.tintMask) {
      this.c.save();
      draw();
      this.c.restore();
      return;
    }
    // its alpha alone, in the tint: drawn on a layer, the colour laid over it source-in, the layer laid at the tint's alpha
    const r = Math.sqrt(widthOf(at) ** 2 + heightOf(at) ** 2) / 2;
    this.laid(this.area(turned ? [cx - r, cy - r, cx + r, cy + r] : at), op.tint, 0, () => {
      draw();
      this.c.globalCompositeOperation = 'source-in';
      this.c.fillRect(at[0], at[1], widthOf(at), heightOf(at));
      this.c.globalCompositeOperation = 'source-over';
    });
  }

  icon(op) {
    const c = this.c;
    const icon = this.assets.icon(op.name);
    if (!icon || alphaOf(op.tint) === 0) return;
    // a raster icon not decoded yet has the app's of its name here, drawn as its own is
    if (icon.image) return this.raster(op, icon);
    const [left, top, right, bottom] = op.box.map(Math.round);
    const w = right - left;
    const h = bottom - top;
    c.save();
    c.translate(left, top);
    if (op.rotation !== 0) this.turn(op.rotation, w / 2, h / 2);
    if (icon.vx == null) {
      // the app's own icons stretch to the box as VectorDrawable bounds do
      c.scale(w / icon.vw, h / icon.vh);
    } else {
      // a theme's SVG scaled uniformly and centred, as the app's PackIconDrawable fits it
      const k = Math.min(w / icon.vw, h / icon.vh);
      c.translate((w - icon.vw * k) / 2 - icon.vx * k, (h - icon.vh * k) / 2 - icon.vy * k);
      c.scale(k, k);
    }
    const tint = css(op.tint);
    for (const p of icon.paths) {
      c.save();
      if (p.transform) this.transform(p.transform);
      if (p.alpha != null) c.globalAlpha = p.alpha;
      const path = new Path2D(p.d);
      if (p.stroke != null) {
        c.strokeStyle = tint;
        c.lineWidth = p.stroke;
        // an earlier op may have left other stroke settings
        c.lineCap = 'butt';
        c.lineJoin = 'miter';
        c.miterLimit = MITER_LIMIT;
        c.stroke(path);
      } else {
        c.fillStyle = p.fill == null ? tint : css(Math.round(alphaOf(p.fill) * alphaOf(op.tint) / 255) << 24 | p.fill & 0xffffff);
        c.fill(path, p.rule || 'nonzero');
      }
      c.restore();
    }
    c.restore();
  }

  transform(t) {
    for (const [, name, args] of t.matchAll(/(translate|rotate|scale)\(([^)]*)\)/g)) {
      const v = args.trim().split(/[\s,]+/).map(Number);
      if (name === 'translate') this.c.translate(v[0], v.length > 1 ? v[1] : 0);
      else if (name === 'rotate') this.c.rotate(radians(v[0]));
      else this.c.scale(v[0], v.length > 1 ? v[1] : v[0]);
    }
  }

  trace(shape) {
    const c = this.c;
    c.beginPath();
    if (shape.path) {
      for (const [kind, x, y] of shape.path) {
        if (kind === 'M') c.moveTo(x, y);
        else if (kind === 'L') c.lineTo(x, y);
        else c.closePath();
      }
    } else if (shape.radii.every((r) => r <= 0)) {
      c.rect(shape.rect[0], shape.rect[1], widthOf(shape.rect), heightOf(shape.rect));
    } else {
      this.roundRect(shape.rect, shape.radii);
    }
  }

  // radii too large for a side all scaled down alike, as Skia does
  roundRect(b, radii) {
    const c = this.c;
    const w = widthOf(b);
    const h = heightOf(b);
    const shares = [w / (radii[0] + radii[1]), w / (radii[2] + radii[3]), h / (radii[0] + radii[3]), h / (radii[1] + radii[2])];
    const k = Math.min(1, ...shares.filter((x) => Number.isFinite(x) && x > 0));
    const [tl, tr, br, bl] = radii.map((r) => Math.max(0, r) * k);
    const q = Math.PI / 2;
    c.moveTo(b[0] + tl, b[1]);
    c.lineTo(b[2] - tr, b[1]);
    if (tr > 0) c.arc(b[2] - tr, b[1] + tr, tr, -q, 0);
    c.lineTo(b[2], b[3] - br);
    if (br > 0) c.arc(b[2] - br, b[3] - br, br, 0, q);
    c.lineTo(b[0] + bl, b[3]);
    if (bl > 0) c.arc(b[0] + bl, b[3] - bl, bl, q, Math.PI);
    c.lineTo(b[0], b[1] + tl);
    if (tl > 0) c.arc(b[0] + tl, b[1] + tl, tl, Math.PI, Math.PI * 3 / 2);
    c.closePath();
  }
}
