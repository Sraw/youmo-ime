import { describe, expect, it } from '@ohos/hypium';
import type { SwipeAction, TouchAct, TouchActs, TouchKey, TouchLive, TouchPoint, TouchRules } from 'libyoumo_ohos.so';
import { KeyFingers, Timers } from '../main/ets/ime/Touches';

// what the rules were asked, and what they answer next
class FakeRules implements TouchRules {
  asked: string[] = [];
  wakeAt: number = -1;
  acts: TouchAct[] = [];
  numbers: number[] = [];
  throws: boolean = false;

  keys(keys: TouchKey[]): number[] {
    return this.numbers;
  }

  down(id: number, x: number, y: number, time: number, fingers: number[], live: TouchLive): TouchActs {
    return this.told(`down ${id} of ${fingers.join()}`);
  }

  moved(fingers: TouchPoint[], past: TouchPoint[], time: number, live: TouchLive): TouchActs {
    return this.told(`moved ${fingers.length} past ${past.length}`);
  }

  up(id: number, x: number, y: number, time: number, live: TouchLive): TouchActs {
    return this.told(`up ${id}`);
  }

  cancel(live: TouchLive): TouchActs {
    this.wakeAt = -1;
    this.throws = false;
    return this.told('cancel');
  }

  resized(live: TouchLive): TouchActs {
    this.wakeAt = -1;
    return this.told('resized');
  }

  wake(live: TouchLive): TouchActs {
    return this.told('wake');
  }

  actions(key: number, live: TouchLive): SwipeAction[] {
    this.asked.push(`actions ${key}`);
    return [{ way: 3, words: '右滑：粘贴' }];
  }

  runAction(key: number, way: number, live: TouchLive): TouchActs {
    return this.told(`run ${key} ${way}`);
  }

  took(): string {
    const asked = this.asked.join('; ');
    this.asked = [];
    return asked;
  }

  private told(call: string): TouchActs {
    this.asked.push(call);
    if (this.throws) {
      throw new Error(call);
    }
    const acts = this.acts;
    this.acts = [];
    return { acts: acts, wakeAt: this.wakeAt };
  }
}

class OneTimer implements Timers {
  set: string[] = [];
  f: (() => void) | undefined = undefined;

  later(f: () => void, ms: number): number {
    this.set.push(`${ms}`);
    this.f = f;
    return 1;
  }

  stop(id: number): void {
    this.set.push('stop');
    this.f = undefined;
  }

  fire(): void {
    const f = this.f;
    this.f = undefined;
    f?.();
  }
}

function act(key: number, kind: string, path?: number[]): TouchAct {
  return { key: key, kind: kind, x: 0, y: 0, n: 0, text: '', path: path };
}

class Hand {
  rules: FakeRules = new FakeRules();
  timers: OneTimer = new OneTimer();
  now: number = 1000;
  field: string = 'a';
  did: string[] = [];
  failed: number = 0;
  fingers: KeyFingers<string> = new KeyFingers<string>(this.rules, this.timers, {
    live: () => {
      const live: TouchLive = {
        now: this.now, longPressMs: 300, up: true, down: true, spaceMoves: true, glide: false, nine: false, writes: false, written: false,
        composing: false, inField: false, multiLine: false, password: false
      };
      return live;
    },
    act: (key: string, a: TouchAct) => {
      this.did.push(`${key} ${a.kind}`);
      if (a.kind === 'let-go') {
        this.fingers.cancel();
      }
    },
    board: (a: TouchAct) => {
      this.did.push(a.kind);
    },
    field: () => this.field,
    failed: () => {
      this.failed++;
    },
    done: () => {
      this.did.push('drawn');
    }
  });

  at(id: number): TouchPoint {
    return { id: id, x: 1, y: 2 };
  }

  // keys by the numbers the rules give them
  drawn(keys: string[], numbers: number[]): void {
    this.rules.numbers = numbers;
    this.fingers.keys(keys, []);
  }

  took(): string {
    const did = this.did.join('; ');
    this.did = [];
    return did;
  }
}

export default function touchesTest() {
  describe('touches', () => {
    // a screen reader's actions asked and picked by the key drawn, the rules' number for it
    it('aKeysActionsAreAskedAndRunByItsNumber', 0, () => {
      const h = new Hand();
      h.drawn(['a', 'b'], [4, 7]);
      expect(h.fingers.actions('b').map((a: SwipeAction) => a.words).join()).assertEqual('右滑：粘贴');
      expect(h.fingers.actions('gone').length).assertEqual(0);
      h.rules.acts = [act(7, 'command')];
      h.fingers.runAction('b', 3);
      expect(h.rules.took()).assertEqual('actions 7; run 7 3');
      expect(h.took()).assertEqual('b command; drawn');
    });

    it('keepsAKeyTheFingerIsOn', 0, () => {
      const h = new Hand();
      h.drawn(['shift'], [1]);
      h.fingers.down(h.at(0), 0, [0]);
      h.drawn(['separator'], [2]);
      h.rules.acts = [act(1, 'click')];
      h.fingers.up(h.at(0), 9);
      expect(h.took()).assertEqual('shift click; drawn');
      // no finger down: what is not drawn is gone
      h.drawn(['separator'], [2]);
      h.rules.acts = [act(1, 'click'), act(2, 'click'), act(0, 'trail', [])];
      h.fingers.down(h.at(0), 10, [0]);
      expect(h.took()).assertEqual('separator click; trail; drawn');
    });

    it('tellsEveryFingerDown', 0, () => {
      const h = new Hand();
      h.drawn(['a'], [1]);
      h.fingers.down(h.at(3), 0, []);
      h.fingers.down(h.at(4), 0, [3, 4]);
      expect(h.rules.took()).assertEqual('down 3 of 3; down 4 of 3,4');
      // 3 and 4 lifted unseen: once 5 is up none is held
      h.fingers.down(h.at(5), 0, [5]);
      h.fingers.up(h.at(5), 0);
      h.drawn(['b'], [2]);
      h.rules.acts = [act(1, 'click')];
      h.fingers.down(h.at(0), 0, [0]);
      expect(h.took()).assertEqual('drawn');
    });

    it('wakesWhenTold', 0, () => {
      const h = new Hand();
      h.drawn(['backspace'], [1]);
      h.rules.wakeAt = 1300;
      h.fingers.down(h.at(0), 0, [0]);
      expect(h.timers.set.join()).assertEqual('300');
      // the same time still: the timer is left alone
      h.now = 1010;
      h.fingers.moved([h.at(0), h.at(1)], [h.at(0)], 10);
      expect(h.timers.set.join()).assertEqual('300');
      expect(h.rules.took()).assertEqual('down 0 of 0; moved 2 past 1');
      h.now = 1300;
      h.rules.wakeAt = 1350;
      h.rules.acts = [act(1, 'repeat')];
      h.timers.fire();
      expect(h.took()).assertEqual('backspace repeat; drawn');
      expect(h.timers.set.join()).assertEqual('300,50');
      h.rules.wakeAt = -1;
      h.fingers.up(h.at(0), 0);
      expect(h.timers.f === undefined).assertTrue();
    });

    // a held ⌫ as the keyboard hides
    it('aCancelStopsTheHold', 0, () => {
      const h = new Hand();
      h.rules.wakeAt = 1300;
      h.fingers.down({ id: 0, x: 0, y: 0 }, 0, [0]);
      h.rules.took();
      h.fingers.cancel();
      h.timers.fire();
      expect(h.rules.took()).assertEqual('cancel');
    });

    // a held ⌫ through a fold: the rules' resize ends it, no timer left to repeat it
    it('aResizeEndsTheHold', 0, () => {
      const h = new Hand();
      h.rules.wakeAt = 1300;
      h.fingers.down({ id: 0, x: 0, y: 0 }, 0, [0]);
      h.rules.took();
      h.fingers.resized();
      expect(h.rules.took()).assertEqual('resized');
      expect(h.timers.f === undefined).assertTrue();
    });

    it('holdsNothingOverIntoAnotherField', 0, () => {
      const h = new Hand();
      h.drawn(['backspace'], [1]);
      h.rules.wakeAt = 1300;
      h.fingers.down(h.at(0), 0, [0]);
      h.rules.took();
      h.field = 'b';
      h.rules.acts = [act(1, 'repeat')];
      h.timers.fire();
      expect(h.rules.took()).assertEqual('cancel');
      expect(h.timers.f === undefined).assertTrue();
    });

    // a quick short stroke held after the last lift: the timer runs with no finger down and wakes the rules, which send it
    it('wakesForAStrokeHeldAfterTheLift', 0, () => {
      const h = new Hand();
      h.drawn(['2'], [1]);
      h.fingers.down(h.at(0), 0, [0]);
      h.now = 1100;
      h.rules.wakeAt = 1250;
      h.fingers.up(h.at(0), 100);
      expect(h.timers.set.join()).assertEqual('150');
      h.rules.took();
      h.now = 1250;
      h.rules.wakeAt = -1;
      h.rules.acts = [act(0, 'stroke')];
      h.timers.fire();
      expect(h.rules.took()).assertEqual('wake');
      expect(h.took()).assertEqual('stroke; drawn');
      expect(h.timers.f === undefined).assertTrue();
    });

    // the field changed before its wait was over: one cancel, which drops it, and no timer set again
    it('dropsAStrokeHeldIntoAnotherField', 0, () => {
      const h = new Hand();
      h.drawn(['2'], [1]);
      h.fingers.down(h.at(0), 0, [0]);
      h.now = 1100;
      h.rules.wakeAt = 1250;
      h.fingers.up(h.at(0), 100);
      h.rules.took();
      h.field = 'b';
      h.now = 1250;
      h.timers.fire();
      expect(h.rules.took()).assertEqual('cancel');
      expect(h.timers.set.join()).assertEqual('150');
      expect(h.timers.f === undefined).assertTrue();
      // a down in yet another field before the wait was over: cancelled first, nothing of the last field sent
      h.rules.wakeAt = 1300;
      h.fingers.up(h.at(0), 250);
      h.rules.took();
      h.field = 'c';
      h.now = 1260;
      h.rules.wakeAt = -1;
      h.fingers.down(h.at(0), 260, [0]);
      expect(h.rules.took()).assertEqual('cancel; down 0 of 0');
      expect(h.timers.f === undefined).assertTrue();
    });

    it('anActMayLetEveryFingerGo', 0, () => {
      const h = new Hand();
      h.drawn(['a'], [1]);
      h.rules.wakeAt = 1300;
      h.rules.acts = [act(1, 'let-go')];
      h.fingers.down(h.at(0), 0, [0]);
      expect(h.timers.f === undefined).assertTrue();
    });

    it('whatFailsLetsTheFingersGo', 0, () => {
      const h = new Hand();
      h.drawn(['a'], [1]);
      h.fingers.down(h.at(0), 0, [0]);
      h.rules.throws = true;
      h.fingers.up(h.at(0), 0);
      expect(h.rules.took()).assertEqual('down 0 of 0; up 0; cancel');
      expect(h.failed).assertEqual(1);
    });
  });
}
