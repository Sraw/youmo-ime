// A theme's images and fonts from its directory for the painter, decoded or registered once and kept.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { image } from '@kit.ImageKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ScenePicture, SvgPath, svgIcon } from 'libyoumo_ohos.so';
import { FAMILY, IconData, IconPath, PaintAssets, Picture } from './ScenePainter';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const FULL = 100;

export class ThemeFiles implements PaintAssets {
  private readonly pictures: Map<string, Picture | null> = new Map();
  private readonly families: Map<string, string> = new Map();
  private readonly outlines: Map<string, IconData | null> = new Map();
  private shown: ScenePicture | null = null;
  // the picture made at a size, by its blur and brightness
  private made: Map<string, ImageBitmap> = new Map();
  private madeAt: string = '';
  private readonly icons: Record<string, string>;

  // fonts, icons: the theme's by name, each a file; register: the UI's, which a canvas's font then names
  constructor(fonts: Record<string, string>, icons: Record<string, string>,
    register: (family: string, file: string) => void) {
    this.icons = icons;
    Object.keys(fonts).forEach((name: string) => {
      const family = `youmo-theme-${name}`;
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
    this.made.clear();
  }

  // as the theme maker's pictureOf: the cut scaled to cover, centred; blurred with its edges carried out; then darkened
  picture(blurDp: number | undefined, brightness: number | undefined, width: number, height: number,
    density: number): ImageBitmap | undefined {
    const p = this.shown;
    const file = p === null ? undefined : (width > height ? p.landscape ?? p.portrait : p.portrait ?? p.landscape);
    const cut = file === undefined ? undefined : this.image(file);
    if (p === null || cut === undefined || width <= 0 || height <= 0) {
      return undefined;
    }
    const at = `${width}x${height}@${density}`;
    if (at !== this.madeAt) {
      this.made.clear();
      this.madeAt = at;
    }
    const b = blurDp ?? p.blurDp;
    const l = brightness ?? p.brightness;
    const key = `${b}/${l}`;
    const kept = this.made.get(key);
    if (kept !== undefined) {
      return kept;
    }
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
    this.made.set(key, made);
    return made;
  }

  image(file: string): Picture | undefined {
    let p = this.pictures.get(file);
    if (p === undefined) {
      p = null;
      try {
        const source = image.createImageSource(file);
        const map = source.createPixelMapSync();
        const size = map.getImageInfoSync().size;
        p = { image: map, width: size.width, height: size.height };
        source.release();
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme image %{public}s: %{public}s', file, (e as Error).message);
      }
      this.pictures.set(file, p);
    }
    return p === null ? undefined : p;
  }
}
