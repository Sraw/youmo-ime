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
    // English put on for an ArkUI email field, told of before the field starts: the code of the field left goes into
    // neither
    // @Uat("KB-386")
    it('halfTypedThenAnEmailFieldIsDropped', 0, async () => harnessCase('FieldHarness/halfTypedThenAnEmailFieldIsDropped', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('wang');
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, 'EntryAbility');
      h.switchField(email);
      const seen = `${first.text}|${email.text}|${h.preedit()}|${Typing.shown.im}`;
      h.close();
      expect(seen).assertEqual('|||keyboard-us');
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
    // half typed in a URL's or a web page's mail field, every key but a letter puts the letters in as typed and itself
    // as it is (PendingInputPolicy.typesAsIs): a digit picks nothing, _ is no ——, ? and = no full-width marks
    // @Uat("KB-387")
    it('addressFieldsTypeMarksAndDigitsAsTheyAre', 0, async () => harnessCase('FieldHarness/addressFieldsTypeMarksAndDigitsAsTheyAre',
      async () => {
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email);
        h.type('zhang');
        Typing.key('_');
        h.settle();
        h.type('san');
        h.swipe('e', 0, -1.5);
        const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
        h.switchField(url);
        h.type('a');
        Typing.key('?');
        h.settle();
        h.type('q');
        Typing.key('keypad:Equal', '=');
        h.settle();
        h.type('ni');
        h.hold('q', 600);
        // a plain field is untouched: half-typed pinyin still goes in as its first candidate there
        const text = new FakeField();
        h.switchField(text);
        h.type('nihao');
        Typing.key('_');
        h.settle();
        const texts = `${email.text}|${url.text}|${text.text}`;
        h.close();
        expect(texts).assertEqual('zhang_san3|a?q=ni1|你好——');
      }));
    // 双拼's ; is a letter only where the scheme types a final on it (微软, SemicolonKey); 小鹤's ; is a mark like _
    // half typed in an address, every command leaves the letters (commitAndReset's address), not 百度
    // @Uat("KB-387")
    it('addressesKeepTheLettersUnderCommands', 0, async () => harnessCase('FieldHarness/addressesKeepTheLettersUnderCommands',
      async () => {
        const ways: [string, () => void][] = [
          ['quick_input', () => h.acts.command('quick_input')], ['clipboard', () => h.acts.command('clipboard')],
          ['select_all', () => h.acts.command('select_all')], ['field_start', () => h.acts.command('field_start')],
          ['select_to_start', () => h.acts.command('select_to_start')], ['swipe_select', () => Typing.beginSwipeSelect()],
          ['arrow', () => Typing.editArrow(inputMethodEngine.Direction.CURSOR_LEFT, false)],
          ['newline', () => h.acts.command('newline')], ['unicode', () => Typing.unicode()]
        ];
        // the engine opens in a field that types Chinese
        const h = await KeyboardHarness.typing(new FakeField());
        const left: string[] = [];
        for (const pattern of [inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_TEXT]) {
          for (const way of ways) {
            const field = new FakeField(pattern, inputMethodEngine.ENTER_KEY_TYPE_GO);
            h.switchField(field);
            h.type('baidu');
            way[1]();
            h.settle();
            // Return's own in a field that goes, as 长按回车 in one: letters everywhere
            const want = pattern === inputMethodEngine.PATTERN_TEXT && way[0] !== 'newline' ? '百度' : 'baidu';
            if (field.text !== want) {
              left.push(`${pattern} ${way[0]}: ${field.text}`);
            }
          }
        }
        h.close();
        expect(left.join(', ')).assertEqual('');
      }));
    // @Uat("KB-387")
    it('addressFieldsSemicolonByScheme', 0, async () => harnessCase('FieldHarness/addressFieldsSemicolonByScheme',
      async () => {
        const methods = new Map<string, preferences.ValueType>([
          ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]']]);
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email, methods);
        Typing.chooseMethod('engine-shuangpin');
        h.settle();
        const im = Typing.shown.im;
        h.type('nihc');
        Typing.key(';');
        h.settle();
        h.close();
        expect(im).assertEqual('engine-shuangpin');
        expect(email.text).assertEqual('nihc;');
      }));
    // @Uat("KB-387")
    it('addressFieldsMsSemicolonTypes', 0, async () => harnessCase('FieldHarness/addressFieldsMsSemicolonTypes',
      async () => {
        const settings = new Map<string, preferences.ValueType>([
          ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]'], ['engine/ShuangpinProfile', 'MS']]);
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email, settings);
        Typing.chooseMethod('engine-shuangpin');
        h.settle();
        h.type('x');
        Typing.key(';');
        h.settle();
        const offered = Typing.shown.candidates.length;
        const text = email.text;
        h.close();
        expect(Typing.shown.scheme).assertEqual('MS');
        expect(text).assertEqual('');
        expect(offered > 0).assertTrue();
      }));
    // ArkUI's email field drops Chinese put in: it starts in English, 中/英 still goes to 拼音; a web page's email field
    // (no ability told) keeps the input method, and the next field is back on 拼音
    // @Uat("KB-386")
    it('arkUiEmailStartsInEnglish', 0, async () => harnessCase('FieldHarness/arkUiEmailStartsInEnglish', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const ims: string[] = [];
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED,
        'EntryAbility');
      h.switchField(email);
      ims.push(Typing.shown.im);
      h.type('ab');
      h.tap('lang');
      h.settle();
      ims.push(Typing.shown.im);
      h.type('nihao');
      h.tap('space');
      h.settle();
      h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL));
      ims.push(Typing.shown.im);
      h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED,
        'EntryAbility'));
      ims.push(Typing.shown.im);
      const text = new FakeField();
      h.switchField(text);
      ims.push(Typing.shown.im);
      h.type('women');
      h.tap('space');
      h.settle();
      const seen = `${ims.join(',')}|${email.text}|${text.text}`;
      h.close();
      expect(seen).assertEqual('keyboard-us,engine-pinyin,engine-pinyin,keyboard-us,engine-pinyin|ab你好|我们');
    }));
  });
}
