import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { inputMethodEngine } from '@kit.IMEKit';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { EDIT_TELLS, IME_AWAY } from './ClientCases';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';

export default function fieldHarnessTest() {
  describe('FieldHarness', () => {
    // the calls and what is told back as measured on the emulator: 你好 inserted, the cursor told at 2; ⌫ deletes
    // forward (toward the start), the cursor told at 1
    it('clientSmoke', 0, async () => harnessCase('FieldHarness/clientSmoke', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      field.calls.splice(0, field.calls.length);
      h.type('nihao');
      h.tap('space');
      const inserted = field.calls.filter((c: string) => !c.startsWith('preview') && c !== 'finishPreview').join();
      const told = field.told.length;
      h.settle();
      h.tap('backspace');
      const deleted = field.calls.slice(-1).join();
      const toldDelete = field.told.map((at: number[]) => at.join(' ')).join();
      h.settle();
      const text = field.text;
      h.close();
      expect(inserted).assertEqual('insert 你好');
      expect(told).assertEqual(EDIT_TELLS);
      expect(deleted).assertEqual('deleteForward 1');
      expect(toldDelete).assertEqual('1 1');
      expect(text).assertEqual('你');
    }));
    // ClientCases' measured order: another input method switched to (inputStop), ours again (nothing), then a field
    // focused: the keyboard types into it as into a new process's
    it('awayAndBackTypesInTheNextField', 0, async () => harnessCase('FieldHarness/awayAndBackTypesInTheNextField', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      IME_AWAY.forEach(() => ImeEvents.inputStop());
      h.settle();
      const next = new FakeField();
      h.switchField(next);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|你好');
    }));
    // another field focused mid-word: what was typed is not carried into it
    it('switchFieldMidWord', 0, async () => harnessCase('FieldHarness/switchFieldMidWord', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      const next = new FakeField();
      h.switchField(next);
      h.type('women');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|我们');
    }));
    // a browser's address bar or a web page's type=url field: 拼音 and 双拼 type Chinese there, as on Android; only
    // English's keys type themselves (no word offered, nothing corrected)
    // @Uat("KB-381")
    it('addressFieldsTypeChinese', 0, async () => harnessCase('FieldHarness/addressFieldsTypeChinese', async () => {
      const methods = new Map<string, preferences.ValueType>([
        ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]']]);
      // the engine opens in a text field, as the address bar is reached from a page
      const h = await KeyboardHarness.typing(new FakeField(), methods);
      const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
      h.switchField(url);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      h.switchField(email);
      h.type('women');
      h.tap('space');
      h.settle();
      h.switchField(url);
      h.tap('lang');
      h.settle();
      h.type('helo');
      const english = Typing.shown.candidates.slice();
      h.tap('space');
      h.settle();
      h.tap('lang');
      h.settle();
      h.type('womf');
      h.tap('space');
      h.settle();
      // back to 拼音: half typed, the address keys put the letters in first, as on Android (PendingInputPolicy)
      h.tap('lang');
      h.settle();
      const keys = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
      h.switchField(keys);
      h.type('baidu');
      h.tap('domain');
      h.settle();
      h.type('ni');
      h.tap('slash');
      h.settle();
      // a password field types itself still: word hints told there too change nothing
      const password = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
      h.switchField(password);
      h.type('nihao');
      const offered = Typing.shown.candidates.length;
      h.settle();
      const texts = `${url.text}|${email.text}|${keys.text}|${password.text}`;
      h.close();
      expect(english.length).assertEqual(0);
      expect(offered).assertEqual(0);
      expect(texts).assertEqual('你好helo 我们|我们|baidu.comni/|nihao');
    }));
  });
}
