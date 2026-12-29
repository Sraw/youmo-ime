import { describe, expect, it } from '@ohos/hypium';
import { SwipeEditorState, SwipeMenuGrid } from 'libyoumo_ohos.so';
import { menuCrop, menuItemAt, menuLine, menuOrder, menuSpot, StageBox } from '../main/ets/common/MenuStageRules';

// 九键 5 in a short form: # over K 5 l, keys 100 × 40, the key under 5
const GRID: SwipeMenuGrid = { left: 400, top: 200, rows: [[0, 1, 2], [-1, 3, -1]], itemRows: [2, 2, 2, 1], itemPlaces: [1, 2, 3, 2] };

function editor(selected: number): SwipeEditorState {
  return {
    items: [{ text: 'K', command: '', mark: '' }, { text: '5', command: '', mark: '' }, { text: 'l', command: '', mark: '' },
      { text: '.', command: '', mark: 'r' }],
    first: 1, under: 1, selected: selected, canMakeFirst: false, canLeft: false, canRight: false, canDelete: false, canVariables: false, canAsIs: false, canPress: false, max: 16
  };
}

export default function menuStageTest() {
  describe('MenuStage', () => {
    it('theItemsAreWhereThePopupHasThem', 0, () => {
      const c = menuCrop(GRID, 100, 40, new StageBox(500, 290, 600, 400), 1000, 700, 10);
      expect(c.scale).assertEqual(1);
      // the key in the middle
      expect(c.left).assertEqual(200);
      expect(c.top).assertEqual(190);
      expect(c.height).assertEqual(220);
      expect(menuItemAt(c.items, 350, 30)).assertEqual(3);
      expect(menuItemAt(c.items, 250, 70)).assertEqual(0);
      expect(menuItemAt(c.items, 450, 70)).assertEqual(2);
      // an empty place, the key
      expect(menuItemAt(c.items, 250, 30)).assertEqual(-1);
      expect(menuItemAt(c.items, 350, 150)).assertEqual(-1);
    })

    it('aNarrowPageHasAllOfThePopup', 0, () => {
      const c = menuCrop(GRID, 100, 40, new StageBox(500, 290, 600, 400), 1000, 240, 10);
      expect(c.scale).assertEqual(0.75);
      c.items.forEach((b: StageBox) => expect(b.left >= 0 && b.right <= 240 && b.top >= 0).assertTrue());
    })

    it('aKeyByTheEdgeIsCroppedAtTheBoards', 0, () => {
      const grid: SwipeMenuGrid = { left: 0, top: 200, rows: [[0, 1]], itemRows: [1, 1], itemPlaces: [1, 2] };
      const c = menuCrop(grid, 100, 40, new StageBox(0, 250, 100, 400), 1000, 700, 10);
      expect(c.left).assertEqual(-10);
      expect(c.items[0].left).assertEqual(10);
    })

    it('eachIsSaidWithItsPlace', 0, () => {
      expect(menuSpot(editor(-1), 1, GRID)).assertEqual('5，第 2 行，左起第 2 个，首选');
      expect(menuSpot(editor(-1), 3, GRID)).assertEqual('.，原样，第 1 行，左起第 2 个');
    })

    it('theReaderGoesRowByRowFromTheTop', 0, () => {
      expect(JSON.stringify(menuOrder(GRID))).assertEqual('[3,0,1,2]');
    })

    it('theLineSaysWhatADragDoes', 0, () => {
      expect(menuLine(editor(-1), false)).assertEqual('和键盘上弹出的一样排，手指下的是首选');
      expect(menuLine(editor(1), false)).assertEqual('和键盘上弹出的一样排，手指下的是首选');
      expect(menuLine(editor(0), false)).assertEqual('选中了「K」。按住它拖到别的字上，两个字换位置');
      const none = editor(-1);
      none.first = -1;
      none.under = 2;
      expect(menuLine(none, false)).assertEqual('松手打出 l，未设首选');
      none.items = [];
      none.under = -1;
      expect(menuLine(none, false)).assertEqual('');
      expect(menuLine(editor(0), true)).assertEqual('字母和数字在最下面一行，符号在上面');
    })
  })
}
