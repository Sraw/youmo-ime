// A talk the user or the system ended, till it is over: its own answers come through its thread, which may be far behind
// or hang in a model's call.
import { Clock } from './Touches';

// the tail is over by then, as long as the talk itself waits for its reads (youmo-voice's GIVE_UP_MS)
export const MIC_MS = 1000;

export class VoiceStopped {
  // -1 for none
  private timer: number = -1;

  /** [closes]: the microphone, [MIC_MS] from now whatever the talk is at; then looked at as often whether it [hung], and
   *  [givesUp] once. */
  began(closes: () => void, hung: () => boolean, givesUp: () => void): void {
    this.over();
    this.timer = Clock.later(() => {
      closes();
      this.watch(hung, givesUp);
    }, MIC_MS);
  }

  private watch(hung: () => boolean, givesUp: () => void): void {
    this.timer = Clock.later(() => {
      this.timer = -1;
      if (hung()) {
        givesUp();
      } else {
        this.watch(hung, givesUp);
      }
    }, MIC_MS);
  }

  over(): void {
    Clock.stop(this.timer);
    this.timer = -1;
  }
}
