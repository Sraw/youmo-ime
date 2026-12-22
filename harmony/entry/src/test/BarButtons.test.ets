import { describe, expect, it } from '@ohos/hypium';
import { BAR_CHOICES, BAR_HEADINGS, BAR_NAMES, barDone, BarRow, moved, movedBy } from '../main/ets/common/BarButtons';

function rows(keys: string): BarRow[] {
  return keys.split(' ').map((k: string) => new BarRow(k, true));
}

function said(rows: BarRow[]): string {
  return rows.map((r: BarRow) => r.key).join(' ');
}

export default function barButtonsTest() {
  describe('BarButtons', () => {
    it('a_button_moves_over_a_heading_into_the_next_place', 0, () => {
      const page = rows('|left |toolbar clipboard globe |right emoji hide');
      expect(said(moved(page, 2, 1))).assertEqual('|left clipboard |toolbar globe |right emoji hide');
      expect(said(moved(page, 5, 4))).assertEqual('|left |toolbar clipboard globe emoji |right hide');
      expect(said(moved(page, 6, 7))).assertEqual(said(page));
    });

    // the keyboard may have pinned one since the page was drawn: moved from where it is now
    it('a_button_moves_by_its_name_from_where_it_is', 0, () => {
      const page = rows('|left emoji |toolbar clipboard |right hide');
      expect(said(movedBy(page, 'clipboard', -1))).assertEqual('|left emoji clipboard |toolbar |right hide');
      expect(said(movedBy(page, 'clipboard', 1))).assertEqual('|left emoji |toolbar |right clipboard hide');
      for (const still of [movedBy(page, 'emoji', -1), movedBy(page, 'hide', 1), movedBy(page, 'globe', 1)]) {
        expect(said(still)).assertEqual(said(page));
      }
    });

    it('a_heading_never_moves', 0, () => {
      const page = rows('|left |toolbar clipboard |right hide');
      expect(said(moved(page, 1, 0))).assertEqual(said(page));
      expect(said(moved(page, 3, 4))).assertEqual(said(page));
    });

    // @Uat("TB-381")
    it('each_choice_says_what_it_did_and_which_button_went_to_the_panel', 0, () => {
      const choices = ['pin_left', 'pin_right', 'unpin', 'remove', 'settings', 'show'];
      expect(choices.map((c: string) => BAR_CHOICES.get(c)).join(' '))
        .assertEqual('固定到左侧 固定到右侧 取消固定 从工具栏移除 工具栏设置… 放到展开栏');
      expect(barDone('show')).assertEqual('已放到展开栏');
      expect(barDone('show', 'clipboard')).assertEqual('已放到展开栏，「剪贴板」挪到面板里了');
      expect(barDone('pin_left', 'clipboard')).assertEqual('已固定到左侧');
      expect(barDone('settings')).assertUndefined();
    });

    it('the_globe_and_the_three_places_have_names', 0, () => {
      expect(BAR_NAMES.get('globe')).assertEqual('切换输入法');
      expect(Array.from(BAR_HEADINGS.keys()).join(' ')).assertEqual('|left |toolbar |right');
    });
  });
}
