import { describe, expect, it } from '@ohos/hypium';
import { dateText } from '../main/ets/common/Dates';

export default function datesTest() {
  describe('dates', () => {
    it('aMomentReadsInChineseWithTheYearOnlyWhenNotThisOne', 0, () => {
      const at = new Date(2026, 11, 16, 9, 5).getTime();
      expect(dateText(at, new Date(2026, 11, 18).getTime())).assertEqual('12月16日 09:05');
      expect(dateText(at, new Date(2027, 0, 2).getTime())).assertEqual('2026年12月16日 09:05');
    });
  });
}
