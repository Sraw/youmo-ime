import { describe, expect, it } from '@ohos/hypium';
import { creditsOf, paragraphs } from '../main/ets/common/Credits';

export default function creditsTest() {
  describe('credits', () => {
    it('theListReadsInItsSections', 0, () => {
      const read = creditsOf('[{"title":"","credits":[{"name":"幽默输入法","licence":"LGPL","url":"https://a","text":"t"}]},{"title":"Rust 库","credits":[]}]');
      expect(read.map((s) => `${s.title}:${s.credits.length}`).join()).assertEqual(':1,Rust 库:0');
      expect(read[0].credits[0].name).assertEqual('幽默输入法');
    });

    it('aTextIsCutAtItsBlankLinesAndLosesNoWord', 0, () => {
      expect(paragraphs('MIT\r\n\r\n  Copyright\n  (c)\n \n\n\nend\n').join('|')).assertEqual('MIT|  Copyright\n  (c)|end');
      expect(paragraphs('').length).assertEqual(0);
    });
  });
}
