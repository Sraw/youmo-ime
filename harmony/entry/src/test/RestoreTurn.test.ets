import { describe, expect, it } from '@ohos/hypium';
import type { BackupPending } from 'libyoumo_ohos.so';
import { busyText, KEYBOARD_BUSY } from '../main/ets/common/BackupTexts';
import { RestoreTurn, REVERT, TurnDoors } from '../main/ets/common/RestoreTurn';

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
      over: () => this.call('over', () => {
        this.restoring = this.committed;
      }),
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
      warn: () => {}
    };
  }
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
  });
}
