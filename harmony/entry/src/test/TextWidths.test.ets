import { describe, expect, it } from '@ohos/hypium';
import { TextWidths } from '../main/ets/ime/TextWidths';

export default function textWidthsTest() {
  describe('TextWidths', () => {
    it('aTextIsMeasuredOnceInEachFontAndAnewOnceCleared', 0, () => {
      const widths = new TextWidths();
      let asked = 0;
      const of = (text: string, font: string): number => widths.of(text, font, () => ++asked);
      expect([of('是', '400'), of('是', '400'), of('是', '700'), of('事', '400'), of('是', '400')].join()).assertEqual('1,1,2,3,1');
      widths.clear();
      expect(of('是', '400')).assertEqual(4);
    });
    it('itHoldsOnlySoMany', 0, () => {
      const widths = new TextWidths();
      let asked = 0;
      for (let i = 0; i <= 2000; i++) {
        widths.of(`${i}`, '', () => ++asked);
      }
      widths.of('0', '', () => ++asked);
      expect(asked).assertEqual(2002);
    });
  });
}
