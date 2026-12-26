import { describe, expect, it } from '@ohos/hypium';
import { choiceUnder, PanelRow, panelBoard, rowsOf, startOf, withPanel } from '../main/ets/ime/EmojiData';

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
      expect(panelBoard('picker:', 'Emoji')).assertEqual('Emoji');
      expect(panelBoard('picker:', 'Emoticon')).assertEqual('Emoticon');
      expect(panelBoard('picker:Emoji', 'Emoticon')).assertEqual('Emoji');
      expect(panelBoard('emoji-search:off', 'Emoticon')).assertEqual('Emoji');
      expect(panelBoard('emoji-search:on', 'Emoji')).assertEqual('EmojiSearch');
      expect(panelBoard('layout:Text', 'Emoji')).assertUndefined();
      expect(withPanel('EmojiSearch', '<keyboard>\n  <row>a</row>\n  <row>b</row>').split('<row height="1">').length).assertEqual(2);
    });

    it('a_slide_over_the_tones_picks_the_one_under_the_finger_either_way', 0, () => {
      // centred and wrapped: three in a row from x 100, two more under them
      const spots = [[124, 20], [172, 20], [220, 20], [148, 68], [196, 68]];
      expect(choiceUnder(spots, 5, 210, 25)).assertEqual(2);
      // left of where it was held picks one to the left, not further right
      expect(choiceUnder(spots, 5, 90, 20)).assertEqual(0);
      expect(choiceUnder(spots, 5, 190, 70)).assertEqual(4);
      // not all laid out yet
      expect(choiceUnder(spots.slice(0, 2), 5, 124, 20)).assertEqual(-1);
      expect(choiceUnder([], 0, 0, 0)).assertEqual(-1);
    });
  });
}
