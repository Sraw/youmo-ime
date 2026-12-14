import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';

export default function typingHarnessTest() {
  describe('TypingHarness', () => {
    // the keys tapped through the scene, the real engine and text pack, the words into the field
    it('nihaoTypesNiHao', 0, async () => harnessCase('TypingHarness/nihaoTypesNiHao', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const text = field.text;
      h.close();
      expect(text).assertEqual('你好');
    }));
  });
}
