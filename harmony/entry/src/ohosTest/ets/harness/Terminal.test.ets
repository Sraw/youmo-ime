// A terminal's own field, told by its app: what goes in is run, so it goes in as it is and nothing of it is kept.
import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { afterCase, harnessCase } from './Strict';
import { CLIP_HINT, takeClipHint } from '../../../main/ets/ime/ClipWatch';
import { Ink } from '../../../main/ets/ime/Ink';
import { Typing } from '../../../main/ets/ime/Typing';

const TERMINAL = 'je.jia.termony';

function terminal(): FakeField {
  const field = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_NEWLINE, '', TERMINAL);
  // Termony's
  field.untold = true;
  return field;
}

function taps(h: KeyboardHarness, keys: string[]): void {
  for (const k of keys) {
    h.tap(k);
    h.settle();
  }
}

export default function terminalHarnessTest() {
  describe('TerminalHarness', () => {
    // a terminal's: a password asked for there looks like any text
    // @Uat("HW-09")
    it('whatIsHalfWrittenInATerminalIsNotOfferedInTheNextField', 0,
      async () => harnessCase('TerminalHarness/whatIsHalfWrittenInATerminalIsNotOfferedInTheNextField', async () => {
        const seen: string[] = [];
        for (const inTerminal of [false, true]) {
          const h = await KeyboardHarness.typing(inTerminal ? terminal() : new FakeField(), new Map([['handwriting_pause', 'Slowest']]));
          if (!Typing.shown.handwriting) {
            Typing.flipHandwriting();
          }
          const ink = Typing.ink as Ink;
          ink.down(80, 150);
          ink.moved([140, 150, 200, 150, 260, 150, 320, 150]);
          ink.up();
          await h.until(() => Typing.composing(), 10000);
          const read = Typing.composing();
          h.switchField(new FakeField());
          h.settle();
          seen.push(`${read} ${Typing.shown.said}`);
          h.close();
        }
        expect(seen.join('|')).assertEqual('true 刚才没上屏的：一|true ');
      }));
    // @Uat("TM-01", "TM-05", "TM-14")
    it('marksAreHalfWidthAndABracketGoesInAlone', 0, async () => harnessCase('TerminalHarness/marksAreHalfWidthAndABracketGoesInAlone',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const goes = (field: FakeField): string => {
          h.switchField(field);
          taps(h, ['comma']);
          Typing.key('(');
          h.settle();
          return field.text;
        };
        const seen = [goes(new FakeField()), goes(terminal()), goes(new FakeField())];
        h.close();
        expect(seen.join(' ')).assertEqual('，（） ,( ，（）');
      }));
    // @Uat("TM-02")
    it('copyCutAndSelectAllSayNothingCanBeSelected', 0, async () =>
      harnessCase('TerminalHarness/copyCutAndSelectAllSayNothingCanBeSelected', async () => {
        const field = terminal();
        const h = await KeyboardHarness.typing(field);
        const said: string[] = [];
        for (const name of ['copy', 'cut', 'select_all']) {
          Typing.command(name);
          said.push(Typing.shown.said);
          Typing.tell('');
        }
        const calls = field.calls.join();
        h.close();
        expect(said.join()).assertEqual('这个输入框不能选中文字,这个输入框不能选中文字,这个输入框不能选中文字');
        expect(calls).assertEqual('');
      }));
    // @Uat("TM-03", "TM-10")
    it('aPasteGoesInAsItIsButNotSeveralLines', 0, async () => harnessCase('TerminalHarness/aPasteGoesInAsItIsButNotSeveralLines',
      async () => {
        const field = terminal();
        const h = await KeyboardHarness.typing(field);
        const reading = Typing.pastedText;
        afterCase(() => {
          Typing.pastedText = reading;
        });
        const pastes = async (clip: string): Promise<string> => {
          Typing.pastedText = async () => clip;
          field.text = '';
          field.start = field.end = 0;
          Typing.tell('');
          Typing.command('paste');
          await h.wait(50);
          return `${field.text}|${Typing.shown.said}`;
        };
        CLIP_HINT.text = 'cd /\nls';
        CLIP_HINT.id = 1;
        takeClipHint();
        const hint = `${field.text}|${CLIP_HINT.id}`;
        CLIP_HINT.id = undefined;
        CLIP_HINT.text = '';
        const seen = [await pastes('ls | grep "a b" && echo (x`y`'), await pastes('ls\nrm x'), await pastes('ls\r')];
        h.close();
        expect(hint).assertEqual('|1');
        expect(seen.join(' / ')).assertEqual(
          'ls | grep "a b" && echo (x`y`| / |多行内容请用终端自己的粘贴（长按） / |多行内容请用终端自己的粘贴（长按）');
      }));
    // @Uat("TM-12")
    it('englishGoesInAsTypedWithNoWordOffered', 0, async () => harnessCase('TerminalHarness/englishGoesInAsTypedWithNoWordOffered',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        taps(h, ['lang']);
        const goes = (field: FakeField): string => {
          h.switchField(field);
          h.type('teh');
          const offered = Typing.shown.candidates.length > 0;
          taps(h, ['space']);
          return `${field.text}|${offered}`;
        };
        const seen = [goes(terminal()), goes(new FakeField())];
        h.close();
        expect(seen[0]).assertEqual('teh |false');
        expect(seen[1].endsWith('true')).assertTrue();
      }));
    // @Uat("TM-06", "TM-08")
    it('chineseGoesInWholeAndItsLettersNeverAlsoAsTheScreenTurns', 0, async () =>
      harnessCase('TerminalHarness/chineseGoesInWholeAndItsLettersNeverAlsoAsTheScreenTurns', async () => {
        const field = terminal();
        const h = await KeyboardHarness.typing(field);
        h.type('ni');
        h.resize(PAGE_WIDTH * 2, PAGE_HEIGHT * 0.8);
        h.settle();
        const turned = field.calls.join();
        h.type('hao');
        taps(h, ['space']);
        h.resize(PAGE_WIDTH, PAGE_HEIGHT);
        h.settle();
        const text = field.text;
        // longer than an app may take what is written: nothing is said not to be in
        h.clock.advance(2000);
        const said = Typing.shown.said;
        taps(h, ['backspace', 'space']);
        const after = field.text;
        h.close();
        expect(turned).assertEqual('');
        expect(text).assertEqual('你好');
        expect(said).assertEqual('');
        expect(after).assertEqual('你 ');
      }));
    // @Uat("TM-07")
    it('theCursorsKeysAreSentOnEachItsOwn', 0, async () => harnessCase('TerminalHarness/theCursorsKeysAreSentOnEachItsOwn',
      async () => {
        const field = terminal();
        const h = await KeyboardHarness.typing(field);
        Typing.moveCursor(false, -2);
        Typing.moveCursor(true, -1);
        Typing.moveCursor(true, 1);
        Typing.moveCursor(false, 1);
        const calls = field.calls.join();
        h.close();
        const at = inputMethodEngine.Direction;
        expect(calls).assertEqual([at.CURSOR_LEFT, at.CURSOR_LEFT, at.CURSOR_UP, at.CURSOR_DOWN, at.CURSOR_RIGHT]
          .map((d: number) => `moveCursor ${d}`).join());
      }));
    // @Uat("TM-11")
    it('aTalkGoesInWholeAtItsEnd', 0, async () => harnessCase('TerminalHarness/aTalkGoesInWholeAtItsEnd', async () => {
      const field = terminal();
      const h = await KeyboardHarness.typing(field);
      Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
      Typing.voice.compose('', '你');
      Typing.voice.compose('', '你好');
      const calls = field.calls.join();
      Typing.voice.commit('你好');
      Typing.voice.ended();
      const text = field.text;
      h.close();
      expect(calls).assertEqual('');
      expect(text).assertEqual('你好');
    }));
    // @Uat("TM-13")
    it('nineKeysLettersGoInAsTheyAreTapped', 0, async () => harnessCase('TerminalHarness/nineKeysLettersGoInAsTheyAreTapped',
      async () => {
        const field = terminal();
        const h = await KeyboardHarness.typing(field,
          new Map<string, preferences.ValueType>([['english_keyboard', 'NineKeys']]));
        taps(h, ['lang']);
        taps(h, ['5', '5']);
        const text = field.text;
        const shown = `${h.preedit()}|${Typing.shown.candidates.length}`;
        h.close();
        expect(text).assertEqual('k');
        expect(shown).assertEqual('|0');
      }));
  });
}
