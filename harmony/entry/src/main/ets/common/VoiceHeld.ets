// A talk's layer while the space is held, as Android's VoiceHoldOverlay shows it: the hold's hint and the wave while the
// finger is down; at the lift 识别中… at once (VoiceSession.finish tells the layer before the run, whose own line comes
// behind the recognizing queued on its thread), the wave stilled, and the talk's own lines after it (Fun-ASR's
// notices among them). The talk is still held (Voice.holding()) till it ends: what the layer shows goes by the finger.

export const RECOGNIZING = '识别中…';
// ffi-ohos CardStatus's lines of a talk still listening: one dequeued after the lift is stale (the run says only
// 识别中… or a notice once it stops)
const HEARING = '正在听…';
const LISTENING: string[] = ['准备中…', '加载中…', HEARING, '麦克风没有声音'];

/** What of the layer a talk's turns change (VoiceShown's). */
export interface HeldShown {
  status: string;
  level: number;
  cancelling: boolean;
}

export class VoiceHeld {
  // the finger on the space
  private down: boolean = false;
  // lifted, the talk still on: the wave no longer moves
  private lifted: boolean = false;
  // the microphone and the models are in; felt already, once a talk
  private hearing: boolean = false;
  private cued: boolean = false;

  /** A talk begins: [held] the space, else tapped. */
  began(held: boolean): void {
    this.down = held;
    this.lifted = false;
    this.hearing = false;
    this.cued = false;
  }

  /** The finger let go, the talk on to recognize what was said. */
  lift(shown: HeldShown): void {
    this.down = false;
    this.lifted = true;
    shown.status = RECOGNIZING;
    shown.cancelling = false;
    shown.level = 0;
  }

  /** The talk's status [line]: kept from the layer while the finger is down; once lifted, a listening one is stale.
   *  True: speak now, to be felt. */
  status(shown: HeldShown, line: string): boolean {
    if (!this.down && !(this.lifted && LISTENING.includes(line))) {
      shown.status = line;
    }
    this.hearing = this.hearing || line === HEARING;
    return this.cue(shown);
  }

  /** The held finger in the cancel zone or back out of it; true as [status]'s, held back while in it. */
  zone(shown: HeldShown, cancelling: boolean): boolean {
    shown.cancelling = cancelling;
    return this.cue(shown);
  }

  private cue(shown: HeldShown): boolean {
    if (this.cued || !this.hearing || this.lifted || shown.cancelling) {
      return false;
    }
    this.cued = true;
    return true;
  }

  /** The talk's wave [level]: still once lifted. */
  level(shown: HeldShown, level: number): void {
    if (!this.lifted) {
      shown.level = level;
    }
  }
}
