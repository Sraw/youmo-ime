// A talk the user or the system ended, till it is over: its own answers come through its thread, which may be far behind
// or hang in a model's call.
import { Clock } from './Touches';

// the tail is over by then, as long as the talk itself waits for its reads (youmo-voice's GIVE_UP_MS)
export const MIC_MS = 1000;

// looks without the thread getting on: 15 s of them, as the run's own give-up. Looks, so that a process stopped a while is
// not taken for a talk that hangs
export const HUNG_LOOKS = 15;

export class VoiceStopped {
  // -1 for none
  private timer: number = -1;

  /** [closes]: the microphone, [MIC_MS] from now whatever the talk is at. [beats]: how far its thread got, looked at as
   *  often; [givesUp] once, where [HUNG_LOOKS] in a row found it no further. */
  began(closes: () => void, beats: () => number, givesUp: () => void): void {
    this.over();
    let last = beats();
    let still = 0;
    const look = (): void => {
      this.timer = -1;
      const now = beats();
      still = now === last ? still + 1 : 0;
      last = now;
      if (still >= HUNG_LOOKS) {
        givesUp();
      } else {
        this.timer = Clock.later(look, MIC_MS);
      }
    };
    this.timer = Clock.later(() => {
      closes();
      look();
    }, MIC_MS);
  }

  over(): void {
    Clock.stop(this.timer);
    this.timer = -1;
  }
}
