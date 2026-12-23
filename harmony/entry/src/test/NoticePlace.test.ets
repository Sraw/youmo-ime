import { describe, expect, it } from '@ohos/hypium';
import { drawnPart, drawnRegion, hitCell, labelAlone, noticeRegion, stripRegion } from '../main/ets/ime/NoticePlace';

export default function noticePlaceTest() {
  describe('NoticePlace', () => {
    it('a_label_is_the_strip_with_no_code', 0, () => {
      expect(labelAlone('文字包还没准备好', '', '')).assertTrue();
      expect(labelAlone('', '拼', '')).assertTrue();
      expect(labelAlone('', '快速', 'rq')).assertFalse();
      expect(labelAlone('', '', 'ni|')).assertFalse();
      expect(labelAlone('', '', '')).assertFalse();
    });

    it('the_places_that_take_touches_go_with_a_keyboard_at_a_side', 0, () => {
      expect(JSON.stringify(noticeRegion(3, 300, 40, 32, 200, 40))).assertEqual('{"left":420,"top":96,"width":600,"height":120}');
      expect(noticeRegion(3, 0, 16, -0.4, 100, 72).top).assertEqual(0);
      // a notice the panel's top cuts takes touches only where it is seen
      expect(JSON.stringify(noticeRegion(3, 0, 16, -8, 100, 40))).assertEqual('{"left":48,"top":0,"width":300,"height":96}');
      expect(JSON.stringify(stripRegion(3, 300, 168, 50, 24, 900))).assertEqual('{"left":300,"top":168,"width":216,"height":72}');
      expect(stripRegion(3, 0, 168, 390, 24, 900).width).assertEqual(900);
    });

    it('a_pet_takes_touches_where_it_draws', 0, () => {
      const part = drawnPart((x: number, y: number) => x > 96 && y > 96, 192, 12);
      expect(part.join()).assertEqual('0.5,0.5,1,1');
      expect(JSON.stringify(drawnRegion(part, 700, 100, 192, 192))).assertEqual('{"left":796,"top":196,"width":96,"height":96}');
      expect(drawnPart(() => false, 192, 12).join()).assertEqual('0,0,1,1');
    });

    // cells of another size than Rust's miss what is drawn at the edges, most at the far one
    it('a_pets_cells_are_rusts_at_any_density', 0, () => {
      expect([2, 2.625, 2.875, 3.125, 3.25, 3.4, 0.1].map(hitCell).join()).assertEqual('8,11,12,13,13,14,1');
      const density = 3.4;
      const cell = 14;
      const size = Math.round(64 * density);
      const far = Math.floor((size - 1) / cell);
      const drawn = (x: number, y: number): boolean => Math.floor(x / cell) === far && Math.floor(y / cell) === far;
      const box = drawnRegion(drawnPart(drawn, size, hitCell(density)), 0, 0, size, size);
      expect(box.left <= far * cell && box.left + box.width === size).assertTrue();
      expect(box.width <= cell + 1).assertTrue();
    });
  });
}
