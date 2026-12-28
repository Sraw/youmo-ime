import { describe, expect, it } from '@ohos/hypium';
import type { BackupPending } from 'libyoumo_ohos.so';
import { busyText, KEYBOARD_BUSY } from '../main/ets/common/BackupTexts';
import { mergeLeft, recoverAtStart, RestoreTurn, REVERT, StartDoors, TurnDoors } from '../main/ets/common/RestoreTurn';

// youmo-backup with two steps of the platform's and the engine's, and the phone; its nth call from here on fails
class Phone {
  committed: boolean = false;
  restoring: boolean = false;
  written: string[] = [];
  todo: string[] = ['settings', 'input-methods', REVERT];
  calls: string[] = [];
  failAt: number = -1;
  // what fails each time
  fails: string = '';
  message: string = 'Io';
  // the base's dictionaries compiled, with what was committed and the note as they were then
  compiled: string[] = [];
  // whether over was told that something was put in place
  placed: boolean[] = [];
  // the call does its work and fails after it
  after: boolean = false;

  private async call(what: string, work: () => void): Promise<void> {
    this.calls.push(what);
    const fails = this.calls.length - 1 === this.failAt || what === this.fails;
    if (!fails || this.after) {
      work();
    }
    if (fails) {
      throw new Error(this.message);
    }
  }

  pending(): BackupPending {
    return {
      steps: this.todo.slice(), turn: 't', stillPending: this.committed, didSteps: false, fails: 0, canAbandon: false, abandoning: false, notBack: [],
      unreadable: false, kept: []
    };
  }

  async commit(): Promise<BackupPending> {
    await this.call('commit', () => {
      this.committed = true;
    });
    return this.pending();
  }

  async recover(): Promise<BackupPending> {
    await this.call('recover', () => {});
    return this.pending();
  }

  private async done(step: string): Promise<BackupPending> {
    await this.call('done', () => {
      this.todo = this.todo.filter((s: string) => s !== step);
      this.committed = this.todo.length > 0;
    });
    return this.pending();
  }

  doors(): TurnDoors {
    return {
      committed: () => this.committed,
      held: async (work: () => Promise<void>) => {
        await this.call('held', () => {});
        await work();
      },
      begin: () => this.call('begin', () => {
        this.restoring = true;
      }),
      over: (placed: boolean) => {
        this.placed.push(placed);
        return this.call('over', () => {
          this.restoring = this.committed;
        });
      },
      begins: async () => {
        await this.call('begins', () => {});
        return true;
      },
      write: (step: string) => this.call('write', () => {
        this.written.push(step);
      }),
      revert: async () => {
        await this.call('revert', () => {
          this.written.push(REVERT);
        });
        return true;
      },
      done: (_: string, step: string) => this.done(step),
      failed: () => this.call('failed', () => {}),
      recover: () => this.recover(),
      compile: () => {
        this.compiled.push(`${this.calls[this.calls.length - 1]} ${this.committed}`);
      },
      warn: () => {}
    };
  }
}

// the app's start on a phone with a restore committed, files left or the settings' note, each or none
class Start {
  committed: boolean = false;
  left: boolean = false;
  restoring: boolean = false;
  // what recover leaves
  still: boolean = false;
  pending: string = 'before';
  calls: string[] = [];

  doors(): StartDoors {
    return {
      committed: () => this.committed,
      anyLeft: () => this.left,
      goOn: async () => {
        this.calls.push('goOn');
      },
      recover: async () => {
        this.calls.push('recover');
        const p: BackupPending = {
          steps: [], turn: 't', stillPending: this.still, didSteps: false, fails: 0, canAbandon: false, abandoning: false, notBack: [],
          unreadable: false, kept: []
        };
        return p;
      },
      setPending: (p: BackupPending | undefined) => {
        this.pending = p === undefined ? 'none' : 'pending';
      },
      restoring: () => this.restoring,
      over: async () => {
        this.calls.push('over');
      },
      merge: async () => {
        this.calls.push('merge');
      },
      compile: () => {
        this.calls.push('compile');
      }
    };
  }
}

async function started(committed: boolean, left: boolean, still: boolean, restoring: boolean): Promise<string> {
  const s = new Start();
  s.committed = committed;
  s.left = left;
  s.still = still;
  s.restoring = restoring;
  await recoverAtStart(s.doors());
  return `${s.calls.join(' ')}|${s.pending}`;
}

async function said(work: Promise<BackupPending>): Promise<string> {
  try {
    return (await work).stillPending ? 'pending' : 'done';
  } catch (e) {
    return 'nothing';
  }
}

export default function restoreTurnTest() {
  describe('restoreTurn', () => {
    it('does_every_step_then_tells_the_keyboard', 0, async () => {
      const p = new Phone();
      expect(await said(new RestoreTurn(p.doors(), undefined).run(() => p.commit()))).assertEqual('done');
      expect(p.calls.join(' ')).assertEqual('held begin commit begins write done begins write done begins revert done over');
      expect(p.written.join(' ')).assertEqual('settings input-methods learning');
      expect(p.restoring).assertFalse();
    });

    it('compiles_the_dictionaries_a_backup_brought_once_they_are_in_place', 0, async () => {
      const p = new Phone();
      await new RestoreTurn(p.doors(), undefined).run(() => p.commit());
      expect(p.compiled.join()).assertEqual('over false');
      expect(p.placed.join()).assertEqual('true');
      // in place too with a step still to do
      const left = new Phone();
      left.fails = 'revert';
      await new RestoreTurn(left.doors(), undefined).run(() => left.commit());
      expect(left.compiled.join()).assertEqual('over true');
      const none = new Phone();
      none.fails = 'commit';
      expect(await said(new RestoreTurn(none.doors(), undefined).run(() => none.commit()))).assertEqual('nothing');
      expect(none.compiled.join()).assertEqual('');
      expect(none.placed.join()).assertEqual('false');
    });

    it('says_nothing_was_restored_only_where_nothing_was', 0, async () => {
      for (const after of [false, true]) {
        for (let n = 0; n < 13; n++) {
          const p = new Phone();
          p.failAt = n;
          p.after = after;
          const told = await said(new RestoreTurn(p.doors(), undefined).run(() => p.commit()));
          const name = `${after} ${n}`;
          expect(`${name} ${told === 'nothing'}`).assertEqual(`${name} ${!p.committed && p.written.length === 0}`);
          expect(`${name} ${told === 'done' && p.committed}`).assertEqual(`${name} false`);
          // and gone on with, it ends
          p.failAt = -1;
          if (told === 'pending') {
            expect(await said(new RestoreTurn(p.doors(), undefined).run(() => p.recover()))).assertEqual('done');
            expect(p.todo.length).assertEqual(0);
          }
        }
      }
    });

    it('what_is_committed_goes_on_with_a_note_not_written', 0, async () => {
      const fresh = new Phone();
      fresh.fails = 'begin';
      expect(await said(new RestoreTurn(fresh.doors(), undefined).run(() => fresh.commit()))).assertEqual('nothing');
      expect(fresh.calls.includes('commit')).assertFalse();
      const p = new Phone();
      p.committed = true;
      p.fails = 'begin';
      expect(await said(new RestoreTurn(p.doors(), undefined).run(() => p.recover()))).assertEqual('done');
    });

    it('a_keyboard_that_holds_the_words_is_told_with_what_to_do', 0, async () => {
      const fresh = new Phone();
      fresh.fails = 'held';
      fresh.message = KEYBOARD_BUSY;
      expect(await said(new RestoreTurn(fresh.doors(), undefined).run(() => fresh.commit()))).assertEqual('nothing');
      for (const at of ['held', 'revert']) {
        const p = new Phone();
        p.committed = true;
        p.fails = at;
        p.message = KEYBOARD_BUSY;
        const before = p.pending();
        before.canAbandon = true;
        const left = await new RestoreTurn(p.doors(), at === 'held' ? before : undefined).run(() => p.recover());
        expect(left.stillPending && left.canAbandon === (at === 'held')).assertTrue();
        expect(busyText(left).includes('点出键盘再收起')).assertTrue();
      }
    });

    it('the_start_goes_on_with_what_is_committed_sweeps_what_is_left_and_clears_a_stale_note', 0, async () => {
      // [why, committed, files left, recover leaves it pending, the RESTORING note, calls|pending]
      const rows: [string, boolean, boolean, boolean, boolean, string][] = [
        ['committed: gone on with, which says what is pending itself', true, true, true, true, 'goOn merge compile|before'],
        ['not committed, files left: swept, and what recover could not finish stays pending', false, true, true, false,
          'recover merge compile|pending'],
        ['swept clean: nothing pending', false, true, false, false, 'recover merge compile|none'],
        ['a note with no files: a restore no longer there, its note cleared', false, false, false, true, 'over merge compile|none'],
        ['files left under the note: swept first, then the note cleared', false, true, true, true, 'recover over merge compile|pending'],
        ['nothing there: only what the last process did not compile', false, false, false, false, 'merge compile|none']
      ];
      const wrong: string[] = [];
      for (const r of rows) {
        const got = await started(r[1], r[2], r[3], r[4]);
        if (got !== r[5]) {
          wrong.push(`${r[0]}: ${got}`);
        }
      }
      expect(wrong.join('\n')).assertEqual('');
    });

    it('a_learning_left_is_merged_and_what_went_told_apart_from_what_could_not', 0, async () => {
      // [waits, how many went; undefined: the disk refused; -1: the keyboard is busy]
      const told = async (waits: boolean, went: number | undefined): Promise<string> => {
        const calls: string[] = [];
        const dropped = await mergeLeft({
          waits: () => waits,
          merge: async () => {
            calls.push('merge');
            if (went === -1) {
              throw new Error(KEYBOARD_BUSY);
            }
            return went;
          },
          warn: (e: Error) => {
            calls.push(e.message);
          }
        });
        return `${calls.join(' ')}|${dropped}`;
      };
      expect(await told(false, 3)).assertEqual('|0');
      expect(await told(true, 3)).assertEqual('merge|3');
      expect(await told(true, undefined)).assertEqual('merge|undefined');
      expect(await told(true, -1)).assertEqual('merge KeyboardBusy|0');
    });
  });
}
