// A theme's key effects (Android's KeyEffects): a ripple grown from the finger, clipped to the key's face, and particles
// flying out, where the flights are the engine's (particleEnds). Pools never grow past Android's (the oldest taken); a
// frame only draws what plays, and the frames stop when nothing does. On only with 键盘动效 on, 禁用动画 off and no
// power saving, as Android's KeyMotionSwitch.
import { displaySync } from '@kit.ArkGraphics2D';
import { LengthMetricsUnit } from '@kit.ArkUI';
import { power } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { particleEnds } from 'libyoumo_ohos.so';
import { FxSettings } from '../common/FxSettings';
import { KeyFeedback } from './KeyFeedback';
import { KeyEffect, KeyNode, PathStep, Shape } from './scene/SceneBytes';
import { Picture } from './scene/ScenePainter';

const DOMAIN = 0x5970;
const TAG = 'youmo';
export const MAX_RIPPLES = 8;
export const MAX_PARTICLES = 48;
// an effect's image is drawn as an xxhdpi drawable
const PX_PER_DP = 3;

class Playing {
  image: Picture | undefined = undefined;
  start: number = 0;
  // in order (two in the same ms told apart)
  taken: number = 0;
  ms: number = 0;
  live: boolean = false;
  x: number = 0;
  y: number = 0;
  // a ripple's most scale and face; a particle's flight
  scale: number = 1;
  shape: Shape | undefined = undefined;
  dx: number = 0;
  dy: number = 0;
}

/** The pool's free one, else a new one under [most], else the oldest. */
export function taken(pool: Playing[], most: number, turn: number): Playing {
  let pick = pool.find((p: Playing) => !p.live);
  if (pick === undefined && pool.length < most) {
    pick = new Playing();
    pool.push(pick);
  }
  const p = pick ?? pool.reduce((a: Playing, b: Playing) => b.taken < a.taken ? b : a);
  p.taken = turn;
  return p;
}

export function easeOut(f: number): number {
  return 1 - (1 - f) * (1 - f);
}

export class KeyEffects {
  readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  width: number = 0;
  height: number = 0;
  density: number = 1;
  readonly ripples: Playing[] = [];
  readonly particles: Playing[] = [];
  private turns: number = 0;
  // each press's particles a flight of their own, the same for the same count
  private presses: number = 0;
  private sync: displaySync.DisplaySync | undefined = undefined;
  private touchX: number = NaN;
  private touchY: number = NaN;
  // read with each field's settings: asking the system is no call for a keystroke
  private readFrom: FxSettings | undefined = undefined;
  private allowed: boolean = false;

  /** A finger down on the keys at [x], [y] (px): a press of the key under it starts there. */
  touchedAt(x: number, y: number): void {
    this.touchX = x;
    this.touchY = y;
  }

  /** Whether effects play under [fx]. */
  on(fx: FxSettings): boolean {
    if (fx !== this.readFrom) {
      this.readFrom = fx;
      let saving = false;
      try {
        const mode = power.getPowerMode();
        saving = mode === power.DevicePowerMode.MODE_POWER_SAVE || mode === power.DevicePowerMode.MODE_EXTREME_POWER_SAVE;
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'power mode: %{public}s', (e as Error).message);
      }
      this.allowed = fx.motion && !saving;
    }
    return this.allowed && !KeyFeedback.systemStill();
  }

  /** [key] pressed: its effect, where its image is in. */
  press(key: KeyNode, image: (file: string) => Picture | undefined): void {
    const effect: KeyEffect | undefined = key.effect;
    const sprite = effect === undefined ? undefined : image(effect.file);
    // an empty image has nothing to draw, and a ripple's scale over its size would be infinite
    if (effect === undefined || sprite === undefined || Math.max(sprite.width, sprite.height) <= 0) {
      return;
    }
    const b = key.bounds;
    const at = this.touchX >= b.left && this.touchX <= b.right && this.touchY >= b.top && this.touchY <= b.bottom;
    const x = at ? this.touchX : (b.left + b.right) / 2;
    const y = at ? this.touchY : (b.top + b.bottom) / 2;
    const now = Date.now();
    if (effect.ripple) {
      const r = this.started(taken(this.ripples, MAX_RIPPLES, this.turns++), sprite, now, effect.ms, x, y);
      r.shape = key.shape;
      r.scale = effect.radius / (Math.max(sprite.width, sprite.height) / 2);
    } else {
      const ends = particleEnds(effect.count, effect.spread, this.presses);
      for (let i = 0; i < effect.count; i++) {
        const p = this.started(taken(this.particles, MAX_PARTICLES, this.turns++), sprite, now, effect.ms, x, y);
        p.dx = ends[2 * i] ?? 0;
        p.dy = ends[2 * i + 1] ?? 0;
        p.scale = this.density / PX_PER_DP;
      }
    }
    this.presses++;
    this.tick();
    this.run();
  }

  private started(p: Playing, image: Picture, now: number, ms: number, x: number, y: number): Playing {
    p.image = image;
    p.start = now;
    p.ms = ms;
    p.live = true;
    p.x = x;
    p.y = y;
    return p;
  }

  private run(): void {
    if (this.sync !== undefined) {
      return;
    }
    const s = displaySync.create();
    s.on('frame', () => this.tick());
    s.start();
    this.sync = s;
  }

  /** Nothing plays any more (hidden, another theme). */
  stop(): void {
    // a theme's images let go with it: none held here till a slot is taken again
    this.ripples.concat(this.particles).forEach((p: Playing) => {
      p.live = false;
      p.image = undefined;
    });
    this.tick();
  }

  private fraction(p: Playing, now: number): number {
    return p.ms <= 0 ? 1 : Math.min(1, Math.max(0, (now - p.start) / p.ms));
  }

  private tick(): void {
    const c = this.ctx;
    const now = Date.now();
    c.clearRect(0, 0, this.width, this.height);
    let any = false;
    for (const r of this.ripples) {
      const f = r.live ? this.fraction(r, now) : 1;
      r.live = f < 1;
      if (!r.live || r.image === undefined) {
        continue;
      }
      any = true;
      const s = r.scale * easeOut(f);
      const w = r.image.width * s;
      const h = r.image.height * s;
      c.save();
      if (r.shape !== undefined) {
        this.trace(r.shape);
        c.clip();
      }
      c.globalAlpha = 1 - f;
      c.drawImage(r.image.image, r.x - w / 2, r.y - h / 2, w, h);
      c.restore();
    }
    for (const p of this.particles) {
      const f = p.live ? this.fraction(p, now) : 1;
      p.live = f < 1;
      if (!p.live || p.image === undefined) {
        continue;
      }
      any = true;
      const e = easeOut(f);
      const w = p.image.width * p.scale;
      const h = p.image.height * p.scale;
      c.globalAlpha = 1 - f;
      c.drawImage(p.image.image, p.x + p.dx * e - w / 2, p.y + p.dy * e - h / 2, w, h);
    }
    c.globalAlpha = 1;
    if (!any && this.sync !== undefined) {
      this.sync.stop();
      this.sync.off('frame');
      this.sync = undefined;
    }
  }

  // as the faces fill it (non-zero)
  private trace(shape: Shape): void {
    const c = this.ctx;
    c.beginPath();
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
    const r = shape.radii;
    if (r === undefined) {
      c.rect(b.left, b.top, b.width, b.height);
      return;
    }
    // radii too large for a side all scaled down alike, as the painter does
    const k = [1, b.width / (r[0] + r[1]), b.width / (r[2] + r[3]), b.height / (r[0] + r[3]), b.height / (r[1] + r[2])]
      .filter((x: number) => Number.isFinite(x) && x > 0).reduce((a: number, x: number) => Math.min(a, x), 1);
    const q = r.map((x: number) => Math.max(0, x) * k);
    c.moveTo(b.left + q[0], b.top);
    c.arcTo(b.right, b.top, b.right, b.bottom, q[1]);
    c.arcTo(b.right, b.bottom, b.left, b.bottom, q[2]);
    c.arcTo(b.left, b.bottom, b.left, b.top, q[3]);
    c.arcTo(b.left, b.top, b.right, b.top, q[0]);
    c.closePath();
  }
}

export const KEY_EFFECTS: KeyEffects = new KeyEffects();

@ComponentV2
export struct KeyEffectsLayer {
  build() {
    Canvas(KEY_EFFECTS.ctx)
      .width('100%')
      .height('100%')
      .hitTestBehavior(HitTestMode.None)
      .onAreaChange((_old: Area, now: Area) => {
        const ui = this.getUIContext();
        KEY_EFFECTS.width = Math.round(ui.vp2px(now.width as number));
        KEY_EFFECTS.height = Math.round(ui.vp2px(now.height as number));
        KEY_EFFECTS.density = ui.vp2px(1);
      })
      .id('key-effects')
  }
}
