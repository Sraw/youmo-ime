import { describe, expect, it } from '@ohos/hypium';
import { ClipMarks, ClipRead, Copied } from '../main/ets/common/ClipRead';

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
    recall: () => ({ taken: this.marks.taken, offAt: this.marks.offAt }),
    note: (marks: ClipMarks) => {
      this.marks = { taken: marks.taken, offAt: marks.offAt };
    }
  });

  said(): string {
    return this.did.join('|');
  }
}

export default function clipReadTest() {
  describe('clipRead', () => {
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
      expect(b.reads).assertEqual(0);
      b.copies++;
      await b.read.look(true);
      expect(b.said()).assertEqual('keep abc|hint abc 7');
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
}
