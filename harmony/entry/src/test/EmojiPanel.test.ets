import { describe, expect, it } from '@ohos/hypium';
import { PanelRow, panelBoard, rowsOf, startOf, withPanel } from '../main/ets/ime/EmojiData';

export default function emojiPanelTest() {
  describe('EmojiPanel', () => {
    it('the_sections_are_rows_under_headers_and_an_empty_one_has_none', 0, () => {
      const rows = rowsOf(['最近', '笑', '人'], [[], ['a', 'b', 'c'], ['d']], 2);
      expect(rows.map((r: PanelRow) => r.header.length > 0 ? `#${r.header}` : r.cells.join('')).join(' ')).assertEqual('#笑 ab c #人 d');
      expect(startOf(rows, 0)).assertEqual(0);
      expect(startOf(rows, 2)).assertEqual(3);
      // the last one empty: where the last with something in it starts
      expect(startOf(rowsOf(['x', 'y'], [['a'], []], 2), 1)).assertEqual(0);
      expect(startOf([], 1)).assertEqual(0);
    });

    it('a_key_names_its_panel_and_the_panels_place_is_put_over_the_keys', 0, () => {
      expect(panelBoard('picker:')).assertEqual('Emoji');
      expect(panelBoard('emoji-search:on')).assertEqual('EmojiSearch');
      expect(panelBoard('layout:Text')).assertUndefined();
      expect(withPanel('EmojiSearch', '<keyboard>\n  <row>a</row>\n  <row>b</row>').split('<row height="1">').length).assertEqual(2);
    });
  });
}
