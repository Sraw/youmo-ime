// A theme's images and fonts from its directory for the painter, decoded or registered once and kept.
import { display, LengthMetricsUnit } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { image } from '@kit.ImageKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ScenePicture, seeThroughDarken, SvgPath, svgIcon } from 'libyoumo_ohos.so';
import { FAMILY, IconData, IconPath, PaintAssets, Picture } from './ScenePainter';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const FULL = 100;
const KEPT_MOST = 128;
// the keys', the bar's over a side area too, and the side area's
const SIZES_MOST = 3;
// longer than between two sizes of a floating keyboard being dragged
const ORIGINAL_KEPT_MS = 3000;

export class ThemeFiles implements PaintAssets {
  private readonly pictures: Map<string, Picture | null> = new Map();
  private readonly families: Map<string, string> = new Map();
  private readonly outlines: Map<string, IconData | null> = new Map();
  private shown: ScenePicture | null = null;
  // the picture moves behind the canvas
  private over: boolean = false;
  // the picture made, by size, the last asked for last, then by blur and brightness
  private readonly made: Map<string, Map<string, ImageBitmap>> = new Map();
  private rests: number = -1;
  // whose originals go as it runs out
  private readonly resting: Set<string> = new Set();
  // the painter's own (keep), closed with the decoded images they were made from
  private kept: Map<string, ImageBitmap> = new Map();
  private readonly icons: Record<string, string>;
  // a family once registered keeps its file: another theme's font of the same name is another family
  private static count: number = 0;

  // fonts, icons: the theme's by name, each a file; register: the UI's, which a canvas's font then names
  constructor(fonts: Record<string, string>, icons: Record<string, string>,
    register: (family: string, file: string) => void) {
    this.icons = icons;
    const id = ThemeFiles.count++;
    Object.keys(fonts).forEach((name: string) => {
      const family = `youmo-theme-${id}-${name}`;
      try {
        register(family, fonts[name]);
        this.families.set(name, family);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme font %{public}s: %{public}s', name, (e as Error).message);
      }
    });
  }

  family(font: string): string {
    return this.families.get(font) ?? FAMILY;
  }

  icon(name: string): Picture | undefined {
    const file: string | undefined = this.icons[name];
    return file === undefined ? undefined : this.image(file);
  }

  outline(name: string): IconData | undefined {
    const file: string | undefined = this.icons[name];
    if (file === undefined || !file.toLowerCase().endsWith('.svg')) {
      return undefined;
    }
    let o = this.outlines.get(file);
    if (o === undefined) {
      o = null;
      try {
        const svg = svgIcon(fileIo.readTextSync(file));
        if (svg === null) {
          hilog.warn(DOMAIN, TAG, 'theme icon %{public}s: not an icon a theme may give; the app\'s drawn', file);
        } else {
          const paths = svg.paths.map((p: SvgPath): IconPath => ({ d: p.d, fill: p.fill, rule: p.rule, alpha: p.alpha }));
          o = { vw: svg.vw, vh: svg.vh, vx: svg.vx, vy: svg.vy, paths: paths };
        }
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme icon %{public}s: %{public}s', file, (e as Error).message);
      }
      this.outlines.set(file, o);
    }
    return o === null ? undefined : o;
  }

  // the theme's picture for light or dark, read anew with the theme
  show(picture: ScenePicture | null): void {
    this.shown = picture;
    this.forget();
  }

  /** Whether the picture is now moving behind: what shows it only darkens it, no frame blurred. */
  seeThrough(on: boolean): void {
    this.over = on;
    this.forget();
  }

  keep(key: string, make: () => ImageBitmap): ImageBitmap {
    let b = this.kept.get(key);
    if (b === undefined) {
      // sizes go by as a floating keyboard is resized: not kept for ever
      if (this.kept.size >= KEPT_MOST) {
        this.dropKept();
      }
      b = make();
      this.kept.set(key, b);
    }
    return b;
  }

  private dropKept(): void {
    this.kept.forEach((b: ImageBitmap) => b.close());
    this.kept.clear();
  }

  private forget(): void {
    this.made.forEach((_: Map<string, ImageBitmap>, at: string) => this.forgetSize(at));
  }

  private forgetSize(at: string): void {
    this.made.get(at)?.forEach((b: ImageBitmap) => b.close());
    this.made.delete(at);
  }

  private madeAt(at: string): Map<string, ImageBitmap> {
    const made = this.made.get(at) ?? new Map<string, ImageBitmap>();
    this.made.delete(at);
    this.made.set(at, made);
    if (this.made.size > SIZES_MOST) {
      this.forgetSize(this.made.keys().next().value as string);
    }
    return made;
  }

  // the decoded images let go of at once, not at the next collection: a theme's may be tens of megabytes; read again
  // where asked for again
  release(): void {
    clearTimeout(this.rests);
    this.resting.clear();
    this.forget();
    this.dropKept();
    this.pictures.forEach((p: Picture | null) => p?.image.release());
    this.pictures.clear();
  }

  // as the theme maker's pictureOf: the cut scaled to cover, centred; blurred with its edges carried out; then darkened
  picture(blurDp: number | undefined, brightness: number | undefined, width: number, height: number,
    density: number): ImageBitmap | undefined {
    const p = this.shown;
    const file = p === null ? undefined : (width > height ? p.landscape ?? p.portrait : p.portrait ?? p.landscape);
    if (p === null || file === undefined || width <= 0 || height <= 0) {
      return undefined;
    }
    const madeHere = this.madeAt(`${width}x${height}@${density}`);
    const b = blurDp ?? p.blurDp;
    const l = brightness ?? p.brightness;
    const key = `${b}/${l}`;
    const kept = madeHere.get(key);
    if (kept !== undefined) {
      return kept;
    }
    if (this.over) {
      const shade = new OffscreenCanvasRenderingContext2D(1 / density, 1 / density, new RenderingContextSettings(true),
        LengthMetricsUnit.PX);
      shade.fillStyle = `rgba(0,0,0,${seeThroughDarken(p.brightness, l) / FULL})`;
      shade.fillRect(0, 0, 1, 1);
      const dark = shade.transferToImageBitmap();
      madeHere.set(key, dark);
      return dark;
    }
    const cut = this.image(file);
    if (cut === undefined) {
      return undefined;
    }
    this.restOriginal(file);
    // its size is in vp whatever unit it draws in
    const g = new OffscreenCanvasRenderingContext2D(width / density, height / density, new RenderingContextSettings(true),
      LengthMetricsUnit.PX);
    const px = b * density;
    // past the edges by three blurs, so the blur does not fade them in
    const m = px > 0 ? Math.ceil(px * 3) : 0;
    const s = Math.max((width + 2 * m) / cut.width, (height + 2 * m) / cut.height);
    const dw = cut.width * s;
    const dh = cut.height * s;
    if (m > 0) {
      g.filter = `blur(${px}px)`;
    }
    g.drawImage(cut.image, (width - dw) / 2, (height - dh) / 2, dw, dh);
    g.filter = 'none';
    if (l < FULL) {
      g.fillStyle = `rgba(0,0,0,${1 - l / FULL})`;
      g.fillRect(0, 0, width, height);
    }
    const made = g.transferToImageBitmap();
    madeHere.set(key, made);
    return made;
  }

  // tens of megabytes, asked for again only at another size, blur or brightness
  private restOriginal(file: string): void {
    this.resting.add(file);
    clearTimeout(this.rests);
    this.rests = setTimeout(() => {
      this.resting.forEach((of: string) => {
        const p = this.pictures.get(of);
        if (p !== undefined && p !== null) {
          p.image.release();
          this.pictures.delete(of);
        }
      });
      this.resting.clear();
    }, ORIGINAL_KEPT_MS);
  }

  image(file: string): Picture | undefined {
    let p = this.pictures.get(file);
    if (p === undefined) {
      p = null;
      let source: image.ImageSource | undefined = undefined;
      try {
        source = image.createImageSource(file);
        // ThemeAssets' inSampleSize: what covers the keyboard needs no more than the screen's longest side
        const size = source.getImageInfoSync(0).size;
        const screen = display.getDefaultDisplaySync();
        const k = Math.min(1, Math.max(screen.width, screen.height) / Math.max(size.width, size.height, 1));
        const map = k < 1 ? source.createPixelMapSync({
          desiredSize: { width: Math.max(1, Math.round(size.width * k)), height: Math.max(1, Math.round(size.height * k)) }
        }) : source.createPixelMapSync();
        const got = map.getImageInfoSync().size;
        p = { image: map, width: got.width, height: got.height, shrunk: k };
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme image %{public}s: %{public}s', file, (e as Error).message);
      } finally {
        source?.release();
      }
      this.pictures.set(file, p);
    }
    return p === null ? undefined : p;
  }
}
