// A theme's animated picture (Android's AnimatedBoardDrawable), behind the keyboard, whose canvases are see-through over
// it. A frame at a time is decoded, as all of them at once would be hundreds of megabytes.
import { image } from '@kit.ImageKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { MovingFrames, movingFrames } from 'libyoumo_ohos.so';
import { Shown, Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const FULL = 100;

class Reel {
  readonly frames: MovingFrames;
  running: boolean = false;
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
  /** Whether it may go on; asked at each frame. */
  allowed: () => boolean = () => false;
  /** Whether the keyboard's own ground is the picture, asked with the first frame. */
  behind: () => boolean = () => true;
  /** Told as [on] changes. */
  changed: () => void = () => {};
  private theme: string = '';
  private reel: Reel | undefined = undefined;

  /** The picture of the theme by this key; a file undefined, past the limits or not decoded leaves the still one. */
  use(key: string, file: string | undefined, brightness: number): void {
    this.brightness = brightness;
    const theme = `${key}\n${file}`;
    if (theme === this.theme) {
      return;
    }
    this.theme = theme;
    this.still();
    const frames = file === undefined ? null : movingFrames(file);
    if (file !== undefined && frames !== null) {
      this.reel = new Reel(file, frames);
      this.play(this.reel);
    }
  }

  /** The keyboard shown again: on from where it stopped. */
  resume(): void {
    if (this.reel !== undefined && this.allowed()) {
      this.reel.again();
      this.play(this.reel);
    }
  }

  /** The page gone. */
  end(): void {
    this.theme = '';
    this.still();
  }

  private still(): void {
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

  // the first frame stands whatever is allowed, as Android's
  private async play(reel: Reel): Promise<void> {
    if (reel.running) {
      return;
    }
    reel.running = true;
    try {
      do {
        const began = Date.now();
        const ms = reel.delay();
        const map = await reel.decode();
        if (reel !== this.reel) {
          map.release();
          return;
        }
        if (!this.on && !this.behind()) {
          map.release();
          this.still();
          return;
        }
        this.show(map);
        await new Promise<void>((done: () => void) => {
          setTimeout(done, Math.max(1, ms - (Date.now() - began)));
        });
      } while (reel === this.reel && !reel.ended() && this.allowed());
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'moving picture drawn still: %{public}s', (e as Error).message);
      if (reel === this.reel) {
        this.still();
      }
    } finally {
      reel.running = false;
    }
  }
}

export const MOVING: MovingPicture = new MovingPicture();

@ComponentV2
export struct MovingGround {
  @Local private moving: MovingPicture = MOVING;
  @Local private shown: Shown = Typing.shown;

  @Monitor('shown.shows')
  again(): void {
    this.moving.resume();
  }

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
