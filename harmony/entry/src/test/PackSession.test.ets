import { describe, expect, it } from '@ohos/hypium';
import { PackState } from 'libyoumo_ohos.so';
import { OpenPack, PackGate } from '../main/ets/common/Packs';
import { NO_FILE } from '../main/ets/common/Files';
import { noEngineSaid, PackSession, SessionEngine, SessionHost } from '../main/ets/ime/PackSession';
import { Doors } from './Packs.test';

const NO_KEY = 13900012;

class Opened implements SessionEngine {
  kept: boolean;
  ready: boolean = false;

  constructor(kept: boolean) {
    this.kept = kept;
  }

  keeps(): boolean {
    return this.kept;
  }

  userDirReady(): boolean {
    return this.ready;
  }
}

// the keyboard around a session, as Typing.ets is
class Keyboard implements SessionHost {
  readonly packs: Doors = new Doors();
  readonly session: PackSession = new PackSession(this);
  on: Opened | undefined = undefined;
  // PackState's gate
  gates: string = '';
  opens: boolean = true;
  // the learning directory: another engine on it, or not to be had though free
  busy: boolean = false;
  bad: boolean = false;
  locked: boolean = false;
  status: string = '';
  gate: PackGate | undefined = undefined;
  steps: string[] = [];
  // the data directory once looked for
  finds: boolean = true;
  // the settings the engine was opened with are the user's
  settings: boolean = false;
  // the step that throws
  throws: string = '';
  composing: boolean = false;
  timers: (() => void)[] = [];

  engine(): SessionEngine | undefined {
    return this.on;
  }

  find(): Promise<void> {
    this.may('find');
    this.packs.found = this.finds;
    return Promise.resolve();
  }

  openInField(): void {
    this.session.open(false);
  }

  idle(): boolean {
    return !this.composing;
  }

  later(f: () => void, _ms: number): void {
    this.timers.push(f);
  }

  tick(): void {
    const timers = this.timers;
    this.timers = [];
    timers.forEach((f: () => void) => f());
  }

  private may(step: string): void {
    if (this.throws === step) {
      throw new Error(step);
    }
  }

  check(_pack: OpenPack): PackState {
    this.may('check');
    return { gate: this.gates, version: 2, size: 1, said: '' };
  }

  readSettings(): void {
    this.may('read');
    this.settings = !this.locked;
    this.steps.push('read');
  }

  open(_pack: OpenPack): boolean {
    this.may('open');
    this.steps.push(this.settings ? 'open' : 'open unread');
    if (this.opens) {
      this.on = new Opened(!this.busy && !this.bad);
    }
    return this.opens;
  }

  close(): void {
    if (this.on !== undefined) {
      this.steps.push('close');
    }
    this.on = undefined;
  }

  learningFree(): boolean {
    this.may('free');
    return !this.busy;
  }

  show(status: string, gate: PackGate | undefined): void {
    this.status = status;
    this.gate = gate;
  }

  // Typing.attach
  field(): void {
    if (this.throws !== 'read') {
      this.readSettings();
    }
    this.session.start();
    this.session.open(this.settings);
  }

  key(): void {
    this.session.open(false);
  }

  lock(on: boolean): void {
    this.locked = on;
    this.packs.there = on ? '' : 'a';
    this.packs.probeFails = on ? NO_KEY : 0;
  }

  told(): string {
    const steps = this.steps.join();
    this.steps = [];
    return steps;
  }
}

export default function packSessionTest() {
  describe('PackSession', () => {
    it('unlocked_in_the_same_field_the_next_key_reads_the_settings_then_opens', 0, () => {
      const k = new Keyboard();
      k.lock(true);
      k.field();
      k.key();
      expect(k.told()).assertEqual('read');
      expect(k.status).assertContain('还读不到');
      expect(k.gate).assertUndefined();
      // what 清掉最近 tells apart: the lock, not a pack that did not open
      expect(k.session.unreadable()).assertTrue();
      k.lock(false);
      k.key();
      expect(k.told()).assertEqual('read,open');
      expect(k.status).assertEqual('');
      expect(k.session.unreadable()).assertFalse();
      k.key();
      expect(k.told()).assertEqual('');
      // settings a field just read are not read twice
      k.close();
      k.told();
      k.field();
      expect(k.told()).assertEqual('read,open');
      expect(k.packs.open).assertEqual(0);
    });

    it('clear_recent_with_no_engine_says_the_lock_only_where_the_pack_does_not_read_yet', 0, () => {
      // [why, unreadable, status, said]
      const rows: [string, boolean, string, string][] = [
        ['locked: the lock, not the status the lock gave', true, '文字包还读不到，先只能打字母', '现在还做不了：先解锁手机'],
        ['the session has its why', false, '文字包没打开，先只能打字母；老这样就重新导入', '文字包没打开，先只能打字母；老这样就重新导入'],
        ['no why yet', false, '', '现在还做不了']
      ];
      const wrong = rows.filter((r: [string, boolean, string, string]) => noEngineSaid(r[1], r[2]) !== r[3])
        .map((r: [string, boolean, string, string]) => `${r[0]}: ${noEngineSaid(r[1], r[2])}`);
      expect(wrong.join('\n')).assertEqual('');
    });

    it('the_directory_found_after_the_field_started_opens_with_settings_read_then', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      k.finds = false;
      k.field();
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      expect(k.status).assertContain('还读不到');
      expect(k.told()).assertEqual('read');
      k.finds = true;
      k.key();
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      expect(k.told()).assertEqual('read,open');
      expect(k.status).assertEqual('');
      done();
    });

    it('a_look_for_the_directory_that_throws_is_made_again', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      k.throws = 'find';
      k.field();
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      k.throws = '';
      k.key();
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      expect(k.told()).assertEqual('read,read,open');
      done();
    });

    it('a_good_pack_that_does_not_open_is_not_called_damaged_and_is_tried_at_the_next_field', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.opens = false;
      k.field();
      expect(k.told()).assertEqual('read,open');
      expect(k.gate).assertUndefined();
      expect(k.status).assertContain('没打开');
      expect(k.session.unreadable()).assertFalse();
      // not at each key, whose letters type
      k.key();
      k.key();
      expect(k.told()).assertEqual('');
      expect(k.status).assertContain('没打开');
      k.opens = true;
      k.field();
      expect(k.told()).assertEqual('read,open');
      expect(k.status).assertEqual('');
    });

    it('only_a_pack_that_fails_its_checks_has_a_gate', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.gates = 'later';
      k.field();
      expect(k.gate).assertUndefined();
      expect(k.status).assertContain('还读不到');
      k.gates = 'damaged';
      k.field();
      expect(k.gate?.title).assertEqual('文字包已损坏，请重新导入');
      expect(k.status).assertEqual('');
      expect(k.told()).assertEqual('read,read');
      // another imported
      k.packs.there = 'b';
      k.gates = '';
      k.field();
      expect(k.gate).assertUndefined();
      expect(k.told()).assertEqual('read,open');
      // and deleted
      k.packs.there = '';
      k.packs.fails = NO_FILE;
      k.field();
      expect(k.told()).assertEqual('read,close');
      expect(k.gate?.title).assertEqual('需要导入文字包才能打字');
    });

    it('an_engine_opened_on_a_busy_learning_directory_is_opened_again_once_it_is_free', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.busy = true;
      k.field();
      for (let i = 0; i < 5; i++) {
        k.told();
        k.field();
        expect(k.told()).assertEqual('read');
      }
      k.busy = false;
      k.field();
      expect(k.told()).assertEqual('read,close,open');
      expect(k.on?.kept).assertTrue();
      k.field();
      expect(k.told()).assertEqual('read');
      // the wait in the field it was opened in is over
      k.tick();
      expect(k.told()).assertEqual('');
      expect(k.timers.length).assertEqual(0);
    });

    it('a_learning_directory_let_go_is_taken_in_the_same_field_but_not_under_what_is_typed', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.busy = true;
      k.field();
      k.tick();
      k.composing = true;
      k.busy = false;
      k.told();
      k.tick();
      expect(k.told()).assertEqual('');
      k.composing = false;
      k.tick();
      expect(k.told()).assertEqual('close,read,open');
      expect(k.on?.kept).assertTrue();
      expect(k.timers.length).assertEqual(0);
      // not for ever
      k.close();
      k.busy = true;
      k.field();
      let ticks = 0;
      while (k.timers.length > 0 && ticks < 1000) {
        k.tick();
        ticks++;
      }
      expect(ticks).assertEqual(150);
    });

    it('whatever_throws_on_the_way_to_an_engine_letters_type_and_the_status_says_so', 0, () => {
      for (const step of ['check', 'open']) {
        const k = new Keyboard();
        k.packs.there = 'a';
        k.throws = step;
        k.field();
        expect(k.status).assertContain('没打开');
        expect(k.gate).assertUndefined();
        k.throws = 'check';
        k.key();
        expect(k.packs.open).assertEqual(0);
        k.throws = '';
        k.field();
        expect(k.on !== undefined).assertTrue();
        expect(k.status).assertEqual('');
      }
      // settings that do not read: an engine with those there are
      const k = new Keyboard();
      k.packs.there = 'a';
      k.throws = 'read';
      k.key();
      expect(k.told()).assertEqual('open unread');
      expect(k.status).assertEqual('');
      // after the engine opened
      const late = new Keyboard();
      late.packs.there = 'a';
      late.bad = true;
      late.throws = 'free';
      late.field();
      late.key();
      expect(late.told()).assertEqual('read,open');
      expect(late.status).assertEqual('');
    });

    it('no_group_and_no_pack_has_no_gate_and_is_asked_again_at_each_field', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.group = false;
      k.field();
      k.key();
      expect(k.gate).assertUndefined();
      expect(k.status).assertContain('从应用市场重新安装');
      expect(k.packs.asked).assertEqual(1);
      k.packs.regroups = true;
      k.field();
      expect(k.packs.asked).assertEqual(2);
      k.packs.there = 'a';
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      expect(k.told()).assertEqual('read,read,read,open');
      expect(k.status).assertEqual('');
      done();
    });

    it('a_pack_that_does_not_read_field_after_field_is_to_be_imported_again_and_an_engine_stays', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.field();
      k.told();
      k.lock(true);
      k.field();
      expect(k.told()).assertEqual('read');
      expect(k.on !== undefined).assertTrue();
      k.close();
      for (let i = 0; i < 4; i++) {
        expect(k.status.includes('重新导入')).assertFalse();
        k.field();
      }
      expect(k.status).assertContain('重新导入');
      k.lock(false);
      k.field();
      expect(k.status).assertEqual('');
    });

    it('a_free_learning_directory_that_does_not_open_is_not_tried_for_ever', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.bad = true;
      for (let i = 0; i < 10; i++) {
        k.field();
      }
      expect(k.steps.filter((s: string) => s === 'open').length).assertEqual(4);
      // one that can be written now, as the engine itself says
      k.bad = false;
      if (k.on !== undefined) {
        k.on.ready = true;
      }
      k.field();
      expect(k.on?.kept).assertTrue();
    });
  });
}
