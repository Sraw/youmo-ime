import { describe, expect, it } from '@ohos/hypium';
import { goneSaid, ListUndo, turnedBack, UndoOffer } from '../main/ets/common/ListUndo';

interface Row {
  key: string;
  value: string;
}

const keyOf = (r: Row): string => r.key;

function rows(said: string): Row[] {
  return said.length === 0 ? [] : said.split(' ').map((s: string): Row => ({ key: s.split('=')[0], value: s.split('=')[1] ?? '' }));
}

function said(list: Row[]): string {
  return list.map((r: Row) => r.value.length > 0 ? `${r.key}=${r.value}` : r.key).join(' ');
}

function settled(): Promise<void> {
  return new Promise<void>((r: () => void) => setTimeout(r, 0));
}

// a page over a file another page or process may write
class Page {
  file: Row[];
  shown: Row[];
  offered: string = '';
  reads: boolean = true;
  keeps: boolean = true;
  readonly offer: UndoOffer = new UndoOffer((s: string) => {
    this.offered = s;
  });
  readonly undo: ListUndo<Row> = new ListUndo<Row>({
    list: () => this.shown.slice(),
    reread: () => {
      if (this.reads) {
        this.shown = this.file.slice();
      }
      return this.reads;
    },
    save: (list: Row[]) => {
      if (this.keeps) {
        this.file = list;
        this.shown = list;
      }
      return Promise.resolve(this.keeps);
    }
  }, this.offer, keyOf);

  constructor(list: string) {
    this.file = rows(list);
    this.shown = rows(list);
  }
}

export default function listUndoTest() {
  describe('listUndo', () => {
    // @Uat("WD-129") @Uat("WD-130")
    it('onlyTheChangeItselfIsTurnedBack', 0, () => {
      const back = (before: string, after: string, now: string): string => said(turnedBack(rows(before), rows(after), rows(now), keyOf));
      // a deletion: each at its place again
      expect(back('a b c d', 'a c', 'a c')).assertEqual('a b c d');
      // an import that added d and changed b
      expect(back('a b=1', 'a b=2 d', 'a b=2 d')).assertEqual('a b=1');
      // meanwhile: e added, a deleted, the b it changed edited once more; c is third again
      expect(back('a b=1 c', 'a b=2 d', 'b=3 d e')).assertEqual('b=3 e c');
      // one deleted and added anew since is left as it is
      expect(back('a b=1', 'a', 'a b=9')).assertEqual('a b=9');
      // two alike
      expect(back('a a b', 'a b', 'a b')).assertEqual('a a b');
    });

    it('aDeletionIsTakenBackOnTheFileAsItIsNow', 0, async () => {
      const p = new Page('a b c');
      await p.undo.change(rows('c'), goneSaid(2));
      expect(p.offered).assertEqual('已删掉 2 个');
      p.file = rows('c d');
      p.offer.take();
      await settled();
      expect(said(p.file)).assertEqual('a b c d');
      expect(p.offered).assertEqual('');
      // taken once
      p.offer.take();
      expect(said(p.file)).assertEqual('a b c d');
    });

    it('whatWasNotKeptIsNotOfferedAndAnUndoNotKeptIsOfferedAgain', 0, async () => {
      const p = new Page('a b');
      p.keeps = false;
      await p.undo.change(rows('a'), goneSaid(1));
      expect(p.offered).assertEqual('');
      p.keeps = true;
      await p.undo.change(rows('a'), goneSaid(1));
      p.reads = false;
      p.offer.take();
      expect(p.offered).assertEqual('已删掉 1 个');
      p.reads = true;
      p.keeps = false;
      p.offer.take();
      await settled();
      expect(p.offered).assertEqual('已删掉 1 个');
      p.keeps = true;
      p.offer.take();
      await settled();
      expect(said(p.file)).assertEqual('a b');
    });

    it('anOlderOfferDoesNotDropTheNextOne', 0, () => {
      let shown = '';
      const o = new UndoOffer((s: string) => {
        shown = s;
      });
      const first = o.show('一', () => true);
      o.show('二', () => true);
      o.drop(first);
      expect(shown).assertEqual('二');
      o.drop();
      expect(shown).assertEqual('');
    });
  });
}
