import { describe, expect, it } from '@ohos/hypium';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { Want } from '@kit.AbilityKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { UIUtils } from '@kit.ArkUI';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { afterCase, harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { codeSyllables } from '../../../main/ets/ime/OverApp';
import { AUX_CODE, AUX_MODE, ENABLED_METHODS, PHRASES_PAGE, SHUANGPIN, SHUANGPIN_SCHEME, STROKE, storedAs } from '../../../main/ets/common/InputMethods';
import { CUSTOM, LAYOUTS_GEN, PINYIN_KEYBOARD, PINYIN_LAYOUT } from '../../../main/ets/common/Layouts';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { buildScene, KeyNode, Lacking } from '../../../main/ets/ime/scene/SceneBytes';
import { MenuLine, QuickPhrases, SceneLayout, syllableKey } from 'libyoumo_ohos.so';

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[], holdMs: number = 40): void {
  for (const k of keys) {
    h.tap(k, holdMs);
    h.settle();
  }
}

// the word picked where it is among the first [within]: what the field then holds, or why not
function pick(h: KeyboardHarness, field: FakeField, word: string, within: number): string {
  const at = Typing.shown.candidates.slice(0, within).indexOf(word);
  if (at < 0) {
    return `${word} not in ${Typing.shown.candidates.slice(0, within).join(',')}`;
  }
  Typing.pick(at, word);
  h.settle();
  return field.text;
}

// B0-英文 as uat.py's HarmonyDriver reaches it: 中/英 once
function english(h: KeyboardHarness): void {
  h.tap('lang');
  h.settle();
}

const ON_TOP = 'backspace page-up page-down enter';
const BELOW = 'page-up page-down backspace enter';

function rawText(name: string): string {
  return textOf(abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager, `scene/${name}.xml`);
}

// the expanded candidates' side keys over the keyboard shown now, from the top, as KeyboardPage builds them
function side(h: KeyboardHarness): string {
  const env = h.acts.sideEnv(PAGE_WIDTH / 6, PAGE_HEIGHT, PAGE_DENSITY, [true, true]);
  const built = buildScene(present(h.acts.theme, 'theme'), new SceneLayout(rawText('expanded-side'), {}), JSON.stringify(env),
    h.acts.measurer, (t: Lacking) => h.view.measure(t));
  return present(built.scene, 'side').keys.sort((a: KeyNode, b: KeyNode) => a.bounds.top - b.bounds.top)
    .map((k: KeyNode) => k.id).join(' ');
}

// a layout of the app's made the user's own as my-[board], two whole elements of it swapped, and pinyin typed on it
async function ownSwapped(h: KeyboardHarness, board: string, a: RegExp, b: RegExp, gen: number,
  widths: (text: string) => string = (text: string) => text): Promise<void> {
  const text = rawText(board);
  const first = present(a.exec(text), 'the first key')[0];
  const second = present(b.exec(text), 'the second key')[0];
  const moved = widths(text.split(first).join('@A@').split(second).join(first).split('@A@').join(second))
    .replace(new RegExp(`id="${board}" name="[^"]*"`), `id="my-${board}" name="我的" based-on="${board}"`);
  const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness/layouts`;
  if (!fileIo.accessSync(dir)) {
    fileIo.mkdirSync(dir);
  }
  const file = fileIo.openSync(`${dir}/my-${board}.xml`, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
  fileIo.writeSync(file.fd, moved);
  fileIo.closeSync(file);
  await h.put(PINYIN_KEYBOARD, CUSTOM);
  await h.put(PINYIN_LAYOUT, `my-${board}`);
  await h.put(LAYOUTS_GEN, gen);
  h.switchField(new FakeField());
}

// the keys' questions asked the moment the code line changes, inside a press before its typed(): a page whose monitor
// ran that soon would ask them there
let asking: KeyboardHarness | undefined = undefined;

function askAtOnce(): void {
  const h = asking;
  if (h !== undefined) {
    h.acts.letterKeys.chars(h.acts.shown.letters, h.scene().keys);
    h.acts.letterKeys.peek(h.acts.shown.letters, h.key('6'), h.clock.now());
  }
}

// 6644 at once on pinyin's nine keys, 连按 慢: what the code line reads
async function nineSlowRun(field: FakeField, asked: boolean): Promise<string> {
  const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['t9_multi_tap', 'Slow']));
  if (asked) {
    asking = h;
    UIUtils.addMonitor(Typing.shown, 'preedit', askAtOnce, { isSynchronous: true });
  }
  try {
    taps(h, ['6', '6', '4', '4'], 10);
    return h.preedit().replace(/[ ']/g, '');
  } finally {
    if (asked) {
      UIUtils.clearMonitor(Typing.shown, 'preedit', askAtOnce);
      asking = undefined;
    }
    h.close();
  }
}

export default function boardsHarnessTest() {
  describe('BoardsHarness', () => {
    // @Uat("KB-169")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb169
    it('pinyinOnFourteenEighteenAndZhuyinNine', 0, async () => harnessCase('BoardsHarness/pinyinOnFourteenEighteenAndZhuyinNine',
      async () => {
        const said: string[] = [];
        const boards: string[][] = [['Keys14', 'r3c3 r1c4 r2c3 r2c1 r1c5'], ['Keys18', 'r3c4 r1c6 r2c4 r2c1 r1c6'],
          ['ZhuyinNine', 'r3c2 r2c4 r3c3 r3c3']];
        for (const b of boards) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', b[0]]));
          taps(h, b[1].split(' '));
          said.push(`${b[0]} ${pick(h, field, '你好', 5)}`);
          h.close();
        }
        expect(said.join('; ')).assertEqual('Keys14 你好; Keys18 你好; ZhuyinNine 你好');
      }));
    // @Uat("PY-384")
    it('anAuxCodeOnTheNineKeysIsInLetters', 0, async () => harnessCase('BoardsHarness/anAuxCodeOnTheNineKeysIsInLetters', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'NineKeys'], [storedAs(AUX_CODE), 'Ziranma']));
      taps(h, ['9', '4', '3', '6']);
      const offered = Typing.shown.auxCodeOffered;
      Typing.key('filter:aux', '');
      h.settle();
      const above = Typing.shown.readings[Typing.shown.candidates.indexOf('镇')];
      taps(h, ['5', '8']);
      const kept = Typing.shown.candidates.slice(0, 3).includes('镇');
      const code = h.preedit();
      h.close();
      expect(`${offered}:${JSON.stringify(above)}:${kept}:${code}`).assertEqual('true:["jv"]:true:zhen ·jv');
    }));
    // @Uat("PY-385")
    it('anAuxCodeALetterACharacter', 0, async () => harnessCase('BoardsHarness/anAuxCodeALetterACharacter', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([storedAs(AUX_CODE), 'Ziranma'], [storedAs(AUX_MODE), 'PerChar']));
      h.type('zhending');
      Typing.key('filter:aux', '');
      h.settle();
      taps(h, ['j', 'b']);
      const said = `${Typing.shown.candidates[0]}:${h.preedit()}`;
      h.close();
      expect(said).assertEqual('镇定:zhen ding ·jb');
    }));
    // @Uat("SP-108")
    it('luan17sSyllablesBesideTheCode', 0, async () => harnessCase('BoardsHarness/luan17sSyllablesBesideTheCode', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN])],
        [storedAs(SHUANGPIN_SCHEME), 'Luan17']));
      taps(h, ['h', 'h']);
      const row = codeSyllables(Typing.shown);
      const code = h.preedit();
      Typing.key(syllableKey(Typing.shown.syllables.indexOf('pa'), Typing.shown.syllablesId) ?? '');
      h.settle();
      const taken = `${h.preedit()}:${codeSyllables(Typing.shown).join(' ')}:${Typing.shown.candidates.includes('花')}`;
      taps(h, ['backspace']);
      const back = h.preedit();
      h.close();
      // pinyin's nine keys have theirs in the column
      const nine = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'NineKeys']));
      taps(nine, ['6', '4']);
      const column = `${Typing.shown.syllables.length > 0}:${codeSyllables(Typing.shown).length}`;
      nine.close();
      expect(code).assertEqual('hua');
      expect(row[0]).assertEqual('hua');
      expect(`${row.slice(0, 3).sort().join(' ')} ${row.slice(3).join(' ')}`).assertEqual('ha hua pa h p H P');
      expect(taken).assertEqual('pa::false');
      expect(back).assertEqual('hua');
      expect(column).assertEqual('true:0');
    }));
    // @Uat("KB-132", "KB-133", "KB-137")
    it('sideFollowsTheKeyboardsBackspace', 0, async () => harnessCase('BoardsHarness/sideFollowsTheKeyboardsBackspace', async () => {
      const said: string[] = [];
      for (const board of ['NineKeys', 'ZhuyinNine', 'Full', 'Keys14', 'Keys18', 'ZhuyinFull']) {
        const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, board]));
        said.push(`${board} ${side(h)}`);
        if (board === 'NineKeys') {
          // another keyboard under the next opening, and the first again
          english(h);
          said.push(`English ${side(h)}`);
          h.tap('lang');
          h.settle();
          said.push(`back ${side(h)}`);
          h.tap('numbers');
          h.settle();
          said.push(`numbers ${side(h)}`);
        }
        h.close();
      }
      const stroke = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([STROKE])]));
      said.push(`stroke ${side(stroke)}`);
      stroke.close();
      const luan = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN])],
        [storedAs(SHUANGPIN_SCHEME), 'Luan17']));
      said.push(`Luan17 ${side(luan)}`);
      luan.close();
      expect(said.join('; ')).assertEqual([`NineKeys ${ON_TOP}`, `English ${BELOW}`, `back ${ON_TOP}`, `numbers ${ON_TOP}`,
        `ZhuyinNine ${ON_TOP}`, `Full ${BELOW}`, `Keys14 ${BELOW}`, `Keys18 ${BELOW}`, `ZhuyinFull ${BELOW}`, `stroke ${ON_TOP}`,
        `Luan17 ${BELOW}`].join('; '));
    }));
    // @Uat("KB-134")
    it('sideAlikeInEveryStyle', 0, async () => harnessCase('BoardsHarness/sideAlikeInEveryStyle', async () => {
      const said: string[] = [];
      for (const board of ['NineKeys', 'Full']) {
        const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, board]));
        // one-handed, then turned
        h.resize(PAGE_WIDTH * 0.8, PAGE_HEIGHT);
        said.push(side(h));
        h.resize(PAGE_WIDTH * 2, PAGE_HEIGHT * 0.8);
        said.push(side(h));
        try {
          STYLE.splits = true;
          h.acts.rebuild();
          said.push(side(h));
          STYLE.splits = false;
          STYLE.floating = true;
          h.resize(PAGE_WIDTH * 0.7, PAGE_HEIGHT * 0.7);
          said.push(side(h));
        } finally {
          STYLE.splits = false;
          STYLE.floating = false;
          h.close();
        }
      }
      expect(said.join('; ')).assertEqual([ON_TOP, ON_TOP, ON_TOP, ON_TOP, BELOW, BELOW, BELOW, BELOW].join('; '));
    }));
    // @Uat("KB-135")
    it('sideFollowsAnOwnLayout', 0, async () => harnessCase('BoardsHarness/sideFollowsAnOwnLayout', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const backspace = /<key id="backspace"[^>]*\/>/;
      await ownSwapped(h, 'nine', backspace, /<key id="0"[^>]*\/>/, 1);
      const lower = h.key('backspace').bounds.top > h.key('6').bounds.top;
      const nine = side(h);
      // the widths swapped too: each row as wide as before
      await ownSwapped(h, 'qwerty', backspace, /<key id="q"[\s\S]*?<\/key>/, 2, (text: string) =>
        text.replace('kind="function" width="1.5" icon="backspace"', 'kind="function" icon="backspace"')
          .replace('<key id="q" label', '<key id="q" width="1.5" label'));
      const upper = h.key('backspace').bounds.top < h.key('q').bounds.top;
      const letters = side(h);
      h.close();
      expect(`${lower} ${nine}; ${upper} ${letters}`).assertEqual(`true ${BELOW}; true ${ON_TOP}`);
    }));
    // @Uat("KB-170")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb170
    it('englishNinePredicts', 0, async () => harnessCase('BoardsHarness/englishNinePredicts', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_keyboard', 'NineKeys']));
      english(h);
      taps(h, ['4', '6', '6', '3']);
      const four = Typing.shown.candidates.slice(0, 4).map((w: string) => w.toLowerCase());
      taps(h, ['7']);
      const first = Typing.shown.candidates[0] ?? '';
      const digits = first.toLowerCase().split('').map((c: string) =>
        ['abc', 'def', 'ghi', 'jkl', 'mno', 'pqrs', 'tuv', 'wxyz'].findIndex((l: string) => l.includes(c)) + 2).join('');
      taps(h, ['space']);
      const t = field.text;
      taps(h, ['4', '6', '6', '3', 'space'], 10);
      h.clock.advance(1000);
      h.settle();
      const fast = field.text.substring(t.length).trim().toLowerCase();
      h.close();
      expect(four.includes('good') && four.includes('home')).assertTrue();
      expect(digits).assertEqual('46637');
      expect(t.trim()).assertEqual(first);
      expect(fast === 'good' || fast === 'home').assertTrue();
    }));
    // @Uat("KB-174")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb174
    it('englishNineMultiTap', 0, async () => harnessCase('BoardsHarness/englishNineMultiTap', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field,
        settings(['english_keyboard', 'NineKeys'], ['t9_english_typing', 'MultiTap']));
      english(h);
      taps(h, ['4', '4', '3', '3'], 10);
      h.clock.advance(1000);
      h.settle();
      const t = field.text;
      h.close();
      expect(t.toLowerCase()).assertEqual('he');
    }));
    // @Uat("KB-317")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb317
    it('nineLettersOfAKey', 0, async () => harnessCase('BoardsHarness/nineLettersOfAKey', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_keyboard', 'NineKeys'],
        ['t9_english_typing', 'MultiTap'], ['t9_letters', 'abc,def,xyz,jkl,mno,pqrs,tuv,wxyz']));
      english(h);
      taps(h, ['4', '4'], 10);
      h.clock.advance(1000);
      h.settle();
      const t = field.text;
      h.close();
      expect(t.toLowerCase()).assertEqual('y');
    }));
    // @Uat("KB-173")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb173
    it('zhuyinFullThenNineMultiTap', 0, async () => harnessCase('BoardsHarness/zhuyinFullThenNineMultiTap', async () => {
      const zhuyin = new FakeField();
      const h = await KeyboardHarness.typing(zhuyin, settings(['pinyin_keyboard', 'ZhuyinFull']));
      h.type('su3cl3');
      const c = Typing.shown.candidates.slice(0, 3);
      const picked = pick(h, zhuyin, '你好', 3);
      h.close();
      const nine = await nineSlowRun(new FakeField(), false);
      expect(c.includes('你好')).assertTrue();
      expect(picked).assertEqual('你好');
      expect(nine).assertEqual('nh');
    }));
    // a question of the letter keys (a rebuild's chars, a bubble's peek) between a press and its typed() leaves the
    // run going: 66 is still n
    it('aQuestionMidPressLeavesTheRun', 0, async () => harnessCase('BoardsHarness/aQuestionMidPressLeavesTheRun',
      async () => {
        expect(await nineSlowRun(new FakeField(), true)).assertEqual('nh');
      }));
    // @Uat("EN-37")
    // @From a42d77a68:uat/scripts/08-english.py en37
    it('englishWordInTheFieldWhileTyped', 0, async () => harnessCase('BoardsHarness/englishWordInTheFieldWhileTyped',
      async () => {
        const field = new FakeField();
        // no capital at the start, as uat.py's HarmonyOS baseline (typing's too) has it
        const h = await KeyboardHarness.typing(field);
        english(h);
        h.type('ok');
        h.clock.advance(500);
        h.settle();
        const typing = field.text;
        h.tap('space');
        h.settle();
        const after = field.text;
        h.close();
        expect(typing).assertEqual('ok');
        expect(after).assertEqual('ok ');
      }));
    // 快速输入's keywords are letters: opened over the number pad or the symbols it shows the letters (九键's), which stay
    // once it ends; 123 within it is the pad again, kept as it ends
    // @Uat("QU-33")
    it('quickInputOverThePadShowsTheLetters', 0, async () => harnessCase('BoardsHarness/quickInputOverThePadShowsTheLetters',
      async () => {
        const seen: string[] = [];
        const boards: string[][] = [['QwertyKeys', 'numbers'], ['QwertyKeys', 'symbols'], ['NineKeys', 'numbers']];
        for (const b of boards) {
          const h = await KeyboardHarness.typing(new FakeField(),
            b[0] === 'NineKeys' ? settings(['pinyin_keyboard', 'NineKeys']) : settings());
          const shown = (): string => `${h.acts.shownBoard()}${Typing.shown.quick ? '+quick' : ''}`;
          const line: string[] = [];
          h.tap(b[1]);
          h.settle();
          line.push(shown());
          Typing.quickPhrase();
          h.settle();
          line.push(shown());
          h.tap('numbers');
          h.settle();
          line.push(shown());
          h.tap('backspace');
          h.settle();
          line.push(shown());
          h.tap('back');
          h.settle();
          Typing.quickPhrase();
          h.settle();
          h.tap('backspace');
          h.settle();
          line.push(shown());
          h.close();
          seen.push(line.join(' '));
        }
        expect(seen.join(' | ')).assertEqual('Number Text+quick Number+quick Number Text | ' +
          'Symbol Text+quick Number+quick Number Text | Number Nine+quick Number+quick Number Nine');
      }));
    // @Uat("QU-310")
    it('quickInputsMenuDeletesAnEntryAndUndoesIt', 0, async () => harnessCase('BoardsHarness/quickInputsMenuDeletesAnEntryAndUndoesIt',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const files = new QuickPhrases(`${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness/host`);
        for (let i = 0; i < 20; i++) {
          files.put(null, { key: `k${i}`, content: `text${i}`, note: '', folder: '' }, i + 1);
        }
        Typing.quickPhrase();
        h.settle();
        const words = (): string[] => Typing.candidatesFrom(0, 100).words;
        // past what the bar is told of
        const at = 17;
        const held = words()[at];
        const menu = Typing.menu(at, held, false);
        const adds = Typing.menu(words().length - 1, words()[words().length - 1], false).length;
        const wants: string[] = [];
        afterCase(() => {
          Typing.pageStarter = undefined;
        });
        Typing.pageStarter = async (want: Want) => {
          wants.push(`${want.parameters?.['page']} ${want.parameters?.['key']} ${want.parameters?.['phrase']}`);
        };
        Typing.menuAct(menu[2].id);
        Typing.menuAct(menu[3].id);
        h.settle();
        const gone = `${words().includes(held)} ${files.list().entries.length} ${Typing.shown.said} ${Typing.shown.quick}`;
        Typing.undoAct();
        h.settle();
        const back = `${words().includes(held)} ${files.list().entries.length} ${Typing.shown.quick}`;
        h.close();
        expect(held.startsWith('text')).assertTrue();
        expect(menu.map((l: MenuLine) => l.label).join(' ')).assertEqual('上屏 复制 编辑 删除');
        expect(adds).assertEqual(0);
        expect(wants.join()).assertEqual(`${PHRASES_PAGE} ${held.replace('text', 'k')} ${held}`);
        expect(gone).assertEqual('false 19 已删除 true');
        expect(back).assertEqual('true 20 true');
      }));

    // @Uat("PAN-70")
    it('theNumberPadStaysAcrossFieldsAndItsLockThroughHiding', 0, async () => harnessCase('BoardsHarness/theNumberPadStaysAcrossFieldsAndItsLockThroughHiding',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const seen: string[] = [];
        const goes = (pattern: number = inputMethodEngine.PATTERN_TEXT, app: string = ''): void => {
          h.switchField(new FakeField(pattern, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, `${seen.length}`, app));
          seen.push(h.acts.board + (Typing.numbers.locked() ? '+' : ''));
        };
        const hides = (): void => {
          h.hide();
          h.acts.shownAgain();
        };
        taps(h, ['numbers']);
        goes();
        goes(inputMethodEngine.PATTERN_NUMBER);
        goes();
        goes(inputMethodEngine.PATTERN_EMAIL);
        goes();
        const kept = seen.splice(0).join(' ');
        // held, 返回 locks and types nothing nor goes back
        taps(h, ['numbers']);
        h.hold('back', 700);
        const locks = h.acts.board + (Typing.numbers.locked() ? '+' : '');
        hides();
        goes();
        goes(inputMethodEngine.PATTERN_EMAIL);
        goes();
        // the symbols' own back gives the pad back, still locked
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        seen.push(h.acts.board + (Typing.numbers.locked() ? '+' : ''));
        goes(inputMethodEngine.PATTERN_TEXT, 'another.app');
        const locked = seen.splice(0).join(' ');
        taps(h, ['numbers']);
        h.hold('back', 700);
        h.hold('back', 700);
        const unlocked = h.acts.board + (Typing.numbers.locked() ? '+' : '');
        taps(h, ['back']);
        goes();
        // quick input shows the letters over the symbols too, and lets the pad under them go
        taps(h, ['numbers']);
        h.hold('back', 700);
        h.acts.showLayout('Symbol');
        Typing.quickPhrase();
        h.settle();
        const quick = h.acts.board + (Typing.numbers.locked() ? '+' : '');
        h.close();
        expect(quick).assertEqual('Text');
        expect(kept).assertEqual('Number Number Number Text Text');
        expect(locks).assertEqual('Number+');
        expect(locked).assertEqual('Number+ Text+ Number+ Number+ Text');
        expect(unlocked).assertEqual('Number');
        expect(seen.join()).assertEqual('Text');
      }));
  });
}
