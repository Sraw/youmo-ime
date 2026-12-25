import { describe, expect, it } from '@ohos/hypium';
import { ClipMarks, ClipRead, copiedAt, Copied, limitClips } from '../main/ets/common/ClipRead';

// a pasteboard that counts its copies, the switch and the grant, and what was kept and hinted at
class Board {
  copies: number = 1;
  copied: Copied = { text: 'abc' };
  allowed: boolean = true;
  shown: boolean = true;
  password: boolean = false;
  keeps: boolean = true;
  reads: number = 0;
  now: number = 1000;
  marks: ClipMarks = { offAt: 0 };
  onAt: number = 0;
  notes: number = 0;
  readonly did: string[] = [];
  readonly read: ClipRead = new ClipRead({
    allowed: () => this.allowed,
    copies: () => this.copies,
    read: async () => {
      this.reads++;
      return this.copied;
    },
    shown: () => this.shown,
    password: () => this.password,
    keep: (text: string) => {
      this.did.push(`keep ${text}`);
      return this.keeps ? 7 : undefined;
    },
    hint: (text: string, id: number | undefined, masked: boolean) => {
      this.did.push(`hint ${text} ${id ?? '-'}${masked ? ' masked' : ''}`);
    },
    recent: (at: number) => at >= 100,
    now: () => this.now,
    onAt: () => this.onAt,
    recall: () => ({ taken: this.marks.taken, offAt: this.marks.offAt, off: this.marks.off }),
    note: (marks: ClipMarks) => {
      this.notes++;
      this.marks = { taken: marks.taken, offAt: marks.offAt, off: marks.off };
    }
  });

  said(): string {
    return this.did.join('|');
  }
}

export default function clipReadTest() {
  describe('clipRead', () => {
    it('the_clips_over_the_limit_go_only_once_it_is_kept', 0, async () => {
      const did: string[] = [];
      await limitClips(async () => {
        await Promise.resolve();
        did.push('kept');
      }, () => did.push('trimmed'));
      expect(did.join()).assertEqual('kept,trimmed');
      let said = '';
      await limitClips(() => Promise.reject(new Error('disk full')), () => did.push('trimmed')).catch((e: Error) => {
        said = e.message;
      });
      expect(said).assertEqual('disk full');
      expect(did.join()).assertEqual('kept,trimmed');
    });

    it('aCopyWhileShownIsKeptAndHinted', 0, async () => {
      const b = new Board();
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc 7');
    });

    it('theSameCopyIsReadOnce', 0, async () => {
      const b = new Board();
      await b.read.look(false);
      await b.read.look(true);
      expect(b.reads).assertEqual(1);
      b.copies++;
      await b.read.look(false);
      expect(b.reads).assertEqual(2);
    });

    it('offOrNotGrantedNothingIsRead', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(true);
      expect(b.reads).assertEqual(0);
      expect(b.said()).assertEqual('');
    });

    // as Android, which heard nothing while the switch was off
    it('aCopyMadeWhileOffIsNotTakenInOnceOn', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.allowed = true;
      await b.read.look(false);
      expect(b.said()).assertEqual('');
      b.copies++;
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc 7');
    });

    // the keyboard never came up while it was off: the app's note of turning it on is what tells
    it('aCopyMadeBeforeTheAppTurnedItOnIsNotTakenIn', 0, async () => {
      const b = new Board();
      b.copied = { text: 'password', at: 900, stamp: 3 };
      b.onAt = 950;
      await b.read.look(true);
      expect(b.said()).assertEqual('');
      b.copies++;
      b.copied = { text: 'after', at: 960, stamp: 4 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep after|hint after 7');
    });

    it('aCopyThatCouldNotBeReadIsReadAtTheNextLook', 0, async () => {
      const b = new Board();
      const copied = b.copied;
      b.copied = {};
      await b.read.look(true);
      expect(b.said()).assertEqual('');
      b.copied = copied;
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc 7');
      await b.read.look(true);
      expect(b.reads).assertEqual(2);
    });

    it('oneNotReadAsTheSwitchComesOnIsStillNotTakenInAfter', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.allowed = true;
      b.copied = {};
      await b.read.look(false);
      b.copied = { text: 'password', stamp: 3 };
      await b.read.look(false);
      expect(b.reads).assertEqual(2);
      expect(b.said()).assertEqual('');
    });

    // a restore or the system's settings turned it on, and the app's page never told when
    it('turnedOnElsewhereACopyMadeWhileTheKeyboardWasDownIsNotTakenIn', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.copies++;
      b.copied = { text: 'password', at: 1050, stamp: 3 };
      b.allowed = true;
      b.now = 1100;
      await b.read.look(false);
      expect(b.reads).assertEqual(1);
      expect(b.said()).assertEqual('');
      b.copies++;
      b.copied = { text: 'after', at: 1150, stamp: 4 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep after|hint after 7');
    });

    it('turnedOnByTheAppsPageACopyMadeAfterIsTakenIn', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.onAt = 1060;
      b.copies++;
      b.copied = { text: 'after', at: 1070, stamp: 3 };
      b.allowed = true;
      b.now = 1100;
      await b.read.look(false);
      expect(b.said()).assertEqual('keep after|hint after 7');
    });

    // the pasteboard told no time: copied while it was off, as far as is known
    it('aCopyOfNoKnownTimeFoundAsItComesOnIsNotTakenIn', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.onAt = 1060;
      b.copies++;
      b.copied = { text: 'password', stamp: 3 };
      b.allowed = true;
      b.now = 1100;
      await b.read.look(true);
      expect(b.reads).assertEqual(1);
      const next = new Board();
      next.marks = b.marks;
      next.copied = b.copied;
      await next.read.look(true);
      expect(`${b.said()}|${next.said()}`).assertEqual('|');
      b.copies++;
      b.copied = { text: 'after', stamp: 4 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep after|hint after 7');
    });

    // seen while off, with no copy after: read once as it comes on, so the next process knows it too
    it('aCopyOfNoKnownTimeSeenWhileOffIsNotTakenInByTheNextProcess', 0, async () => {
      const b = new Board();
      b.copied = { text: 'password', stamp: 3 };
      b.allowed = false;
      await b.read.look(true);
      b.allowed = true;
      await b.read.look(true);
      expect(b.reads).assertEqual(1);
      const next = new Board();
      next.marks = b.marks;
      next.copied = b.copied;
      await next.read.look(true);
      expect(`${b.said()}|${next.said()}`).assertEqual('|');
    });

    // seen while off and timed: read as it comes on, kept out by its time from before the off
    it('aTimedCopySeenWhileOffIsNotTakenInOnceOn', 0, async () => {
      const b = new Board();
      b.copied = { text: 'abc', at: 900, stamp: 2 };
      b.allowed = false;
      await b.read.look(false);
      b.allowed = true;
      await b.read.look(true);
      expect(b.reads).assertEqual(1);
      const next = new Board();
      next.marks = b.marks;
      next.copied = b.copied;
      await next.read.look(true);
      expect(`${b.said()}|${next.said()}`).assertEqual('|');
      b.copies++;
      b.copied = { text: 'after', at: 1100, stamp: 3 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep after|hint after 7');
    });

    // on by the app's page, off again, then on elsewhere: the app's note is older than the keyboard's off
    it('offAgainAfterTheAppsPageTurnedItOnItIsOffAnew', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.onAt = 1050;
      b.now = 1100;
      await b.read.look(false);
      expect(b.marks.offAt).assertEqual(1100);
      b.copies++;
      b.copied = { text: 'password', at: 1150, stamp: 3 };
      b.allowed = true;
      b.now = 1200;
      await b.read.look(false);
      expect(b.said()).assertEqual('');
    });

    it('offWithNoNewCopyTheMarksAreNotWrittenAgain', 0, async () => {
      const b = new Board();
      b.allowed = false;
      await b.read.look(false);
      b.now = 1100;
      await b.read.look(false);
      expect(b.notes).assertEqual(1);
      expect(b.marks.offAt).assertEqual(1000);
      b.copies++;
      b.now = 1200;
      await b.read.look(true);
      expect(b.notes).assertEqual(2);
      expect(b.marks.offAt).assertEqual(1200);
    });

    it('onShowingOnlyARecentCopyIsHinted', 0, async () => {
      const b = new Board();
      await b.read.look(false);
      expect(b.said()).assertEqual('keep abc');
      b.copies++;
      b.copied = { text: 'new', at: 150 };
      await b.read.look(false);
      expect(b.said()).assertEqual('keep abc|keep new|hint new 7');
      b.copies++;
      b.copied = { text: 'old', at: 50 };
      await b.read.look(false);
      expect(b.said()).assertEqual('keep abc|keep new|hint new 7|keep old');
    });

    // the pasteboard's service, gone idle and started again, counts from 0
    it('theSameCopyAfterTheCountStartsAgainIsNotTakenInTwice', 0, async () => {
      const b = new Board();
      b.copied = { text: 'abc', at: 150, stamp: 9 };
      await b.read.look(true);
      b.copies = 0;
      await b.read.look(false);
      expect(b.reads).assertEqual(2);
      expect(b.said()).assertEqual('keep abc|hint abc 7');
      b.copies = 1;
      b.copied = { text: 'abc', at: 160, stamp: 10 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc 7|keep abc|hint abc 7');
    });

    it('aCopyFromBeforeTheSwitchWasFoundOffIsNotTakenInWhenTheCountStartsAgain', 0, async () => {
      const b = new Board();
      b.copied = { text: 'off', at: 900, stamp: 3 };
      b.allowed = false;
      await b.read.look(true);
      b.allowed = true;
      b.copies = 0;
      await b.read.look(false);
      expect(b.said()).assertEqual('');
      b.copies = 1;
      b.copied = { text: 'on', at: 1100, stamp: 4 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep on|hint on 7');
    });

    it('theCopyTakenInBeforeTheProcessStartedAnewIsNotTakenInAgain', 0, async () => {
      const b = new Board();
      b.marks = { taken: 9, offAt: 0 };
      b.copied = { text: 'abc', at: 150, stamp: 9 };
      await b.read.look(false);
      expect(b.said()).assertEqual('');
      b.copies++;
      b.copied = { text: 'new', at: 160, stamp: 11 };
      await b.read.look(true);
      expect(b.said()).assertEqual('keep new|hint new 7');
      expect(b.marks.taken).assertEqual(11);
    });

    // the system stops the keyboard's process between the app's settings page and the field
    it('aCopyMadeWhileOffIsNotTakenInByTheNextProcess', 0, async () => {
      const b = new Board();
      b.copied = { text: 'off', at: 900, stamp: 3 };
      b.allowed = false;
      await b.read.look(true);
      const next = new Board();
      next.marks = b.marks;
      next.copied = b.copied;
      next.now = 1200;
      await next.read.look(false);
      expect(next.reads).assertEqual(1);
      expect(next.said()).assertEqual('');
    });

    it('readInAPasswordFieldItIsNotKeptAndShownAsDots', 0, async () => {
      const b = new Board();
      b.password = true;
      await b.read.look(true);
      expect(b.said()).assertEqual('hint abc - masked');
    });

    it('blankOrNoTextIsNothing', 0, async () => {
      const b = new Board();
      b.copied = { text: ' \n' };
      await b.read.look(true);
      b.copies++;
      b.copied = {};
      await b.read.look(true);
      expect(b.said()).assertEqual('');
    });

    it('notKeptItIsStillHintedWithoutAnId', 0, async () => {
      const b = new Board();
      b.keeps = false;
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc -');
    });

    it('goneDownBeforeTheReadEndedItIsKeptNotHinted', 0, async () => {
      const b = new Board();
      b.shown = false;
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc');
    });
  });

  // PasteDataProperty.timestamp: wall-clock ms, or ns since boot less the time asleep
  describe('copiedAt', () => {
    it('readAsWallClockOrNsSinceBootOrNotKnown', 0, () => {
      const now = 1796000000000;
      const rows: [string, number, number, number, number | undefined][] = [
        ['wall-clock since the boot, as it is', now - 5000, 6e11, 600000, now - 5000],
        ['wall-clock a little past now, as it is', now + 30000, 6e11, 600000, now + 30000],
        ['ns since boot, five minutes awake', 2.9e11, 3e11, 300000, now - 10000],
        ['ns since boot, thirty minutes awake: near now as ms', 1.79e12, 1.8e12, 1800000, now - 10000],
        ['two hours since boot, half of one awake: wall-clock', now - 3600000, 1.8e12, 7200000, now - 3600000],
        ['two hours since boot, half of one awake: ns', 1.79e12, 1.8e12, 7200000, now - 10000],
        ['none', 0, 6e11, 600000, undefined],
        ['ns past the time awake', 5e11, 3e11, 300000, undefined],
        ['from before the clock went back five minutes, over half an hour awake: not ns', now + 300000, 1.9e12, 1900000,
          undefined]
      ];
      const wrong = rows.map((r: [string, number, number, number, number | undefined]) => {
        const got = copiedAt(r[1], now, r[2], r[3]);
        return got === r[4] ? '' : `${r[0]}: ${got}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });
  });
}
