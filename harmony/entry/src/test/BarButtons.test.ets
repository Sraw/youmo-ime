import { describe, expect, it } from '@ohos/hypium';
import { BAR_HEADINGS, BAR_NAMES, BarRow, moved } from '../main/ets/common/BarButtons';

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

    it('a_heading_never_moves', 0, () => {
      const page = rows('|left |toolbar clipboard |right hide');
      expect(said(moved(page, 1, 0))).assertEqual(said(page));
      expect(said(moved(page, 3, 4))).assertEqual(said(page));
    });

    it('the_globe_and_the_three_places_have_names', 0, () => {
      expect(BAR_NAMES.get('globe')).assertEqual('切换输入法');
      expect(Array.from(BAR_HEADINGS.keys()).join(' ')).assertEqual('|left |toolbar |right');
    });
  });
}
