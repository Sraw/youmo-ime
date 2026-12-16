import { describe, expect, it } from '@ohos/hypium';
import { placeReadings } from '../main/ets/ime/ReadingLine';

// three characters 24 px wide, as ime-core's ReadingLineTest
const HAN: number[] = [24, 24, 24];

function gaps(lefts: (number | undefined)[], widths: number[]): number[] {
  const out: number[] = [];
  for (let i = 1; i < widths.length; i++) {
    out.push(lefts[i]! - lefts[i - 1]! - widths[i - 1]);
  }
  return out;
}

export default function readingLineTest() {
  describe('readingLine', () => {
    it('syllablesOfOneWidthStandEachOverItsCharacter', 0, () => {
      const p = placeReadings(HAN, [10, 10, 10], 3);
      expect(p.width).assertEqual(72);
      expect(p.textLeft).assertEqual(0);
      [12, 36, 60].forEach((c: number, i: number) => expect(Math.abs(p.lefts[i]! + 5 - c) < 1e-6).assertTrue());
    });
    // 候选词's hòu xuǎn cí: before, xuǎn touched hòu while cí stood far off
    it('narrowerThanTheCharactersTheGapIsTheSameAndEachNearItsCharacter', 0, () => {
      const widths = [20, 26, 10];
      const p = placeReadings(HAN, widths, 3.6);
      const g = gaps(p.lefts, widths);
      expect(Math.abs(g[0] - g[1]) < 1e-6).assertTrue();
      expect(g[0] >= 3.6).assertTrue();
      expect(p.width).assertEqual(72);
      [12, 36, 60].forEach((c: number, i: number) => expect(Math.abs(p.lefts[i]! + widths[i] / 2 - c) < 2).assertTrue());
    });
    // 后宣称's hòu xuǎn chēng: before, the characters parted under the wider syllables
    it('widerThanTheCharactersTheLineIsCentredAndTheWordWidensOnBothSides', 0, () => {
      const widths = [20, 26, 33];
      const p = placeReadings(HAN, widths, 3.6);
      const line = 79 + 2 * 3.6;
      expect(Math.abs(p.width - line) < 1e-6).assertTrue();
      expect(Math.abs(p.textLeft - (line - 72) / 2) < 1e-6).assertTrue();
      expect(Math.abs(p.lefts[0]!) < 1e-6).assertTrue();
      gaps(p.lefts, widths).forEach((g: number) => expect(Math.abs(g - 3.6) < 1e-6).assertTrue());
    });
    it('oneReadingIsCentredOverItsCharacterAndAWiderOneWidensIt', 0, () => {
      const narrow = placeReadings([24], [10], 3);
      expect(narrow.width).assertEqual(24);
      expect(narrow.lefts[0]).assertEqual(7);
      const wide = placeReadings([24], [40], 3);
      expect(wide.width).assertEqual(40);
      expect(wide.textLeft).assertEqual(8);
      expect(wide.lefts[0]).assertEqual(0);
    });
    // widths as a font measures them, where Kotlin's floats once put the line's bounds the wrong way round
    it('aLineWiderByAnyFractionStandsCentred', 0, () => {
      const cases: number[][] = [[24, 27.1], [21.265898, 28.517712], [104.44849, 190.26331]];
      cases.forEach((c: number[]) => {
        const p = placeReadings([c[0]], [c[1]], 3);
        expect(p.width).assertEqual(c[1]);
        expect(Math.abs(p.textLeft - (c[1] - c[0]) / 2) < 1e-6).assertTrue();
        expect(Math.abs(p.lefts[0]!) < 1e-6).assertTrue();
      });
    });
    it('aCharacterWithoutAReadingHasNoneAndTheLineStaysOverTheWord', 0, () => {
      const p = placeReadings([12, 24, 24], [0, 14, 30], 3);
      expect(p.lefts[0] === undefined).assertTrue();
      expect(p.lefts[1]! >= p.textLeft - 1e-6).assertTrue();
      expect(p.lefts[2]! + 30 <= p.width + 1e-6).assertTrue();
      const none = placeReadings([12, 12], [0, 0], 3);
      expect(none.width).assertEqual(24);
      expect(none.lefts.every((l: number | undefined) => l === undefined)).assertTrue();
    });
  });
}
