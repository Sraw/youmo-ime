import { describe, expect, it } from '@ohos/hypium';
import { ColumnPlaces, gapItem, inGap } from '../main/ets/ime/ColumnGap';

// a list 10 px above its face 200 px tall, 4 items of 50 px to a face
const LIST_TOP = 0;
const FACE_TOP = 10;
const TALL = 200;
const SHOW = 4;

export default function columnGapTest() {
  describe('columnGap', () => {
    it('aColumnMadeAnewStartsWhereItCameToRestAndAnotherFieldsAtItsFirst', 0, () => {
      const places = new ColumnPlaces();
      places.rested(0, 'number', 4);
      places.rested(-1, 'nine', 2);
      // the syllables, no list of the user's
      places.rested(-1, undefined, 3);
      places.rested(-1, '', 3);
      expect([places.first(0, 'number'), places.first(-1, 'nine'), places.first(-1, undefined), places.first(0, 'url'),
        places.first(1, 'number')].join()).assertEqual('4,2,0,0,0');
      places.toStart();
      expect(places.first(0, 'number') + places.first(-1, 'nine')).assertEqual(0);
    });
    it('aTapPicksTheItemInSight', 0, () => {
      // why, y from the list's top, list top, face top, scrolled by, items, the item picked (-1 none)
      const rows: [string, number, number, number, number, number, number][] = [
        ['the top gap unscrolled: item 0', 2, LIST_TOP, FACE_TOP, 0, 12, 0],
        ['the top gap scrolled to item 3 (150 px): item 3, the first in sight, not item 2 scrolled out above', 2,
          LIST_TOP, FACE_TOP, 150, 12, 3],
        ['the bottom gap scrolled to item 3: item 6, the last in sight, not item 7', FACE_TOP + TALL + 5, LIST_TOP,
          FACE_TOP, 150, 12, 6],
        ['the top gap, at rest a pixel short of item 3: still item 3', 2, LIST_TOP, FACE_TOP, 149.3, 12, 3],
        ['the bottom gap, at rest a pixel past item 3: still item 6', FACE_TOP + TALL + 5, LIST_TOP, FACE_TOP, 150.7, 12, 6],
        ['the blank face under two items in a face of four: none', FACE_TOP + 120, LIST_TOP, FACE_TOP, 0, 2, -1],
        ['the gap below a short column: none', FACE_TOP + TALL + 5, LIST_TOP, FACE_TOP, 0, 2, -1],
        ['an empty column: none', FACE_TOP + 5, LIST_TOP, FACE_TOP, 0, 0, -1],
        ['on the face unscrolled: the item under the finger', FACE_TOP + 60, LIST_TOP, FACE_TOP, 0, 12, 1],
        ['on the face scrolled to item 3: the item under the finger', FACE_TOP + 60, LIST_TOP, FACE_TOP, 150, 12, 4],
        ['a list not at 0 (top 40, face 50): read from the face, not the list', 60, 40, 50, 0, 12, 1]
      ];
      const wrong = rows.map((r: [string, number, number, number, number, number, number]) => {
        const got = gapItem(r[1], r[2], r[3], TALL, r[4], SHOW, r[5]);
        return got === r[6] ? '' : `${r[0]}: ${got}`;
      }).filter((w: string) => w.length > 0);
      expect(wrong.join('\n')).assertEqual('');
    });

    // the item scrolled into the gap is under the finger there, and would take the tap
    it('theGapsTapsAreTheColumnsNotAnItems', 0, () => {
      const at = [0, FACE_TOP - 1, FACE_TOP, FACE_TOP + TALL - 1, FACE_TOP + TALL, FACE_TOP + TALL + 9];
      expect(at.map((y: number) => inGap(y, LIST_TOP, FACE_TOP, TALL)).join()).assertEqual('true,true,false,false,true,true');
      expect(inGap(5, 40, 50, TALL)).assertTrue();
      expect(inGap(10, 40, 50, TALL)).assertFalse();
    });
  });
}
