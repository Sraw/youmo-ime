import { describe, expect, it } from '@ohos/hypium';
import { labelAlone, noticeRegion, stripRegion } from '../main/ets/ime/NoticePlace';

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
  });
}
