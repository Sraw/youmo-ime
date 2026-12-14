import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { inputMethodEngine } from '@kit.IMEKit';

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
    // the second case in the process: the engine opened again on its own files, the field the new one's
    it('aSecondCaseTypesAnew', 0, async () => harnessCase('TypingHarness/aSecondCaseTypesAnew', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('women');
      h.tap('space');
      h.settle();
      const text = field.text;
      const preedit = Typing.shown.preedit;
      h.close();
      expect(text).assertEqual('我们');
      expect(preedit).assertEqual('');
    }));
    // an app remaking its screen for a fold finishes and starts the same field again: the pinyin stays (Android's)
    // @Uat("LS-73")
    it('foldKeepsTheCodeForTheSameField', 0, async () => harnessCase('TypingHarness/foldKeepsTheCodeForTheSameField',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        Typing.resized();
        h.clock.advance(300);
        ImeEvents.inputStop();
        h.switchField(field);
        const kept = Typing.shown.preedit;
        h.tap('space');
        h.settle();
        const text = field.text;
        h.close();
        expect(kept.length > 0).assertTrue();
        expect(text).assertEqual('你好');
      }));
    // a fold tells more than one event: one after the app's stop, with no field, leaves the code for the field's return
    // @Uat("LS-73")
    it('aFoldsLaterEventKeepsTheCode', 0, async () => harnessCase('TypingHarness/aFoldsLaterEventKeepsTheCode',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        Typing.resized();
        h.clock.advance(300);
        ImeEvents.inputStop();
        Typing.resized();
        h.clock.advance(300);
        h.switchField(field);
        const kept = Typing.shown.preedit;
        h.tap('space');
        h.settle();
        const text = field.text;
        h.close();
        expect(kept.length > 0).assertTrue();
        expect(text).assertEqual('你好');
      }));
    // another field started after the fold (a web page's other box) takes the code away, as a finish would
    // @Uat("LS-73")
    it('foldThenAnotherFieldDropsTheCode', 0, async () => harnessCase('TypingHarness/foldThenAnotherFieldDropsTheCode',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        Typing.resized();
        h.clock.advance(300);
        ImeEvents.inputStop();
        const other = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH);
        h.switchField(other);
        const preedit = Typing.shown.preedit;
        h.close();
        expect(preedit).assertEqual('');
        expect(`${field.text}|${other.text}`).assertEqual('|');
      }));
    // a finish long after the fold is an ordinary one
    it('aFinishLongAfterTheFoldDropsTheCode', 0, async () => harnessCase('TypingHarness/aFinishLongAfterTheFoldDropsTheCode',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        Typing.resized();
        h.clock.advance(5000);
        ImeEvents.inputStop();
        h.switchField(field);
        const preedit = Typing.shown.preedit;
        h.close();
        expect(preedit).assertEqual('');
      }));
  });
}
