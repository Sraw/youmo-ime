// A voice talk whose thread does as the case says: what it says goes on through Voice.ets as a real one's.
import { Voice, VoiceTurn } from 'libyoumo_ohos.so';
import { VOICE } from '../../../main/ets/ime/Voice';

export function turn(kind: string, text: string, composing: string = ''): VoiceTurn {
  return { kind: kind, text: text, composing: composing, level: 0 };
}

export class FakeTalk extends Voice {
  on: boolean = true;
  // its thread gets on
  runs: boolean = false;
  /** What it answers as its field is left. */
  leaves: VoiceTurn[] = [];
  /** What it was told of: the presses, the leaving, each field (the talk's own or not). */
  readonly told: string[] = [];
  private beat: number = 0;
  private said: VoiceTurn[] = [];

  constructor() {
    super(new ArrayBuffer(0), () => {});
  }

  says(turns: VoiceTurn[]): void {
    this.said = turns;
    VOICE.turns();
  }

  turn(): VoiceTurn[] {
    const said = this.said;
    this.said = [];
    return this.over(said);
  }

  private over(said: VoiceTurn[]): VoiceTurn[] {
    this.on = this.on && !said.some((t: VoiceTurn) => t.kind === 'end' || t.kind === 'dropped');
    return said;
  }

  leave(): VoiceTurn[] {
    this.told.push('leave');
    return this.over(this.leaves);
  }

  press(press: string): void {
    this.told.push(press);
  }

  field(same: boolean): void {
    this.told.push(same ? 'its field' : 'another');
  }

  talking(): boolean {
    return this.on;
  }

  beats(): number {
    this.beat += this.runs ? 1 : 0;
    return this.beat;
  }

  cancel(): void {
    this.on = false;
  }
}
