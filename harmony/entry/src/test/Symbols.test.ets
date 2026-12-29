import { describe, expect, it } from '@ohos/hypium';
import { RECENT, RecentItems, SYMBOLS, SymbolCategory, SymbolPanel, SymbolPrefs, SymbolStore, cellsOf } from '../main/ets/ime/Symbols';

class MemoryPrefs implements SymbolPrefs {
  readonly values: Map<string, string> = new Map();
  saves: number = 0;

  get(key: string): string {
    return this.values.get(key) ?? '';
  }

  save(values: [string, string][]): void {
    values.forEach((v: [string, string]) => this.values.set(v[0], v[1]));
    this.saves++;
  }
}

class Files {
  readonly files: Map<string, MemoryPrefs> = new Map();
  locked: boolean = false;

  open(name: string): SymbolPrefs {
    if (this.locked) {
      throw new Error('el2 is not there before the first unlock');
    }
    let f = this.files.get(name);
    if (f === undefined) {
      f = new MemoryPrefs();
      this.files.set(name, f);
    }
    return f;
  }
}

export default function symbolsTest() {
  describe('RecentItems', () => {
    // ime-core RecentItemsTest's
    it('the_newest_first_each_once', 0, () => {
      const r = new RecentItems(12);
      r.use('，', 1, true);
      r.use('。', 2, true);
      r.use('，', 3, true);
      expect(r.shown(true).join(' ')).assertEqual('， 。');
      expect(r.stored().join(' ')).assertEqual('。 ，');
    });

    it('the_oldest_go_past_the_limit', 0, () => {
      const r = new RecentItems(3);
      ['a', 'b', 'c', 'd'].forEach((t: string, i: number) => r.use(t, i, true));
      expect(r.shown(true).join('')).assertEqual('dcb');
    });

    it('without_the_habits_setting_nothing_is_kept_nor_shown', 0, () => {
      const r = new RecentItems(12);
      expect(r.use('a', 1, false)).assertFalse();
      r.use('b', 2, true);
      expect(r.shown(false).length).assertEqual(0);
    });

    it('loads_what_was_stored_its_times_or_none', 0, () => {
      const r = new RecentItems(2);
      r.load(['a', 'b', 'c'], [1, 2, 3]);
      expect(r.stored().join('')).assertEqual('bc');
      expect(r.storedTimes().join(',')).assertEqual('2,3');
      r.load(['a'], []);
      expect(r.storedTimes().join(',')).assertEqual('0');
    });
  });

  describe('SymbolPanel', () => {
    // ime-core SymbolPanelTest's
    it('never_picked_it_opens_on_the_recent_unless_empty', 0, () => {
      const p = new SymbolPanel(10, undefined);
      p.open(true);
      expect(p.selected).assertEqual(1);
      p.open(false);
      expect(p.selected).assertEqual(RECENT);
    });

    it('picked_it_opens_where_it_was_left', 0, () => {
      const p = new SymbolPanel(10, undefined);
      p.select(4);
      p.open(false);
      expect(p.selected).assertEqual(4);
      expect(new SymbolPanel(10, 4).selected).assertEqual(4);
      // remembered out of range: the first
      expect(new SymbolPanel(10, 12).selected).assertEqual(1);
    });

    it('an_empty_recent_is_not_shown_nor_opened_on', 0, () => {
      const p = new SymbolPanel(10, RECENT);
      expect(p.shows(RECENT, true)).assertFalse();
      p.open(true);
      expect(p.selected).assertEqual(1);
    });
  });

  describe('AddressPieces', () => {
    // PickerDataTest's
    it('whole_pieces_then_marks_half_width_after_english', 0, () => {
      const ids = SYMBOLS.map((c: SymbolCategory) => c.id);
      expect(ids.indexOf('url')).assertEqual(ids.indexOf('ascii') + 1);
      const pieces = SYMBOLS[ids.indexOf('url')].symbols;
      expect(pieces.join(' ')).assertEqual(
        'www. https:// http:// .com .cn .com.cn .net .org .edu.cn .gov.cn .io .ai .app .dev .cc .top .me .tv .xyz .html ' +
        '@qq.com @163.com @gmail.com @outlook.com / . : - _ ~ ? & = # % @ +');
      expect(/^[!-~]+$/.test(pieces.join(''))).assertTrue();
    });

    it('only_the_long_ones_take_two_cells', 0, () => {
      const wide: string[] = [];
      SYMBOLS.forEach((c: SymbolCategory) => wide.push(...c.symbols.filter((s: string) => cellsOf(s) > 1)));
      expect(wide.join(' ')).assertEqual('https:// @163.com @gmail.com @outlook.com');
    });

    it('kept_whole_in_the_recently_used_and_the_category_by_its_id', 0, () => {
      const files = new Files();
      const s = SymbolStore.open((n: string) => files.open(n));
      s.use('.com', true);
      s.use('https://', true);
      s.pick('url');
      const again = SymbolStore.open((n: string) => files.open(n));
      expect(again.recent.shown(true).join(' ')).assertEqual('https:// .com');
      expect(again.picked()).assertEqual('url');
    });
  });

  describe('SymbolStore', () => {
    it('a_digit_is_not_kept', 0, () => {
      const files = new Files();
      const s = SymbolStore.open((n: string) => files.open(n));
      s.use('1', true);
      s.use('１', true);
      s.use('、', true);
      expect(s.recent.shown(true).join('')).assertEqual('、');
    });

    it('a_clear_empties_the_recently_used_on_disk_and_keeps_the_category', 0, () => {
      const files = new Files();
      const s = SymbolStore.open((n: string) => files.open(n));
      s.use('、', true);
      s.pick('math');
      s.clearRecent();
      expect(s.recent.shown(true).length).assertEqual(0);
      const again = SymbolStore.open((n: string) => files.open(n));
      expect(again.recent.shown(true).length).assertEqual(0);
      expect(again.picked()).assertEqual('math');
    });

    it('a_clear_empties_a_store_already_open_which_does_not_write_its_old_ones_back', 0, () => {
      const files = new Files();
      const s = SymbolStore.open((n: string) => files.open(n));
      s.use('、', true);
      SymbolStore.clear((n: string) => files.open(n));
      expect(s.shown(true).length).assertEqual(0);
      s.use('。', true);
      SymbolStore.clear((n: string) => files.open(n));
      s.use('！', true);
      expect(SymbolStore.open((n: string) => files.open(n)).shown(true).join('')).assertEqual('！');
      // a store in memory alone, whose symbols the files are given
      files.locked = true;
      const early = SymbolStore.open((n: string) => files.open(n));
      early.use('？', true);
      files.locked = false;
      SymbolStore.clear((n: string) => files.open(n));
      expect(SymbolStore.open((n: string) => files.open(n), early).shown(true).length).assertEqual(0);
    });

    it('a_clear_from_a_time_keeps_what_was_used_before_it_on_disk_and_in_a_store_open', 0, () => {
      const files = new Files();
      const emoji: string[] = [];
      for (let i = 0; i < 15; i++) {
        emoji.push(`e${i}`);
      }
      const old = files.open('picker_recently_used');
      old.save([['symbol', '["@","#"]'], ['symbol.times', '[1000,2000]'], ['emoji', JSON.stringify(emoji)],
        ['emoji.times', JSON.stringify(emoji.map((e: string, i: number) => i))], ['emoticon', '["^_^"]']]);
      const s = SymbolStore.open((n: string) => files.open(n));
      SymbolStore.clear((n: string) => files.open(n), 2000);
      expect(s.shown(true).join('')).assertEqual('@');
      s.use('、', true);
      expect(SymbolStore.open((n: string) => files.open(n)).shown(true).join('')).assertEqual('、@');
      // more than the symbols' limit; without times, of long ago
      expect(SymbolStore.open((n: string) => files.open(n), undefined, 'emoji', 21).shown(true).length).assertEqual(15);
      expect(SymbolStore.open((n: string) => files.open(n), undefined, 'emoticon').shown(true).join('')).assertEqual('^_^');
      // two clears unseen: the earlier time is what counts
      SymbolStore.clear((n: string) => files.open(n), 1000);
      SymbolStore.clear((n: string) => files.open(n), 5000);
      expect(s.shown(true).length).assertEqual(0);
    });

    it('before_the_first_unlock_it_is_memorys_and_the_files_get_it_after', 0, () => {
      const files = new Files();
      files.locked = true;
      const early = SymbolStore.open((n: string) => files.open(n));
      expect(early.onDisk()).assertFalse();
      early.use('、', true);
      early.pick('math');
      expect(early.recent.shown(true).join('')).assertEqual('、');
      expect(early.picked()).assertEqual('math');
      files.locked = false;
      const later = SymbolStore.open((n: string) => files.open(n), early);
      expect(later.onDisk()).assertTrue();
      expect(later.recent.shown(true).join('')).assertEqual('、');
      expect(later.picked()).assertEqual('math');
      // and on disk: a store opened afresh reads them
      const again = SymbolStore.open((n: string) => files.open(n));
      expect(again.recent.shown(true).join('')).assertEqual('、');
      expect(again.picked()).assertEqual('math');
    });
  });
}
