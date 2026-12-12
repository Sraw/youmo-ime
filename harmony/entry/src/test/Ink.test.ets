import { describe, it, expect } from '@ohos/hypium';
import type { Engine, Handwriting, InkTurn } from 'libyoumo_ohos.so';
import { Ink } from '../main/ets/ime/Ink';
import { InkSwitch, WrittenFor } from '../main/ets/ime/InkRules';
import type { Timers } from '../main/ets/ime/Touches';

class Clock implements Timers {
  now: number = 0;
  private made: number = 0;
  private readonly due: Map<number, [number, () => void]> = new Map();

  later(f: () => void, ms: number): number {
    this.due.set(++this.made, [this.now + ms, f]);
    return this.made;
  }

  stop(id: number): void {
    this.due.delete(id);
  }

  to(now: number): void {
    for (;;) {
      const next = Array.from(this.due.entries()).filter((d) => d[1][0] <= now).sort((a, b) => a[1][0] - b[1][0])[0];
      if (next === undefined) {
        break;
      }
      this.due.delete(next[0]);
      this.now = Math.max(this.now, next[1][0]);
      next[1][1]();
    }
    this.now = now;
  }
}

// the Rust pad's answers as a test says them
class Pad {
  turns: InkTurn[] = [];
  free: boolean = true;
  takes: string[] = [];
  asked: string[] = [];
  wake: number = -1;

  setPause(): void {}
  down(): void {}
  moved(): void {}
  up(now: number): void {
    this.wake = now + 700;
  }
  cancel(): void {}
  wakeAt(): number {
    return this.wake;
  }
  tick(): number[][] | null {
    this.wake = -1;
    return [[1, 2]];
  }
  written(): boolean {
    return true;
  }
  finished: number[][] = [];
  asks: number = 0;
  ended: number[][] | null = null;
  heard: string[] = [];
  strokes(): number[][] {
    this.asks++;
    return this.finished.map((s: number[]) => s.slice());
  }
  busy(): boolean {
    return this.finished.length > 0;
  }
  engine(engine: Object | null): void {
    this.heard.push(engine === null ? 'none' : 'engine');
  }
  followed(): number[][] | null {
    return this.ended;
  }
  wipe(): void {
    this.finished = [];
  }
  restart(): void {
    this.finished = [];
  }
  close(): void {}
  press(_engine: Object | null, key: number): boolean {
    this.asked.push(`${key}`);
    return this.free;
  }
  took(_engine: Object | null, action: string): boolean {
    return this.takes.includes(action);
  }
  turn(): InkTurn | null {
    return this.turns.shift() ?? null;
  }
}

class Made {
  readonly pad: Pad = new Pad();
  readonly clock: Clock = new Clock();
  readonly did: string[] = [];
  notice: () => void = () => {};
  engine: Engine | undefined = undefined;
  readonly ink: Ink;

  constructor() {
    this.ink = new Ink((notice: () => void) => {
      this.notice = notice;
      return this.pad as Object as Handwriting;
    }, this.clock, {
      engine: () => this.engine,
      now: () => this.clock.now,
      pauseMs: () => 700,
      deliver: () => {
        this.did.push('reading');
      },
      unloadable: () => {
        this.did.push('unloadable');
      }
    });
  }

  key(name: string, action: string = 'engine'): void {
    this.ink.key(action, () => {
      this.did.push(name);
    });
  }
}

export default function inkTest() {
  describe('Ink', () => {
    it('a_key_of_one_who_never_writes_asks_nothing', 0, () => {
      const m = new Made();
      m.key('a');
      expect(m.did.join(' ')).assertEqual('a');
      expect(m.pad.asked.length).assertEqual(0);
    });

    it('keys_held_by_a_reading_follow_it_and_one_that_throws_stops_none', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.pad.free = false;
      m.key('a');
      m.ink.key('engine', () => {
        throw new Error('the engine failed');
      });
      m.key('c');
      expect(m.did.join(' ')).assertEqual('');
      m.pad.turns = [{ kind: 'reading', key: 0 }, { kind: 'key', key: 1 }, { kind: 'key', key: 2 }, { kind: 'key', key: 3 }];
      m.notice();
      expect(m.did.join(' ')).assertEqual('reading a c');
    });

    it('a_key_held_for_the_last_field_never_comes', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.pad.free = false;
      m.key('a');
      m.ink.restart();
      m.pad.turns = [{ kind: 'key', key: 1 }];
      m.notice();
      expect(m.did.length).assertEqual(0);
    });

    it('backspace_that_takes_a_stroke_back_does_nothing_else', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.pad.takes = ['backspace'];
      m.key('⌫', 'backspace');
      m.key('a');
      expect(m.did.join(' ')).assertEqual('a');
    });

    it('the_pause_ends_a_character_whose_ink_fades', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.ink.up();
      const alphas = (): number[] => {
        const a: number[] = [];
        m.ink.shown((strokes: number[][], alpha: number) => {
          if (strokes.length > 0) {
            a.push(alpha);
          }
        });
        return a;
      };
      m.clock.to(699);
      expect(alphas().length).assertEqual(0);
      m.clock.to(775);
      expect(alphas()[0]).assertEqual(0.5);
      m.clock.to(900);
      expect(alphas().length).assertEqual(0);
    });

    it('a_character_the_engine_ended_fades_and_without_an_engine_none_is_asked', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.pad.ended = [[5, 6]];
      let faded = 0;
      const count = (): number => {
        faded = 0;
        m.ink.shown((strokes: number[][], alpha: number) => {
          faded += alpha < 1 || strokes[0]?.[0] === 5 ? strokes.length : 0;
        });
        return faded;
      };
      m.ink.followed();
      expect(count()).assertEqual(0);
      m.engine = new Object() as Engine;
      m.ink.followed();
      expect(count()).assertEqual(1);
      m.ink.wipe();
      expect(count()).assertEqual(0);
    });

    it('a_notice_within_a_step_does_not_begin_the_next_step_within_it', 0, () => {
      const m = new Made();
      m.ink.down(1, 1);
      m.pad.free = false;
      m.ink.key('engine', () => {
        m.did.push('in');
        m.notice();
        m.did.push('out');
      });
      m.key('b');
      m.pad.turns = [{ kind: 'key', key: 1 }, { kind: 'key', key: 2 }, { kind: 'unloadable', key: 0 }];
      m.notice();
      expect(m.did.join(' ')).assertEqual('in out b unloadable');
    });

    it('a_stroke_begun_within_the_pause_and_heard_after_it_is_the_same_characters', 0, () => {
      const m = new Made();
      const ended = (): boolean => m.pad.wake < 0;
      const again = (): void => {
        m.ink.down(1, 1);
        m.ink.up();
      };
      again();
      // held up to 900: the timer runs first, the finger of 650 behind it
      m.clock.now = 900;
      m.clock.to(900);
      expect(ended()).assertFalse();
      m.ink.down(1, 1, 250);
      expect(ended()).assertFalse();
      m.ink.up();
      // one of after the pause is the next character's
      m.clock.now = 2000;
      m.ink.down(1, 1, 100);
      expect(ended()).assertTrue();
      // and with none behind it the pause ends all the same
      m.ink.up();
      m.clock.now = 3000;
      m.clock.to(3031);
      expect(ended()).assertFalse();
      m.clock.to(3032);
      expect(ended()).assertTrue();
    });

    it('the_pens_points_are_drawn_without_asking_the_pad_for_them_all', 0, () => {
      const m = new Made();
      m.pad.finished = [[1, 1]];
      m.ink.down(1, 1);
      let drawn = '';
      const draw = (): string => {
        m.ink.shown((strokes: number[][]) => {
          drawn = strokes.map((s: number[]) => s.join()).join(';');
        });
        return drawn;
      };
      expect(draw()).assertEqual('1,1');
      m.ink.moved([2, 3]);
      expect(draw()).assertEqual('1,1,2,3');
      expect(m.pad.asks).assertEqual(1);
      m.pad.finished = [];
      m.pad.takes = ['backspace'];
      m.key('⌫', 'backspace');
      expect(draw()).assertEqual('');
    });

    it('the_models_are_let_go_of_but_not_under_what_is_written', 0, () => {
      const m = new Made();
      const engine = new Object() as Engine;
      m.pad.finished = [[1, 1]];
      m.ink.rest(engine);
      expect(m.pad.heard.length).assertEqual(0);
      m.pad.finished = [];
      m.ink.rest(engine);
      expect(m.pad.heard.join()).assertEqual('none,engine');
    });
  });

  describe('InkSwitch', () => {
    it('a_tap_is_kept_till_it_is_stored_whatever_the_settings_say', 0, async (done: Function) => {
      let takes = false;
      const puts: boolean[] = [];
      const s = new InkSwitch((on: boolean) => {
        puts.push(on);
        return takes ? Promise.resolve() : Promise.reject(new Error('refused'));
      });
      expect(s.after(true) && puts.length === 0).assertTrue();
      s.turn(true);
      // a task later: the put and what follows it have run, however many awaits they take
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      expect(s.after(false)).assertTrue();
      takes = true;
      expect(s.after(false)).assertTrue();
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      // stored: the settings are the user's again
      expect(s.after(false)).assertFalse();
      expect(puts.join()).assertEqual('true,true,true');
      done();
    });
  });

  describe('WrittenFor', () => {
    it('what_is_written_goes_in_by_itself_only_into_its_own_text_with_nothing_selected', 0, () => {
      let field: string | null = '明天下午开会';
      const w = new WrittenFor(() => field);
      expect(w.moved()).assertFalse();
      w.began(true);
      expect(w.moved() && w.leaves()).assertTrue();
      for (const other of ['明天开会', '', '收件人', null]) {
        field = other;
        expect(w.moved()).assertFalse();
        expect(w.leaves()).assertEqual(other === null);
      }
      field = '明天下午开会';
      expect(w.moved()).assertTrue();
      w.done();
      expect(w.moved()).assertFalse();
    });

    it('an_empty_field_takes_it_as_the_keyboard_goes_and_not_as_the_cursor_moves', 0, () => {
      const w = new WrittenFor(() => '');
      w.began(true);
      expect(w.leaves()).assertTrue();
      expect(w.moved()).assertFalse();
    });

    it('the_text_is_read_once_the_field_told_the_keyboards_own_writes', 0, () => {
      let field = '大';
      let reads = 0;
      const w = new WrittenFor(() => {
        reads++;
        return field;
      });
      w.told(true);
      expect(reads).assertEqual(0);
      w.began(false);
      expect(w.moved() || !w.leaves()).assertFalse();
      field = '大人';
      w.told(true);
      w.began(true);
      expect(reads).assertEqual(1);
      expect(w.moved()).assertTrue();
      // a part picked, the rest still shown
      w.wrote();
      expect(w.moved()).assertFalse();
      w.told(true);
      expect(w.moved()).assertTrue();
    });
  });
}
