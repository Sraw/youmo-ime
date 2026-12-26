// How a key's bubble, its long press's keys and its menu come and go, as Android's PopupMoves plays the board's
// `popup_motion`: the popups' own canvas drawn again each frame while one of them moves, nothing while none does.
import { displaySync } from '@kit.ArkGraphics2D';
import { PopupMove, PopupMoves } from 'libyoumo_ohos.so';
import { onCurve } from './KeyPressMotion';

/** One popup's motion, about [x], [y] (px over the bar's top): the middle of the key pressed. */
export class PopMotion {
  private readonly moves: PopupMoves;
  readonly x: number;
  readonly y: number;
  private readonly cameAt: number;
  private leftAt: number | undefined = undefined;
  // where it was as it left, still coming or not: it fades there
  private leftFrom: number[] = [1, 0, 1];

  constructor(moves: PopupMoves, x: number, y: number, now: number) {
    this.moves = moves;
    this.x = x;
    this.y = y;
    this.cameAt = now;
  }

  /** Whether it fades from [now]; false: gone at once. */
  leaves(now: number): boolean {
    this.leftFrom = this.at(now);
    this.leftAt = now;
    return this.runs(now);
  }

  runs(now: number): boolean {
    const m = this.move();
    return m !== undefined && now - this.start() < m.ms;
  }

  /** Its scale, how far below its place (dp) and its alpha at [now]. */
  at(now: number): number[] {
    const m = this.move();
    if (m === undefined || !this.runs(now)) {
      return this.leftAt === undefined ? [1, 0, 1] : [1, 0, 0];
    }
    const f = onCurve(m.curve, (now - this.start()) / m.ms);
    return this.leftAt === undefined ? [m.scale + (1 - m.scale) * f, m.riseDp * (1 - f), f] :
      [this.leftFrom[0], this.leftFrom[1], this.leftFrom[2] * (1 - f)];
  }

  private move(): PopupMove | undefined {
    return this.leftAt === undefined ? this.moves.coming : this.moves.going;
  }

  private start(): number {
    return this.leftAt ?? this.cameAt;
  }
}

/** The frames while a popup moves. */
export class PopFrames {
  private sync: displaySync.DisplaySync | undefined = undefined;
  // none in a unit test: no display there
  private readonly framed: boolean;

  constructor(framed: boolean = true) {
    this.framed = framed;
  }

  /** [frame] each frame till it answers that none moves any more. */
  run(frame: () => boolean): void {
    if (!this.framed || this.sync !== undefined) {
      return;
    }
    const s = displaySync.create();
    s.on('frame', () => {
      if (!frame()) {
        this.stop();
      }
    });
    s.start();
    this.sync = s;
  }

  stop(): void {
    if (this.sync !== undefined) {
      this.sync.stop();
      this.sync.off('frame');
      this.sync = undefined;
    }
  }
}
