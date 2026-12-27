import { describe, expect, it } from '@ohos/hypium';
import { OpenPack, PackGate } from '../main/ets/common/Packs';
import { NO_FILE } from '../main/ets/common/Files';
import { noEngineSaid, PackSession, SessionEngine, SessionHost } from '../main/ets/ime/PackSession';
import { Doors } from './Packs.test';

const NO_KEY = 13900012;
const NO_GROUP = '读不到你的词和设置，先只能打字母；一直这样就重启手机';

function soon(): Promise<void> {
  return new Promise<void>((r: () => void) => setTimeout(r, 0));
}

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
  // the packs an engine was opened on; those that open none
  typedOn: string[] = [];
  refuses: string = '';
  readonly session: PackSession = new PackSession(this);
  on: Opened | undefined = undefined;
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

  readSettings(): void {
    this.may('read');
    this.settings = !this.locked;
    this.steps.push('read');
  }

  open(pack: OpenPack): boolean {
    this.may('open');
    this.typedOn.push(pack.stamp);
    if (this.refuses.includes(pack.stamp)) {
      return false;
    }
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

    it('keys_pressed_while_the_directory_is_looked_for_are_the_engines_in_order', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      let typed = '';
      const press = (c: string): void => {
        const act = (): void => {
          k.key();
          typed += k.on === undefined ? `(${c})` : c;
        };
        if (!k.session.hold(act)) {
          act();
        }
      };
      k.field();
      press('d');
      press('z');
      expect(typed).assertEqual('');
      await soon();
      expect(typed).assertEqual('dz');
      press('w');
      expect(typed).assertEqual('dzw');
      done();
    });

    it('keys_wait_for_the_directory_no_longer_than_they_may_and_go_to_no_other_field', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      k.finds = false;
      let typed = '';
      k.field();
      expect(k.session.hold(() => typed += 'a')).assertTrue();
      k.tick();
      expect(typed).assertEqual('a');
      expect(k.session.hold(() => typed += 'b')).assertFalse();
      // not found: they type themselves
      await soon();
      k.key();
      expect(k.session.hold(() => typed += 'c')).assertTrue();
      await soon();
      expect(typed).assertEqual('ac');
      k.key();
      expect(k.session.hold(() => typed += 'd')).assertTrue();
      k.session.dropHeld();
      await soon();
      expect(typed).assertEqual('ac');
      done();
    });

    it('what_types_nothing_waits_only_behind_a_key_and_backspace_takes_the_last_key_back', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      let typed = '';
      k.field();
      expect(k.session.hold(() => typed += '^', false)).assertFalse();
      expect(k.session.takeBack()).assertFalse();
      k.session.hold(() => typed += 'n');
      k.session.hold(() => typed += '^', false);
      k.session.hold(() => typed += 'i');
      expect(k.session.takeBack()).assertTrue();
      expect(typed).assertEqual('');
      // the last one gone: what waited behind it need not
      expect(k.session.takeBack()).assertTrue();
      expect(typed).assertEqual('^');
      expect(k.session.takeBack()).assertFalse();
      k.session.hold(() => typed += 'h');
      k.session.hold(() => typed += '!', false);
      await soon();
      expect(typed).assertEqual('^h!');
      done();
    });

    it('the_wait_of_keys_dropped_is_not_the_next_ones', 0, () => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      k.finds = false;
      let typed = '';
      k.field();
      k.session.hold(() => typed += 'a');
      const first = k.timers;
      k.timers = [];
      k.session.dropHeld();
      k.session.hold(() => typed += 'b');
      first.forEach((f: () => void) => f());
      expect(typed).assertEqual('');
      k.tick();
      expect(typed).assertEqual('b');
    });

    it('a_key_held_that_throws_takes_none_of_the_others_with_it', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.there = 'a';
      k.packs.found = false;
      let typed = '';
      k.field();
      k.session.hold(() => typed += 'a', true, { before: () => typed += '<', after: () => typed += '>' });
      k.session.hold(() => {
        throw new Error('b');
      });
      k.session.hold(() => typed += 'c');
      await soon();
      expect(typed).assertEqual('<ac>');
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
      k.packs.gate = 'later';
      k.field();
      expect(k.gate).assertUndefined();
      expect(k.status).assertContain('还读不到');
      k.packs.gate = 'damaged';
      k.field();
      expect(k.gate?.title).assertEqual('文字包已损坏，请重新导入');
      expect(k.status).assertEqual('');
      expect(k.told()).assertEqual('read,read');
      // another imported
      k.packs.there = 'b';
      k.packs.gate = '';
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
        k.packs.checkFails = step === 'check';
        k.throws = step;
        k.field();
        expect(k.status).assertContain('没打开');
        expect(k.gate).assertUndefined();
        k.packs.checkFails = true;
        k.key();
        expect(k.packs.open).assertEqual(0);
        k.throws = '';
        k.packs.checkFails = false;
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
      expect(k.status).assertEqual(NO_GROUP);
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

    it('told_wrongly_of_no_data_group_the_engine_is_closed_and_the_users_opened_once_it_is_there', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.packs.group = false;
      k.field();
      expect(k.typedOn.join()).assertEqual('own');
      expect(k.packs.asked).assertEqual(1);
      k.told();
      k.packs.regroups = true;
      k.field();
      // not a key more on the settings and the learning of no one's
      expect(k.told()).assertEqual('read,close');
      await soon();
      expect(k.told()).assertEqual('read,open');
      expect(k.status).assertEqual('');
      done();
    });

    it('without_the_users_words_and_settings_no_engine_is_opened_and_it_is_said', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      // as SettingsStore answers where the group is known to be there
      k.packs.group = false;
      k.packs.found = false;
      k.finds = false;
      k.packs.regroupable = false;
      for (let i = 0; i < 4; i++) {
        k.field();
        await soon();
        expect(k.status).assertEqual(NO_GROUP);
      }
      expect(k.typedOn.length).assertEqual(0);
      k.packs.group = true;
      k.finds = true;
      k.key();
      await soon();
      expect(k.typedOn.join()).assertEqual('own');
      expect(k.status).assertEqual('');
      done();
    });

    it('what_is_advised_beside_the_apps_own_pack_is_no_import', 0, () => {
      const wrong: string[] = [];
      // [why, the app's own version, what it says of one that does not open, of one that does not read]
      const rows: [string, number, string, string][] = [
        ['only an import can help', 0, '重新导入', '重新导入'],
        ['an import would be refused', 4, '重启手机，或到应用市场更新', '重启手机']
      ];
      for (const r of rows) {
        const k = new Keyboard();
        const says = (when: string, wants: string) => {
          if (k.status !== wants) {
            wrong.push(`${r[0]}, ${when}: ${k.status}`);
          }
        };
        k.packs.own = r[1];
        k.packs.there = r[1] === 0 ? 'a' : '';
        k.opens = false;
        k.field();
        says('does not open', `文字包没打开，先只能打字母；老这样就${r[2]}`);
        k.throws = 'open';
        k.field();
        says('throws', `文字包没打开，先只能打字母；老这样就${r[2]}`);
        k.lock(true);
        for (let i = 0; i < 5; i++) {
          k.field();
        }
        says('locked', `文字包还读不到，先只能打字母；解锁后老这样就${r[3]}`);
        if (!k.session.unreadable()) {
          wrong.push(`${r[0]}: not told as unreadable`);
        }
      }
      expect(wrong.join('\n')).assertEqual('');
    });

    it('an_import_the_apps_own_pack_caught_up_with_goes_once_the_engine_reads_the_own', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.packs.there = 'v3';
      k.packs.standing = 'spare';
      k.packs.sweepFails = true;
      k.field();
      expect(k.typedOn.join()).assertEqual('own');
      expect(k.packs.sweeps).assertEqual(0);
      // not under what is typed
      k.composing = true;
      k.tick();
      expect(k.packs.sweeps).assertEqual(0);
      k.composing = false;
      k.tick();
      expect(k.packs.sweeps).assertEqual(1);
      await soon();
      // it failed: again at the next field, on the same engine, one timer at a time
      k.packs.sweepFails = false;
      k.field();
      k.field();
      expect(k.timers.length).assertEqual(1);
      k.tick();
      await soon();
      expect(k.packs.dropped.join()).assertEqual('4');
      // the engine stays, and nothing is left to do
      k.field();
      expect(k.typedOn.join()).assertEqual('own');
      expect(k.timers.length).assertEqual(0);
      expect(k.packs.open).assertEqual(0);
      done();
    });

    it('what_an_import_killed_left_is_looked_for_once_though_nothing_is_imported', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.field();
      k.tick();
      await soon();
      expect(k.packs.sweeps).assertEqual(1);
      k.field();
      expect(k.timers.length).assertEqual(0);
      // one that did not read as the engine opened
      k.packs.there = 'v3';
      k.packs.standing = 'spare';
      k.field();
      k.tick();
      await soon();
      expect(k.packs.dropped.join()).assertEqual('4');
      // a build without a pack of its own: the app's import page is all there is
      const none = new Keyboard();
      none.packs.there = 'a';
      none.field();
      expect(none.timers.length).assertEqual(0);
      done();
    });

    it('nothing_is_deleted_without_an_engine_on_the_apps_own_pack', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.packs.there = 'v3';
      k.packs.standing = 'spare';
      k.refuses = 'own';
      k.field();
      expect(k.status).assertContain('没打开');
      expect(k.timers.length).assertEqual(0);
      // opened, and closed before the delete
      k.refuses = '';
      k.field();
      k.close();
      k.tick();
      await soon();
      expect(k.packs.sweeps).assertEqual(0);
      k.field();
      k.tick();
      await soon();
      expect(k.packs.sweeps).assertEqual(1);
      done();
    });

    it('what_a_running_import_holds_is_looked_for_again_at_the_next_field', 0, async (done: Function) => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.packs.held = true;
      k.field();
      k.tick();
      await soon();
      k.packs.held = false;
      k.field();
      k.tick();
      await soon();
      expect(k.packs.sweeps).assertEqual(2);
      k.field();
      expect(k.timers.length).assertEqual(0);
      done();
    });

    it('a_mark_not_cleared_as_the_import_opened_is_at_the_next_field', 0, () => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.packs.there = 'v5';
      k.packs.noted = 'v5';
      k.packs.noteFails = true;
      k.field();
      expect(k.packs.noted).assertEqual('v5');
      k.packs.noteFails = false;
      k.field();
      expect(k.packs.noted).assertEqual('');
      expect(k.typedOn.join()).assertEqual('v5');
    });

    it('a_newer_import_is_typed_with_and_the_apps_own_where_that_does_not_open', 0, () => {
      const k = new Keyboard();
      k.packs.own = 4;
      k.field();
      k.packs.there = 'v5';
      k.field();
      expect(k.typedOn.join()).assertEqual('own,v5');
      expect(k.packs.dropped.length).assertEqual(0);
      // deleted by the user
      k.packs.there = '';
      k.field();
      expect(k.typedOn.join()).assertEqual('own,v5,own');
      // one that does not open: passed over, not at each field again, and left there
      k.packs.there = 'v6';
      k.refuses = 'v6';
      k.field();
      k.field();
      expect(k.typedOn.join()).assertEqual('own,v5,own,v6,own');
      expect(k.status).assertEqual('');
      expect(k.packs.there).assertEqual('v6');
      // the app's pages are told, until one opens
      expect(k.packs.noted).assertEqual('v6');
      k.packs.there = 'v7';
      k.field();
      expect(k.typedOn.join()).assertEqual('own,v5,own,v6,own,v7');
      expect(k.packs.noted).assertEqual('');
      // no engine opens at a next field: the mark is not looked for again
      const notes = k.packs.notes;
      k.field();
      expect(k.packs.notes).assertEqual(notes);
      // neither opens: the imported one is not to blame
      const both = new Keyboard();
      both.packs.own = 4;
      both.packs.there = 'v5';
      both.opens = false;
      both.field();
      expect(both.status).assertContain('没打开');
      expect(both.packs.noted).assertEqual('');
      both.opens = true;
      both.field();
      expect(both.typedOn.join()).assertEqual('v5,own,v5');
      expect(both.packs.open).assertEqual(0);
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
