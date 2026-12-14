import { describe, expect, it } from '@ohos/hypium';
import { keyClockAt, KeyTouches, TouchAct, TouchKey, TouchLive } from 'libyoumo_ohos.so';
import { Clock, KeyClock, KeyFingers, TouchDoors } from '../../../main/ets/ime/Touches';
import { afterCase, harnessCase, present } from './Strict';
import { VirtualClock } from './VirtualClock';
import { KeyboardHarness } from './KeyboardHarness';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';

const LONG_MS = 300;
// a case inside a case, not one harness.sh expects (it finds cases by a harnessCase('…') literal)
const INNER = ['HarnessSelf', 'inner'].join('/');

class Pad {
  readonly id: string;
  readonly box: number[];

  constructor(id: string, box: number[]) {
    this.id = id;
    this.box = box;
  }
}

function keyOf(p: Pad, long: boolean): TouchKey {
  return {
    def: `${p.id} send=${p.id}`, hit: p.box, cell: p.box, kind: '', shortcut: undefined, first: false, long: long,
    picks: false, doubleTap: false, bubble: false, letters: '', writes: false, disabled: false
  };
}

// the real Rust touch rules on the virtual clock: a press told to the key its centre lands in, a hold by time alone
class Board {
  readonly clock: VirtualClock = new VirtualClock();
  readonly acts: string[] = [];
  readonly fingers: KeyFingers<Pad>;
  private readonly pads: Pad[];

  constructor(pads: Pad[], long: boolean) {
    this.clock.install();
    // a case that throws before its close must not leave its clock to the next one's
    afterCase(() => this.clock.uninstall());
    this.pads = pads;
    const doors: TouchDoors<Pad> = {
      live: (): TouchLive => ({
        now: Clock.now(), longPressMs: LONG_MS, up: false, down: false, spaceMoves: false, glide: false, nine: false,
        writes: false, written: false, composing: false, inField: false, multiLine: false, password: false
      }),
      act: (p: Pad, act: TouchAct) => this.acts.push(`${act.kind} ${p.id}`),
      board: () => {},
      field: () => 'f',
      failed: (e: Object) => this.acts.push(`failed ${(e as Error).message}`),
      done: () => {}
    };
    this.fingers = new KeyFingers<Pad>(new KeyTouches(2), Clock.current, doors);
    this.fingers.keys(pads, pads.map((p: Pad) => keyOf(p, long)));
    afterCase(() => this.fingers.cancel());
  }

  // the key's centre, as a finger lands; the key it lands on must be the one asked for
  centre(id: string): number[] {
    const p = present(this.pads.find((k: Pad) => k.id === id), `key ${id}`);
    return [(p.box[0] + p.box[2]) / 2, (p.box[1] + p.box[3]) / 2];
  }

  press(id: string, holdMs: number): void {
    const at = this.centre(id);
    this.fingers.down({ id: 1, x: at[0], y: at[1] }, Clock.now(), [1]);
    this.clock.advance(holdMs);
    this.fingers.up({ id: 1, x: at[0], y: at[1] }, Clock.now());
  }

  close(): void {
    this.fingers.cancel();
    this.clock.uninstall();
  }

  said(kind: string): string[] {
    return this.acts.filter((a: string) => a.startsWith(`${kind} `));
  }
}

export default function harnessSelfTest() {
  describe('HarnessSelf', () => {
    it('tapLandsOnItsKey', 0, async () => harnessCase('HarnessSelf/tapLandsOnItsKey', () => {
      const b = new Board([new Pad('q', [0, 0, 100, 100]), new Pad('w', [100, 0, 200, 100])], false);
      b.press('w', 50);
      b.close();
      expect(b.said('click').join()).assertEqual('click w');
    }));
    it('holdIsTimedByTheVirtualClock', 0, async () => harnessCase('HarnessSelf/holdIsTimedByTheVirtualClock', () => {
      const b = new Board([new Pad('q', [0, 0, 100, 100])], true);
      const at = b.centre('q');
      b.fingers.down({ id: 1, x: at[0], y: at[1] }, Clock.now(), [1]);
      // no real time passes: the long press comes only when the clock is moved past it
      expect(b.said('long').length).assertEqual(0);
      b.clock.advance(LONG_MS + 10);
      const long = b.said('long').join();
      b.fingers.up({ id: 1, x: at[0], y: at[1] }, Clock.now());
      b.close();
      expect(long).assertEqual('long q');
      expect(b.said('click').length).assertEqual(0);
    }));
    it('aKeyNotThereFailsItsRead', 0, async () => harnessCase('HarnessSelf/aKeyNotThereFailsItsRead', () => {
      const b = new Board([new Pad('q', [0, 0, 100, 100])], false);
      let failed = '';
      try {
        b.centre('x');
      } catch (e) {
        failed = (e as Error).message;
      }
      b.close();
      expect(failed).assertEqual('harness: no key x to read');
    }));
    it('virtualTimersRunInOrder', 0, async () => harnessCase('HarnessSelf/virtualTimersRunInOrder', () => {
      const c = new VirtualClock(0);
      const ran: string[] = [];
      c.later(() => ran.push(`b${c.now()}`), 20);
      const gone = c.later(() => ran.push('gone'), 5);
      c.later(() => {
        ran.push(`a${c.now()}`);
        c.later(() => ran.push(`c${c.now()}`), 15);
      }, 10);
      c.stop(gone);
      c.advance(30);
      expect(ran.join()).assertEqual('a10,b20,c25');
      expect(c.now()).assertEqual(30);
    }));
    // Rust's windows (the field's, swipe selection's) move with the harness's clock, not with the real time a case takes
    it('rustReadsTheVirtualClock', 0, async () => harnessCase('HarnessSelf/rustReadsTheVirtualClock', async () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const at = keyClockAt(h.clock.now());
      await new Promise<void>((done: () => void) => {
        setTimeout(done, 300);
      });
      const still = keyClockAt(h.clock.now());
      h.clock.advance(1200);
      const later = keyClockAt(h.clock.now());
      h.close();
      expect(still).assertEqual(at);
      expect(later - at).assertEqual(1200);
    }));
    // a case that throws puts the clock and Typing's monitors back, or every case after it runs on a dead clock
    it('aCaseThatThrowsPutsTheClockBack', 0, async () => harnessCase('HarnessSelf/aCaseThatThrowsPutsTheClockBack',
      async () => {
        const before = Clock.current;
        let inside: KeyClock | undefined = undefined;
        let threw = false;
        try {
          await harnessCase(INNER, () => {
            KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
            inside = Clock.current;
            throw new Error('on purpose');
          });
        } catch (e) {
          threw = true;
        }
        expect(threw).assertTrue();
        expect(inside !== undefined && inside !== before).assertTrue();
        expect(Clock.current === before).assertTrue();
      }));
    // an inner case puts back its own steps alone, every one of them, and fails with its own error, not a step's
    it('anInnerCasePutsBackItsOwnAlone', 0, async () => harnessCase('HarnessSelf/anInnerCasePutsBackItsOwnAlone',
      async () => {
        const ran: string[] = [];
        afterCase(() => ran.push('outer'));
        let said = '';
        try {
          await harnessCase(INNER, () => {
            afterCase(() => ran.push('first'));
            afterCase(() => {
              throw new Error('a step');
            });
            throw new Error('on purpose');
          });
        } catch (e) {
          said = (e as Error).message;
        }
        expect(said).assertEqual('on purpose');
        expect(ran.join()).assertEqual('first');
      }));
  });
}
