// A theme's animated picture (Android's AnimatedBoardDrawable), behind the keyboard, whose canvases are see-through over
// it. A frame at a time is decoded, as all of them at once would be hundreds of megabytes.
import { image } from '@kit.ImageKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { MovingFrames, movingFrames } from 'libyoumo_ohos.so';
import { DrawGuard } from '../common/DrawnTheme';
import { KEY_EFFECTS } from './KeyEffects';
import { PictureOp, Scene } from './scene/SceneBytes';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const FULL = 100;

class Reel {
  readonly frames: MovingFrames;
  running: boolean = false;
  /** Every frame was decoded once. */
  whole: boolean = false;
  private readonly source: image.ImageSource;
  private next: number = 0;
  private turns: number = 0;
  private busy: boolean = false;
  private gone: boolean = false;

  constructor(file: string, frames: MovingFrames) {
    this.source = image.createImageSource(file);
    this.frames = frames;
  }

  ended(): boolean {
    return this.frames.plays > 0 && this.turns >= this.frames.plays;
  }

  again(): void {
    if (this.ended()) {
      this.turns = 0;
    }
  }

  /** How long the frame decoded next stands, ms. */
  delay(): number {
    return this.frames.delays[this.next];
  }

  async decode(): Promise<image.PixelMap> {
    this.busy = true;
    try {
      const map = await this.source.createPixelMap({ index: this.next });
      this.next++;
      if (this.next >= this.frames.delays.length) {
        this.next = 0;
        this.turns++;
        this.whole = true;
      }
      return map;
    } finally {
      this.busy = false;
      if (this.gone) {
        this.source.release();
      }
    }
  }

  // not under a decode of its own
  drop(): void {
    this.gone = true;
    if (!this.busy) {
      this.source.release();
    }
  }
}

@ObservedV2
export class MovingPicture {
  @Trace frame: image.PixelMap | undefined = undefined;
  /** A frame is there. Apart from it: what watches this is not drawn again at each. */
  @Trace on: boolean = false;
  @Trace brightness: number = FULL;
  /** Whether the keyboard is up; nothing is decoded before. Asked at each frame, as [allowed]. */
  showing: () => boolean = () => Typing.shown.showing;
  /** Whether it may go on past its first frame. */
  allowed: () => boolean = () => KEY_EFFECTS.on(Typing.settingsNow().fx);
  guard: () => DrawGuard | undefined = () => Typing.themes.pictureGuard();
  /** Told as [on] changes. */
  changed: () => void = () => {};
  private theme: string = '';
  private reel: Reel | undefined = undefined;
  // the ground of the scene shown is the picture: a style may differ floating or turned
  private behind: boolean = false;

  /**
   * The picture of the theme by this key, played once a scene shows it; a file undefined, past the limits, not decoded or
   * one the keyboard ended decoding leaves the still one.
   */
  use(key: string, file: string | undefined, brightness: number): void {
    this.brightness = brightness;
    const theme = `${key} ${file}`;
    if (theme === this.theme) {
      return;
    }
    this.theme = theme;
    this.still();
    const frames = file === undefined || this.guard()?.stopped(theme) ? null : movingFrames(file);
    if (file !== undefined && frames !== null) {
      this.reel = new Reel(file, frames);
    }
  }

  /** The keys' scene built, as it is at each field too, its settings read: on from where it stopped, or away. */
  built(scene: Scene): void {
    this.behind = scene.base.some((op) => op instanceof PictureOp);
    if (this.behind) {
      this.resume();
    } else {
      this.show(undefined);
    }
  }

  /** The keyboard shown again: on from where it stopped, one played to its end anew. */
  shownAgain(): void {
    this.reel?.again();
    this.resume();
  }

  /** An end from here on is not the picture's doing. */
  hidden(): void {
    this.guard()?.hidden();
  }

  private resume(): void {
    const reel = this.reel;
    // the first frame stands whatever is allowed, as Android's
    if (reel !== undefined && this.behind && this.showing() && (!this.on || this.allowed() && !reel.ended())) {
      this.play(reel);
    }
  }

  /** The page gone. */
  end(): void {
    this.theme = '';
    this.still();
  }

  private still(): void {
    this.hidden();
    this.reel?.drop();
    this.reel = undefined;
    this.show(undefined);
  }

  private show(map: image.PixelMap | undefined): void {
    const before = this.frame;
    this.frame = map;
    // at once, not at the next collection: megabytes each, twenty a second
    before?.release();
    if (this.on !== (map !== undefined)) {
      this.on = map !== undefined;
      this.changed();
    }
  }

  private async play(reel: Reel): Promise<void> {
    if (reel.running) {
      return;
    }
    reel.running = true;
    try {
      do {
        const began = Date.now();
        const ms = reel.delay();
        const first = this.guard()?.begin(this.theme, false) ?? false;
        const map = await reel.decode();
        if (reel !== this.reel) {
          map.release();
          return;
        }
        if (this.behind) {
          this.show(map);
        } else {
          map.release();
        }
        await new Promise<void>((done: () => void) => {
          setTimeout(done, Math.max(1, ms - (Date.now() - began)));
        });
        if (reel === this.reel && first && reel.whole) {
          this.guard()?.drew();
        }
      } while (reel === this.reel && this.behind && this.showing() && !reel.ended() && this.allowed());
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'moving picture drawn still: %{public}s', (e as Error).message);
      if (reel === this.reel) {
        this.still();
      }
    } finally {
      reel.running = false;
      if (reel === this.reel) {
        this.hidden();
      }
    }
  }
}

export const MOVING: MovingPicture = new MovingPicture();

@ComponentV2
export struct MovingGround {
  @Local private moving: MovingPicture = MOVING;

  build() {
    Stack() {
      if (this.moving.frame !== undefined) {
        Image(this.moving.frame).width('100%').height('100%').objectFit(ImageFit.Cover)
        if (this.moving.brightness < FULL) {
          Column().width('100%').height('100%').backgroundColor(`rgba(0,0,0,${1 - this.moving.brightness / FULL})`)
        }
      }
    }
    .width('100%')
    .height('100%')
    .clip(true)
    .hitTestBehavior(HitTestMode.None)
    .accessibilityLevel('no-hide-descendants')
  }
}
