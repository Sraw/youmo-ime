// A field's attributes changed during a talk: they are told ahead of another field's start too, so till that is ruled
// out nothing of the talk is taken off the field.
import { Clock } from './Touches';

// another field's start comes right after its attributes
export const CHANGED_MS = 300;

export class VoiceWait {
  // -1 for none
  private timer: number = -1;

  /** The field [started], else its attributes were told: [same] the talk's. 'back': the talk's again after a change;
   *  'left': another one; '': nothing to do now, and [stays] once no other field started: it is this one that changed. */
  told(same: boolean, started: boolean, stays: () => void): string {
    if (same) {
      return this.over() ? 'back' : '';
    }
    if (started) {
      this.over();
      return 'left';
    }
    if (this.timer < 0) {
      this.timer = Clock.later(() => {
        this.timer = -1;
        stays();
      }, CHANGED_MS);
    }
    return '';
  }

  /** The talk or its field ends first: whether it waited, the field being the one that changed. */
  over(): boolean {
    const waited = this.timer >= 0;
    Clock.stop(this.timer);
    this.timer = -1;
    return waited;
  }
}
