// A talk's layer while the space is held, as Android's VoiceHoldOverlay shows it: the hold's hint and the wave while the
// finger is down; at the lift 识别中… at once (VoiceSession.finish tells the layer before the run, whose own line comes
// behind the recognizing queued on its thread), the wave stilled, and the talk's own lines after it (Fun-ASR's
// notices among them).

export const RECOGNIZING = '识别中…';

export class VoiceHeld {
  // the finger on the space
  private down: boolean = false;
  // lifted, the talk still on: the wave no longer moves
  private lifted: boolean = false;

  /** A talk begins: [held] the space, else tapped. */
  began(held: boolean): void {
    this.down = held;
    this.lifted = false;
  }

  /** The finger let go, the talk on to recognize what was said: the status line now. */
  lift(): string {
    this.down = false;
    this.lifted = true;
    return RECOGNIZING;
  }

  /** The status line for the talk's [line]; none: the hold's hint stays. */
  status(line: string): string | undefined {
    return this.down ? undefined : line;
  }

  /** The wave's level for the talk's [level]; none: it stays still. */
  level(level: number): number | undefined {
    return this.lifted ? undefined : level;
  }
}
