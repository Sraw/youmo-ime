import { describe, expect, it } from '@ohos/hypium';
import type { BarItem } from 'libyoumo_ohos.so';
import { arranged, BarRow, listed, moved } from '../main/ets/common/BarButtons';

function item(key: string, pinned: boolean, shown: boolean = true): BarItem {
  return { button: { key: key, icon: key }, shown: shown, pinned: pinned };
}

const ITEMS: BarItem[] = [item('undo', false), item('theme', false, false), item('emoji', true), item('redo', true), item('hide', true)];

function said(items: BarItem[]): string {
  return items.map((i: BarItem) => `${i.pinned ? '|' : ''}${i.shown ? '' : '-'}${i.button.key}`).join(' ');
}

export default function barButtonsTest() {
  describe('BarButtons', () => {
    it('only_the_buttons_that_work_are_listed_about_the_divider', 0, () => {
      expect(listed(ITEMS).map((r: BarRow) => r.key).join(',')).assertEqual('theme,,emoji,hide');
      expect(said(arranged(ITEMS, listed(ITEMS)))).assertEqual(said(ITEMS));
      expect(listed([item('voice', true)]).map((r: BarRow) => r.key).join(',')).assertEqual(',voice');
    });

    it('a_button_moved_or_turned_leaves_the_others_where_they_were', 0, () => {
      expect(said(arranged(ITEMS, moved(listed(ITEMS), 3, 2)))).assertEqual('undo -theme |hide |redo |emoji');
      // over the divider
      expect(said(arranged(ITEMS, moved(listed(ITEMS), 2, 1)))).assertEqual('undo -theme emoji |hide |redo');
      expect(said(arranged(ITEMS, [new BarRow('theme', true), new BarRow('', true), new BarRow('emoji', false), new BarRow('hide', true)])))
        .assertEqual('undo theme |-emoji |redo |hide');
    });
  });
}
