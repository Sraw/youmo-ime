// A theme's press motion, as Android's KeyboardCanvasView.pressMoves moves its pressed face: shown whole at once, only
// its scale (about the key's centre) and sink grow in over the press's time; let go, the pressed face fades out over the
// normal one and goes back over the key's `transition`. A press within that time of the last one, or one that cuts a
// change short, moves at once. Off (KeyEffects.on) with 键盘动效 off, 禁用动画 or power saving: no scale nor sink.
import { displaySync } from '@kit.ArkGraphics2D';
import { Box, KeyNode, KeyTime, PressMotion } from './scene/SceneBytes';

/** Where a key's pressed face is drawn now: scaled, sunk (px) and, `releasing`, faded to `alpha`. */
export class Moved {
  scale: number = 1;
  sink: number = 0;
  alpha: number = 1;
  releasing: boolean = false;
}

class Moving extends Moved {
  // the running change, from its start (ms) over `time`, from `scale0`/`sink0` to `scale1`/`sink1`
  time: KeyTime | undefined = undefined;
  start: number = 0;
  scale0: number = 1;
  sink0: number = 0;
  scale1: number = 1;
  sink1: number = 0;
  // pressed within the last press's fade: no change takes time, down nor up
  fast: boolean = false;
  bounds: Box = new Box(0, 0, 0, 0);
  // how far past them its faces draw
  reach: number = 0;
  // moved in the last frame: drawn once more where it came to rest
  drawn: boolean = false;
}

// Android's interpolators of these names (KeyMotionSwitch.curves): cubic Béziers from (0,0) to (1,1)
const CURVES: Map<string, number[]> = new Map([
  ['ease', [0.25, 0.1, 0.25, 1]],
  ['ease-in', [0.42, 0, 1, 1]],
  ['ease-out', [0, 0, 0.58, 1]],
  ['ease-in-out', [0.42, 0, 0.58, 1]],
]);

/** [f] (0..1 of the time) eased as [easing] says; linear for a name it lacks. */
export function eased(easing: string, f: number): number {
  return onCurve(CURVES.get(easing), f);
}

/** [f] (0..1 of the time) on the cubic Bézier of points [c]; linear without one. */
export function onCurve(c: number[] | undefined, f: number): number {
  if (c === undefined || f <= 0 || f >= 1) {
    return Math.min(1, Math.max(0, f));
  }
  const at = (a: number, b: number, t: number): number => 3 * a * (1 - t) * (1 - t) * t + 3 * b * (1 - t) * t * t + t * t * t;
  // x(t) rises with t: halved till it meets f
  let lo = 0;
  let hi = 1;
  let t = f;
  for (let i = 0; i < 24; i++) {
    t = (lo + hi) / 2;
    if (at(c[0], c[2], t) < f) {
      lo = t;
    } else {
      hi = t;
    }
  }
  return at(c[1], c[3], t);
}

export function keyOf(k: KeyNode): string {
  return `${k.id}#${k.copy}`;
}

export class KeyPressMotion {
  private readonly moving: Map<string, Moving> = new Map();
  private lastDown: number = -Infinity;
  private sync: displaySync.DisplaySync | undefined = undefined;
  /** Draws the keys again over [around] (px), each frame a change runs and once after the last. */
  redraw: (around: Box) => void = () => {
  };
  // none in a unit test: no display there
  private readonly framed: boolean;

  constructor(framed: boolean = true) {
    this.framed = framed;
  }

  /** [k] pressed ([on]) or let go at [now] (ms); [allowed]: the switch's answer. Any press counts for the next's speed.
   *  Whether it ended other keys' fades, which are then to be drawn again. */
  pressed(k: KeyNode, on: boolean, allowed: boolean, now: number): boolean {
    const motion: PressMotion | undefined = k.press;
    let m = this.moving.get(keyOf(k));
    let ended = false;
    if (on) {
      ended = this.endFades(keyOf(k), now);
      const fast = now - this.lastDown < (motion?.fade?.ms ?? 0);
      this.lastDown = now;
      if (m !== undefined) {
        m.fast = fast;
      } else if (motion !== undefined && allowed) {
        m = new Moving();
        m.fast = fast;
        this.moving.set(keyOf(k), m);
      }
    }
    if (motion === undefined || m === undefined || !allowed) {
      this.moving.delete(keyOf(k));
      return ended;
    }
    m.bounds = k.bounds;
    m.reach = k.reach();
    const interrupted = this.runs(m, now);
    m.time = undefined;
    if (on) {
      m.releasing = false;
      m.alpha = 1;
      const t = m.fast || interrupted ? undefined : motion.press;
      this.change(m, t, now, 1, 0, motion.scale, motion.sink);
    } else {
      const t = m.fast ? undefined : motion.fade;
      m.releasing = t !== undefined && t.ms > 0;
      this.change(m, t, now, m.scale, m.sink, 1, 0);
    }
    this.run();
    return ended;
  }

  /** [k]'s pressed face where it is at [now], none where it has no motion (or the switch is off). */
  at(k: KeyNode, now: number): Moved | undefined {
    // kept across a new scene while the key is held, as Android's crossFade; none for a theme without it
    const m = k.press === undefined ? undefined : this.moving.get(keyOf(k));
    if (m !== undefined) {
      this.runs(m, now);
    }
    return m;
  }

  /** None moves any more (another scene, hidden). */
  clear(): void {
    this.moving.clear();
    this.stop();
  }

  private change(m: Moving, t: KeyTime | undefined, now: number, s0: number, k0: number, s1: number, k1: number): void {
    m.scale0 = s0;
    m.sink0 = k0;
    m.scale1 = s1;
    m.sink1 = k1;
    if (t === undefined || t.ms <= 0) {
      this.done(m);
      return;
    }
    m.time = t;
    m.start = now;
    m.scale = s0;
    m.sink = k0;
  }

  // [m] moved to [now]: whether a change still runs
  private runs(m: Moving, now: number): boolean {
    const t = m.time;
    if (t === undefined) {
      return false;
    }
    const f = (now - m.start) / t.ms;
    if (f >= 1) {
      this.done(m);
      return false;
    }
    const v = eased(t.easing, f);
    m.scale = m.scale0 + (m.scale1 - m.scale0) * v;
    m.sink = m.sink0 + (m.sink1 - m.sink0) * v;
    if (m.releasing) {
      m.alpha = 1 - v;
    }
    return true;
  }

  private done(m: Moving): void {
    m.time = undefined;
    m.scale = m.scale1;
    m.sink = m.sink1;
    m.releasing = false;
    m.alpha = 1;
  }

  // a new press ends the other keys' fades at once, as Android's endFades
  private endFades(pressed: string, now: number): boolean {
    let ended = false;
    this.moving.forEach((m: Moving, key: string) => {
      if (key !== pressed && m.releasing) {
        this.runs(m, now);
        this.done(m);
        ended = true;
      }
    });
    return ended;
  }

  private run(): void {
    if (!this.framed || this.sync !== undefined || !Array.from(this.moving.values()).some((m: Moving) => m.time !== undefined)) {
      return;
    }
    const s = displaySync.create();
    s.on('frame', () => this.frame());
    s.start();
    this.sync = s;
  }

  /** One frame: what moves is drawn again by [redraw]. */
  frame(): void {
    const now = Date.now();
    let left = Infinity;
    let top = Infinity;
    let right = -Infinity;
    let bottom = -Infinity;
    let any = false;
    let around = false;
    this.moving.forEach((m: Moving) => {
      if (m.time === undefined && !m.drawn) {
        return;
      }
      around = true;
      // its face at the most it grows and sinks, both ways
      const grow = Math.max(1, m.scale0, m.scale1);
      const b = m.bounds;
      const dx = b.width * (grow - 1) / 2 + m.reach * grow;
      const dy = b.height * (grow - 1) / 2 + m.reach * grow + Math.max(Math.abs(m.sink0), Math.abs(m.sink1));
      left = Math.min(left, b.left - dx);
      top = Math.min(top, b.top - dy);
      right = Math.max(right, b.right + dx);
      bottom = Math.max(bottom, b.bottom + dy);
      m.drawn = this.runs(m, now);
      any = any || m.drawn;
    });
    if (around) {
      this.redraw(new Box(left, top, right, bottom));
    }
    if (!any) {
      this.stop();
    }
  }

  private stop(): void {
    if (this.sync !== undefined) {
      this.sync.stop();
      this.sync.off('frame');
      this.sync = undefined;
    }
  }
}

export const KEY_MOTION: KeyPressMotion = new KeyPressMotion();
