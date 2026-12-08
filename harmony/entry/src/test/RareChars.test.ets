import { describe, expect, it } from '@ohos/hypium';
import {
  grouped, RARE_CHARS, rareChanged, RareDrag, RareEdited, RareFile, rareFoundSaid, rareLetterAt, rareNotes, RareRowItem, RareSaves, RareStore
} from '../main/ets/common/RareChars';

function row(cell: number, title: string = ''): RareRowItem {
  return { cell: cell, title: title, level: '', count: 0 };
}

// a page whose changes are words, its file them joined
class Page implements RareEdited {
  made: string[] = [];

  changes(): number {
    return this.made.length;
  }

  updated(file: string): string {
    return file + this.made.join('');
  }

  saved(file: string, sent: number): void {
    this.made = this.made.slice(sent);
  }
}

class Store implements RareStore {
  file: RareFile = { rareChars: '', rareCharsOk: true };
  fails: boolean = false;
  puts: string[] = [];

  read(): RareFile {
    return this.file;
  }

  async put(key: string, value: string): Promise<void> {
    if (this.fails) {
      throw new Error('full');
    }
    this.puts.push(`${key}=${value}`);
    this.file = { rareChars: value, rareCharsOk: true };
    await Promise.resolve();
  }
}

async function failed(saving: Promise<void>): Promise<boolean> {
  try {
    await saving;
    return false;
  } catch (e) {
    return true;
  }
}

export default function rareCharsTest() {
  describe('rareChars', () => {
    it('what_the_page_says', 0, () => {
      expect([0, 999, 1000, 1234567].map(grouped).join(' ')).assertEqual('0 999 1,000 1,234,567');
      expect(rareChanged(3, 1203)).assertEqual('已屏蔽 1,200 个字');
      expect(rareChanged(3, 1)).assertEqual('已放行 2 个字');
      expect(rareChanged(3, 3)).assertEqual('');
      expect(rareNotes({ level: 'EXT', total: 9, held: 9, unread: 1200, undrawn: 2 }, true))
        .assertEqual('另有 1,200 个字没有读音数据，随本组一起屏蔽 / 放行\n2 个本机显示不了\n开关关着：只能看');
      expect(rareFoundSaid(' q ', { kind: 'rows', text: '', level: '', rows: [] })).assertEqual('没有读 q 的字');
      expect(rareFoundSaid('a', { kind: 'rows', text: '', level: '', rows: [row(1)] })).assertEqual('');
      expect(rareFoundSaid('𪚥', { kind: 'noCell', text: '𪚥', level: 'EXT', rows: [] }))
        .assertEqual('𪚥 不单列（没有读音数据，或本输入法打不出），随「扩展区」一起屏蔽 / 放行');
    });

    it('a_letter_missing_goes_to_the_one_before', 0, () => {
      const rows = [row(-1, 'B'), row(5), row(-1, 'D'), row(6), row(7), row(-1, 'X'), row(8)];
      expect(['A', 'B', 'C', 'D', 'W', 'Z'].map((l: string) => rareLetterAt(rows, l)).join()).assertEqual('0,0,0,2,2,5');
      expect(rareLetterAt([], 'A')).assertEqual(-1);
    });

    it('a_drag_sets_its_range_to_the_starts_opposite', 0, () => {
      const rows = [row(-1, 'A'), row(10), row(11), row(-1, 'B'), row(12), row(13)];
      const held = (cell: number): boolean => cell === 11 || cell === 13;
      const drag = new RareDrag(2, true);
      expect(drag.changes(rows, held).join()).assertEqual('11');
      drag.moveTo(5);
      expect(drag.target).assertFalse();
      expect(drag.changes(rows, held).join()).assertEqual('11,13');
      drag.moveTo(0);
      expect(drag.covers(1) && !drag.covers(4)).assertTrue();
      expect(drag.changes(rows, held).join()).assertEqual('11');
    });

    it('a_save_is_written_at_once_and_a_second_waits_for_it', 0, async () => {
      const store = new Store();
      const page = new Page();
      const saves = new RareSaves();
      await saves.save(store, page);
      expect(store.puts.length).assertEqual(0);
      page.made = ['a'];
      const first = saves.save(store, page);
      expect(store.puts.join()).assertEqual(`${RARE_CHARS}=a`);
      page.made.push('b');
      await Promise.all([first, saves.save(store, page)]);
      expect(store.file.rareChars).assertEqual('ab');
      expect(page.made.length).assertEqual(0);
    });

    it('a_file_not_read_is_not_written_and_the_changes_stay', 0, async () => {
      const store = new Store();
      const page = new Page();
      const saves = new RareSaves();
      page.made = ['a'];
      store.file = { rareChars: '', rareCharsOk: false };
      expect(await failed(saves.save(store, page))).assertTrue();
      store.file = { rareChars: 'x', rareCharsOk: true };
      store.fails = true;
      expect(await failed(saves.save(store, page))).assertTrue();
      expect(store.puts.length).assertEqual(0);
      store.fails = false;
      await saves.save(store, page);
      expect(store.file.rareChars).assertEqual('xa');
    });
  });
}
