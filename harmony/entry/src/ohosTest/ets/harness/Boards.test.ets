import { describe, expect, it } from '@ohos/hypium';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { Want } from '@kit.AbilityKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { display, LengthMetricsUnit, UIUtils } from '@kit.ArkUI';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { drawnOf } from './Offered';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { afterCase, harnessCase, present } from './Strict';
import { layoutPageOf } from '../../../main/ets/common/KeyboardChoices';
import { askedPhrase, PanelAsk } from '../../../main/ets/common/QuickPhrases';
import { BOARD_STYLES, SPLIT_DOCK, styleKey } from '../../../main/ets/common/StyleSettings';
import { Typing } from '../../../main/ets/ime/Typing';
import { codeSyllables } from '../../../main/ets/ime/OverApp';
import { AUX_BUTTON, AUX_CODE, AUX_DIRECT, AUX_MODE, CANGJIE, ENABLED_METHODS, ENGLISH, ERBI, PHRASES_PAGE, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME, STROKE, storedAs, WUBI, WUBI_PINYIN } from '../../../main/ets/common/InputMethods';
import { CUSTOM, FULL, keyboardOf as keyboardOfSlot, keyboardPuts, LAYOUTS_GEN, LayoutWrite, NUMBER_LAYOUT, PINYIN_KEYBOARD, PINYIN_LAYOUT, SHUANGPIN_KEYBOARD, SHUANGPIN_LAYOUT } from '../../../main/ets/common/Layouts';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { DRAWS_NOTHING, DRAWS_STROKES, KEY_DRAWING, LANG_KEY, Settings } from '../../../main/ets/common/Settings';
import { PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { buildScene, KeyNode, Lacking, PictureOp, Scene, Shape, SlotNode } from '../../../main/ets/ime/scene/SceneBytes';
import { SmallBoard } from '../../../main/ets/ime/SmallBoard';
import { Clock } from '../../../main/ets/ime/Touches';
import { IconData, NoAssets } from '../../../main/ets/ime/scene/ScenePainter';
import { MOVING, MovingPicture } from '../../../main/ets/ime/MovingPicture';
import { DrawGuard, NATIVE } from '../../../main/ets/common/DrawnTheme';
import { KEYBOARD_MOTION } from '../../../main/ets/common/FxSettings';
import { ThemeFiles } from '../../../main/ets/ime/scene/ThemeFiles';
import { KEYBOARD_PICKER, keyboardsOffered } from '../../../main/ets/ime/KeyboardPicker';
import { buffer } from '@kit.ArkTS';
import { KeyboardChoice, LayoutPage, LayoutPut, LayoutSlot, MenuLine, QuickPhrase, QuickPhrases, SceneLayout, SceneTheme, syllableKey, TouchAct, TouchPoint } from 'libyoumo_ohos.so';

interface OnKeys {
  keyboard: string;
  keys: string[];
  another: string;
  word: string;
}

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

// animated WebPs, a red frame and a blue one of 60 ms each: for ever, once, and past a theme's 720 px
const RED_BLUE = 'UklGRoQAAABXRUJQVlA4WAoAAAACAAAADwAADwAAQU5JTQYAAAAAAAAAAABBTk1GKAAAAAAAAAAAAA8AAA8AADwAAAJWUDhMDwAAAC8PwAMABx' +
  'D9j/4HIqL/AQBBTk1GKAAAAAAAAAAAAA8AAA8AADwAAABWUDhMDwAAAC8PwAMABxDR//4HIqL/AQA=';
const RED_BLUE_ONCE = 'UklGRoQAAABXRUJQVlA4WAoAAAACAAAADwAADwAAQU5JTQYAAAAAAAAAAQBBTk1GKAAAAAAAAAAAAA8AAA8AADwAAAJWUDhMDwAAAC8PwAMABx' +
  'D9j/4HIqL/AQBBTk1GKAAAAAAAAAAAAA8AAA8AADwAAABWUDhMDwAAAC8PwAMABxDR//4HIqL/AQA=';
const RED_BLUE_WIDE = 'UklGRoQAAABXRUJQVlA4WAoAAAACAAAA0AIADwAAQU5JTQYAAAAAAAAAAABBTk1GKAAAAAAAAAAAANACAA8AADwAAAJWUDhMDwAAAC/QwgMABx' +
  'D9j/4HIqL/AQBBTk1GKAAAAAAAAAAAANACAA8AADwAAABWUDhMDwAAAC/QwgMABxDR//4HIqL/AQA=';

function webpFile(name: string, base64: string): string {
  const file = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().cacheDir}/${name}.webp`;
  const f = fileIo.openSync(file, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.WRITE_ONLY);
  fileIo.writeSync(f.fd, buffer.from(base64, 'base64').buffer);
  fileIo.closeSync(f);
  return file;
}

// a scene whose ground is the theme's picture
function pictured(): Scene {
  const scene: Record<string, Object> = { 'base': [new PictureOp(new Object() as Shape, undefined, undefined, undefined)] };
  return scene as Object as Scene;
}

function moving(may: () => boolean, guard: DrawGuard | undefined): MovingPicture {
  const p = new MovingPicture();
  p.showing = () => true;
  p.allowed = may;
  p.guard = () => guard;
  return p;
}

function realWait(ms: number): Promise<void> {
  return new Promise<void>((done: () => void) => {
    setTimeout(done, ms);
  });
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
/** 分体 or 普通, both ways up. */
function splits(on: boolean): void {
  [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), on ? 'SPLIT' : 'NORMAL'));
}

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

// a row of the filters' commands on top of the keys, each its command's name: [name, label]
const FILTER_KEYS: [string, string][] = [['stroke_h', '一'], ['stroke_s', '丨'], ['stroke_p', '丿'], ['stroke_n', '丶'], ['stroke_z', '乛'],
  ['tone_1', '一声'], ['tone_2', '二声'], ['tone_3', '三声'], ['tone_4', '四声']];

// a row of commands to edit the text, as users put on top of the nine keys: [name, label]
const EDIT_KEYS: [string, string][] = [['field_start', '前'], ['field_end', '后'], ['select_to_start', '选前'], ['select_to_end', '选后'],
  ['select_all', '全选'], ['copy', '复制'], ['cut', '剪切'], ['paste', '粘贴'], ['clear', '清空'], ['restore', '恢复']];

function commandsOnTop(text: string, width: string, commands: [string, string][] = FILTER_KEYS): string {
  const keys = commands.map((k: [string, string]) => `<key id="${k[0]}" kind="function" label="${k[1]}"${width} send="shortcut:${k[0]}"/>`);
  return text.replace('<row', `<row>${keys.join('')}</row><row`);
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

// the bottom row's keys and the space's width, 🌐 shown and not; the two rows as wide as each other
async function globeGone(h: KeyboardHarness): Promise<string> {
  const row = (): KeyNode[] => {
    const bottom = h.key('space').bounds.bottom;
    return h.scene().keys.filter((k: KeyNode) => Math.abs(k.bounds.bottom - bottom) < 2);
  };
  const right = (): number => Math.round(Math.max(...row().map((k: KeyNode) => k.hit.bounds.right)));
  const wide = (): number => h.key('space').bounds.right - h.key('space').bounds.left;
  const had = row().some((k: KeyNode) => k.id === 'lang');
  const before = [wide(), right()];
  await h.put(LANG_KEY, false);
  h.switchField(new FakeField());
  const has = h.scene().keys.some((k: KeyNode) => k.id === 'lang');
  const after = [wide(), right()];
  await h.put(LANG_KEY, true);
  return `${had} ${has} ${after[0] > before[0]} ${after[1] === before[1]}`;
}

export default function boardsHarnessTest() {
  describe('BoardsHarness', () => {
    // @Uat("ST-20", "KB-113")
    it('noLanguageKeyAWiderSpaceOnEveryKeyboard', 0, async () => harnessCase('BoardsHarness/noLanguageKeyAWiderSpaceOnEveryKeyboard',
      async () => {
        const said: string[] = [];
        for (const k of ['Full', 'NineKeys', 'Keys14', 'Keys18', 'ZhuyinNine', 'ZhuyinFull']) {
          const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', k]));
          said.push(`${k} ${await globeGone(h)}`);
          h.close();
        }
        for (const im of [STROKE, WUBI, ENGLISH]) {
          const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([im])]));
          said.push(`${im} ${await globeGone(h)}`);
          h.close();
        }
        // a layout of the user's
        const own = await KeyboardHarness.typing(new FakeField(), settings());
        await ownSwapped(own, 'qwerty', /<key id="q"[\s\S]*?<\/key>/, /<key id="w"[\s\S]*?<\/key>/, 1);
        const mine = own.acts.userLayout() !== undefined;
        said.push(`own ${await globeGone(own)}`);
        own.close();
        expect(mine).assertTrue();
        expect(said.filter((s: string) => !s.endsWith(' true false true true')).join('; ')).assertEqual('');
      }));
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
    // the grouped keys' own 分词 types with nothing typed; the full keyboard's stands in ⇧'s place only while a word is typed
    // @Uat("PY-87")
    it('theGroupedKeysDividerTypesQuotesWithNothingTyped', 0, async () => harnessCase('BoardsHarness/theGroupedKeysDividerTypesQuotesWithNothingTyped',
      async () => {
        const wrong: string[] = [];
        // [the keyboard, x and i, an and n]
        const boards: string[][] = [['Keys14', 'r3c1 r1c4', 'r2c1 r3c3'], ['Keys18', 'r3c2 r1c6', 'r2c1 r3c4']];
        for (const b of boards) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', b[0]]));
          taps(h, ['apostrophe']);
          const idle = field.text;
          h.switchField(new FakeField());
          taps(h, b[1].split(' ').concat(['apostrophe'], b[2].split(' ')));
          const word = Typing.shown.candidates[0];
          h.close();
          if (idle !== '‘’' || word !== '西安') {
            wrong.push(`${b[0]}: ${idle} ${word}`);
          }
        }
        expect(wrong.join('; ')).assertEqual('');
      }));
    // ⇧ held as another finger's letter makes it 分词: lifted, that, and no capital after
    // @Uat("KB-107")
    it('aShiftLiftedOnceItIsTheDividerTypesIt', 0, async () => harnessCase('BoardsHarness/aShiftLiftedOnceItIsTheDividerTypesIt',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'Full']));
        const shift = h.press('shift');
        h.lift(h.press('x'), 'x');
        h.lift(shift, 'apostrophe');
        const after = h.acts.shift;
        taps(h, ['i']);
        const code = Typing.shown.preedit.replace(' ', "'");
        h.close();
        expect(`${after} ${code}`).assertEqual("none x'i");
      }));
    // @Uat("KB-522")
    it('aShiftHeldLocksCapitals', 0, async () => harnessCase('BoardsHarness/aShiftHeldLocksCapitals', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'Full']));
      h.hold('shift', 600);
      const held = h.acts.shift;
      taps(h, ['q', 'w']);
      const typed = h.acts.shift;
      h.hold('shift', 600);
      const again = h.acts.shift;
      h.close();
      expect(`${held} ${typed} ${again}`).assertEqual('lock lock none');
    }));
    // a strip docked on top stands between the code row and the bar: a toolbar over the row would cover its grip
    // @Uat("ST-575")
    it('aStripOnTopKeepsTheToolbarOffTheCodeRow', 0, async () => harnessCase('BoardsHarness/aStripOnTopKeepsTheToolbarOffTheCodeRow', async () => {
      const was = [STYLE.floating, STYLE.dockedHandle, STYLE.handleTop];
      afterCase(() => {
        STYLE.floating = was[0];
        STYLE.dockedHandle = was[1];
        STYLE.handleTop = was[2];
      });
      // [why, floating, the strip on the docked keyboard too, the strip on top, whether the bar is right under the row]
      const rows: [string, boolean, boolean, boolean, boolean][] = [
        ['docked, no strip', false, false, false, true], ['docked, no strip, on top where it floats', false, false, true, true],
        ['docked, the strip below', false, true, false, true], ['docked, the strip on top', false, true, true, false],
        ['floating, the strip below', true, false, false, false], ['floating, the strip on top', true, false, true, false]
      ];
      const wrong = rows.filter((r: [string, boolean, boolean, boolean, boolean]) => {
        STYLE.floating = r[1];
        STYLE.dockedHandle = r[2];
        STYLE.handleTop = r[3];
        return STYLE.barUnderRow() !== r[4];
      }).map((r: [string, boolean, boolean, boolean, boolean]) => r[0]);
      expect(wrong.join('; ')).assertEqual('');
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
    // @Uat("ST-681")
    it('anAuxCodeTypedStraightOn', 0, async () => harnessCase('BoardsHarness/anAuxCodeTypedStraightOn', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN])],
        [storedAs(SHUANGPIN_SCHEME), 'Xiaohe'], [storedAs(AUX_CODE), 'Hexing'], [storedAs(AUX_BUTTON), 'False'], [storedAs(AUX_DIRECT), 'True']));
      taps(h, ['u', 'l', 'p', 'b', 'f']);
      const said = `${Typing.shown.candidates[0]}:${h.preedit()}:${Typing.shown.auxCodeOffered}`;
      h.close();
      expect(said).assertEqual('双拼:shuang pin ·f:false');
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
    // contract: a keyboard the page offers and the keys do not draw is a choice that changes nothing
    it('everyKeyboardOfferedForPinyinIsDrawn', 0, async () => harnessCase('BoardsHarness/everyKeyboardOfferedForPinyinIsDrawn', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const files = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir;
      const offered = present(layoutPageOf(`${files}/none`, Typing.settingsNow()).keyboards(PINYIN), 'keyboards').choices.map((k: KeyboardChoice) => k.value);
      const drawn = await drawnOf(h, PINYIN_KEYBOARD, offered);
      h.close();
      expect(drawn.join('; ')).assertEqual('Full Text; Keys18 Pinyin18; Keys14 Pinyin14; NineKeys PinyinNine; ZhuyinNine ZhuyinNine; ZhuyinFull ZhuyinFull');
    }));
    it('aTablesChoiceWhoseFileIsGoneIsStillListedAndAnotherPickedOverIt', 0,
      async () => harnessCase('BoardsHarness/aTablesChoiceWhoseFileIsGoneIsStillListedAndAnotherPickedOverIt', () => {
        const app: Map<string, preferences.ValueType> = new Map();
        const after = (writes: LayoutWrite[]): Settings => {
          writes.forEach((w: LayoutWrite) => {
            app.set(w[0], w[1]);
          });
          return Settings.from((key, fallback) => app.get(key) ?? fallback, (key, fallback) => fallback);
        };
        const files = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir;
        const page = (s: Settings): LayoutPage => layoutPageOf(`${files}/none`, s);
        const listed = (s: Settings): string => present(page(s).keyboards(WUBI), 'keyboards').choices.map((k: KeyboardChoice) => k.value).join();
        const own = listed(after([]));
        const gone = after(keyboardPuts(WUBI, CUSTOM, 'gone'));
        const shown = present(page(gone).keyboards(WUBI), 'keyboards');
        const name = shown.choices.find((k: KeyboardChoice) => k.value === shown.now)?.name;
        const full = after(page(gone).choose(WUBI, FULL).map((w: LayoutPut): LayoutWrite => [w.key, w.value]));
        const picked = page(full).keyboards(WUBI)?.now;
        expect(own).assertEqual('Full,Keys18,Keys14,NineKeys');
        expect(`${shown.now},${name}`).assertEqual('custom:gone,gone（读不出，暂用 全键盘）');
        expect(listed(gone)).assertEqual(`${own},custom:gone`);
        expect(picked).assertEqual(FULL);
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
          splits(true);
          h.acts.rebuild();
          said.push(side(h));
          splits(false);
          STYLE.floating = true;
          h.resize(PAGE_WIDTH * 0.7, PAGE_HEIGHT * 0.7);
          said.push(side(h));
        } finally {
          splits(false);
          STYLE.floating = false;
          h.close();
        }
      }
      expect(said.join('; ')).assertEqual([ON_TOP, ON_TOP, ON_TOP, ON_TOP, BELOW, BELOW, BELOW, BELOW].join('; '));
    }));
    // the page's part of it (KeyboardPage.placeSplit), over a phone turned
    // @Uat("LS-83", "LS-84", "LS-85", "LS-86")
    it('theNineKeysSplitAloneWithTheSideArea', 0, async () => harnessCase('BoardsHarness/theNineKeysSplitAloneWithTheSideArea', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'NineKeys']));
      const wide = STYLE.wide;
      const placed = (): string => {
        const window = h.acts.splitWindow(false, false, false);
        STYLE.placeSplit(window, h.acts.lettersShown(), h.acts.narrowShown(window), h.acts.styleBoard());
        return `${h.acts.styleBoard()} ${STYLE.split === undefined ? 'full' : STYLE.split.areaKind || 'beside'}`;
      };
      const said: string[] = [];
      try {
        STYLE.wide = 851;
        splits(false);
        said.push(placed());
        Typing.putStyle(BOARD_STYLES, 'portrait SPLIT nine\nlandscape SPLIT nine');
        said.push(placed());
        // the panels go with the letter keyboard they came from
        h.acts.board = 'Number';
        said.push(placed().split(' ')[0]);
        h.acts.board = 'Text';
        english(h);
        said.push(placed());
        h.acts.board = 'Number';
        said.push(placed());
        h.acts.board = 'Text';
        [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), 'ONE_HANDED'));
        said.push(`one-handed ${STYLE.splitsFor('nine')}`);
        splits(false);
        said.push(`off ${STYLE.splitsFor('nine')} ${STYLE.splitsFor('qwerty')}`);
      } finally {
        Typing.putStyle(BOARD_STYLES, '');
        STYLE.wide = wide;
        placed();
        h.close();
      }
      expect(said.join('; ')).assertEqual('nine full; nine Pad; nine; qwerty full; qwerty full; one-handed false; off true false');
    }));
    // a table on 18, 14 and nine keys goes by those keys' own style, on the 26 keys by theirs
    // @Uat("LS-84")
    it('aTablesKeysGoByTheirBoardsOwn', 0, async () => harnessCase('BoardsHarness/aTablesKeysGoByTheirBoardsOwn', async () => {
      const said: string[] = [];
      const wide = STYLE.wide;
      for (const keyboard of ['Full', 'Keys18', 'Keys14', 'NineKeys']) {
        const h = await KeyboardHarness.typing(new FakeField(),
          settings([ENABLED_METHODS, JSON.stringify([WUBI])], ['wubi_keyboard', keyboard]));
        const placed = (): string => {
          const window = h.acts.splitWindow(false, false, false);
          STYLE.placeSplit(window, h.acts.lettersShown(), h.acts.narrowShown(window), h.acts.styleBoard());
          return STYLE.split === undefined ? 'full' : 'beside';
        };
        try {
          STYLE.wide = 851;
          splits(false);
          const before = placed();
          Typing.putStyle(BOARD_STYLES, 'landscape SPLIT k18\nportrait SPLIT k18\nlandscape SPLIT k14\nportrait SPLIT k14\n' +
            'landscape SPLIT nine\nportrait SPLIT nine');
          said.push(`${h.acts.styleBoard()} ${before} ${placed()}`);
        } finally {
          Typing.putStyle(BOARD_STYLES, '');
          STYLE.wide = wide;
          placed();
          h.close();
        }
      }
      expect(said.join('; ')).assertEqual('qwerty full full; k18 full beside; k14 full beside; nine full beside');
    }));
    // 横屏时铺到刘海下面: the keys reach under a cutout, the side area does not
    // @Uat("LS-83")
    it('noSideKeyGoesUnderACutout', 0, async () => harnessCase('BoardsHarness/noSideKeyGoesUnderACutout', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'NineKeys']));
      const was = [STYLE.wide, PANEL_ROOM.underLeft, PANEL_ROOM.underRight];
      const ends = (left: number, right: number): string => {
        PANEL_ROOM.underLeft = left;
        PANEL_ROOM.underRight = right;
        const window = h.acts.splitWindow(false, false, false);
        STYLE.placeSplit(window, h.acts.lettersShown(), h.acts.narrowShown(window), h.acts.styleBoard());
        const p = STYLE.split;
        return p === undefined ? 'none' : `${p.boardX} ${p.areaX + p.areaWidth} ${p.swapX + p.swapWidth === p.areaX}`;
      };
      const said: string[] = [];
      try {
        STYLE.wide = 851;
        splits(true);
        Typing.putStyle(SPLIT_DOCK, 'Left');
        said.push(ends(0, 0), ends(40, 0), ends(0, 40));
      } finally {
        Typing.putStyle(SPLIT_DOCK, 'Right');
        splits(false);
        STYLE.wide = was[0];
        ends(was[1], was[2]);
        h.close();
      }
      expect(said.join('; ')).assertEqual('0 851 true; 0 851 true; 0 811 true');
    }));
    // @Uat("LS-87", "LS-88")
    it('aUsersLayoutGoesByItsOwnStyle', 0, async () => harnessCase('BoardsHarness/aUsersLayoutGoesByItsOwnStyle', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const said: string[] = [];
      try {
        splits(false);
        const backspace = /<key id="backspace"[^>]*\/>/;
        const zero = /<key id="0"[^>]*\/>/;
        await ownSwapped(h, 'nine', backspace, zero, 1);
        Typing.putStyle(BOARD_STYLES, 'portrait SPLIT nine\nlandscape SPLIT nine');
        said.push(`${h.acts.styleBoard()} ${STYLE.splitsFor(h.acts.styleBoard())} ${h.acts.lettersShown()}`);
        Typing.putStyle(BOARD_STYLES, 'portrait SPLIT my-nine\nlandscape SPLIT my-nine');
        said.push(`${STYLE.splitsFor(h.acts.styleBoard())} ${STYLE.splitsFor('qwerty')}`);
        // it says it does not split: whole and full, whatever the style
        await ownSwapped(h, 'nine', backspace, zero, 2, (text: string) => text.replace('id="nine" ', 'on-split="none" id="nine" '));
        said.push(`${h.acts.styleBoard()} ${h.acts.lettersShown()} ${h.acts.splitWindow(false, false, false)}`);
        // one that does not read is drawn as its base and goes by the base's
        await ownSwapped(h, 'nine', backspace, zero, 3, (text: string) => text.replace('send="4" shortcut="t9/4"', 'send="lang" shortcut="t9/4"'));
        said.push(h.acts.styleBoard());
        // a number pad docks as the app's, whatever its file says
        await ownSwapped(h, 'number', /<key id="1"[^>]*\/>/, /<key id="2"[^>]*\/>/, 4, (text: string) => text.replace('id="number" ', 'on-split="none" id="number" '));
        await h.put(NUMBER_LAYOUT, 'my-number');
        await h.put(LAYOUTS_GEN, 5);
        h.switchField(new FakeField());
        h.acts.board = 'Number';
        said.push(`${h.acts.userLayout()?.id} ${h.acts.lettersShown()}`);
        h.acts.board = 'Text';
      } finally {
        await h.put(NUMBER_LAYOUT, '');
        Typing.putStyle(BOARD_STYLES, '');
        h.close();
      }
      expect(said.join('; ')).assertEqual('my-nine false false; true false; my-nine true Letters; nine; my-number false');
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
    // @Uat("TBL-135")
    it('aCodeTableTypesOnALayoutImportedAndChosenForItAlone', 0, async () => harnessCase('BoardsHarness/aCodeTableTypesOnALayoutImportedAndChosenForItAlone', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([WUBI, CANGJIE, ENGLISH])]));
      const home = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness`;
      const q = present(/<key id="q"[\s\S]*?<\/key>/.exec(rawText('qwerty')), 'q')[0];
      const p = present(/<key id="p"[\s\S]*?<\/key>/.exec(rawText('qwerty')), 'p')[0];
      // q and p in each other's place, as the 布局 page takes a file
      const text = rawText('qwerty').split(q).join('@Q@').split(p).join(q).split('@Q@').join(p)
        .replace(/id="qwerty" name="[^"]*"/, 'id="my-table" name="我的" based-on="qwerty"');
      const page = (): LayoutPage => layoutPageOf(home, Typing.settingsNow());
      const store = async (puts: LayoutPut[], gen: number): Promise<void> => {
        for (const w of puts) {
          await h.put(w.key, w.value);
        }
        await h.put(LAYOUTS_GEN, gen);
        h.switchField(field);
      };
      const none = keyboardsOffered(WUBI, false);
      await store((await page().save(new Uint8Array(buffer.from(text, 'utf-8').buffer))).puts, 1);
      const asked = page().ask('my-table', true).slots.map((s: LayoutSlot) => s.id);
      await store(page().ticked('my-table', asked, [WUBI], true), 2);
      const swapped = (): boolean => h.key('q').bounds.left > h.key('p').bounds.left;
      const wubi = swapped();
      taps(h, ['w', 'q', 'v', 'b']);
      const said = pick(h, field, '你好', 1);
      // 五笔's alone: 仓颉 and English keep the app's
      Typing.chooseMethod(CANGJIE);
      h.settle();
      const cangjie = `${swapped()} ${h.key('q').label}`;
      Typing.chooseMethod(ENGLISH);
      h.settle();
      const english = swapped();
      Typing.chooseMethod(WUBI);
      h.settle();
      const offered = keyboardsOffered(WUBI, false);
      KEYBOARD_PICKER.open();
      const rows = `${KEYBOARD_PICKER.rows.map((r: string[]) => r[1]).join()} ${KEYBOARD_PICKER.current}`;
      KEYBOARD_PICKER.close();
      // deleted: the full keyboard, typing on
      await store(page().delete('my-table'), 3);
      const back = swapped();
      const after = `${keyboardsOffered(WUBI, false)} ${keyboardOfSlot(Typing.settingsNow(), WUBI)}`;
      h.close();
      expect(`${none} ${asked.filter((s: string) => s.startsWith('engine-')).length} ${wubi} ${said}; ${cangjie}; ${english}; ${offered} ${rows}; ${back} ${after}`)
        .assertEqual(`true 7 true 你好; false 手; false; true 全键盘,18 键,14 键,九键,我的（自定义） custom:my-table; false true ${FULL}`);
    }));
    // @Uat("TBL-462")
    it('aCodeTableTypesOnKeysOfSeveralLetters', 0, async () => harnessCase('BoardsHarness/aCodeTableTypesOnKeysOfSeveralLetters', async () => {
      const said: string[] = [];
      // 五笔's 你好, w q v b, where each keyboard has them
      const on: OnKeys[] = [
        { keyboard: 'Keys18', keys: ['r1c2', 'r1c1', 'r3c3', 'r3c4'], another: 'r2c5', word: '你好' },
        { keyboard: 'Keys14', keys: ['r1c1', 'r1c1', 'r3c2', 'r3c3'], another: 'r2c4', word: '你好' },
        { keyboard: 'NineKeys', keys: ['9', '7', '8', '2'], another: '5', word: '这么' }
      ];
      for (const o of on) {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field,
          settings([ENABLED_METHODS, JSON.stringify([WUBI, CANGJIE, ENGLISH])], ['wubi_keyboard', o.keyboard]));
        // 拼 lit as it is pressed, then out
        const lit: boolean[] = [];
        for (let i = 0; i < 2; i++) {
          taps(h, [o.keyboard !== 'NineKeys' ? 'apostrophe' : i === 0 ? 'lookup' : 'lookup-on']);
          lit.push(Typing.shown.table?.lookingUp === true);
        }
        taps(h, o.keys);
        const row = codeSyllables(Typing.shown).length > 1 || Typing.shown.syllables.length > 1;
        const typed = pick(h, field, o.word, 5);
        taps(h, [o.another]);
        const composing = Typing.shown.preedit.length > 0;
        taps(h, ['backspace']);
        const gone = Typing.shown.preedit.length;
        // English there and back, 仓颉 on its own full keyboard
        Typing.chooseMethod(ENGLISH);
        h.settle();
        const letters = h.key('q').label;
        Typing.chooseMethod(WUBI);
        h.settle();
        taps(h, o.keys.slice(0, 1));
        const again = Typing.shown.preedit.length > 0;
        taps(h, ['backspace']);
        Typing.chooseMethod(CANGJIE);
        h.settle();
        said.push(`${o.keyboard} ${lit.join()} ${row} ${typed} ${composing} ${gone} ${letters} ${again} ${h.key('q').label}`);
        h.close();
      }
      expect(said.join('; ')).assertEqual(on.map((o: OnKeys) => `${o.keyboard} true,false true ${o.word} true 0 q true 手`).join('; '));
    }));
    // @Uat("TBL-464")
    it('wubiIsTypedInWholeSentences', 0, async () => harnessCase('BoardsHarness/wubiIsTypedInWholeSentences', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([WUBI])],
        ['engine/Wubi/Sentence', 'True']));
      const on = (id: string): boolean => h.scene().keys.some((k: KeyNode) => k.id === id);
      const idle = on('shift');
      taps(h, 'itdutkbyijgsknyetr'.split(''));
      const code = h.preedit();
      const first = Typing.shown.candidates[0];
      const separator = `${on('shift')} ${on('apostrophe')}`;
      // 就是's part listed alone, its second word taken
      const row = Typing.shown.codeSyllables;
      Typing.tapCode(Array.from(Typing.shown.preedit.substring(0, row[2 * 3 + 1] + 1)).length);
      h.settle();
      const listed = Typing.shown.candidates[0];
      const second = Typing.shown.candidates[1];
      Typing.pick(1, second);
      h.settle();
      const changed = Typing.shown.candidates[0] === first.replace('就是', second);
      taps(h, ['space']);
      const put = field.text === first.replace('就是', second);
      taps(h, ['w', 'q']);
      taps(h, ['apostrophe', 'v']);
      const parted = h.preedit();
      taps(h, ['backspace', 'backspace', 'backspace', 'backspace']);
      // written on, Shift stays: a stroke may start there
      const written: string[] = [];
      taps(h, ['w', 'q']);
      for (let i = 0; i < 2; i++) {
        Typing.flipHandwriting();
        h.settle();
        written.push(`${Typing.shown.writing} ${on('shift')} ${on('apostrophe')}`);
      }
      h.close();
      // on the 14 keys 分词 takes 拼's place while a code is typed
      const grouped = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([WUBI])],
        ['engine/Wubi/Sentence', 'True'], ['wubi_keyboard', 'Keys14']));
      taps(grouped, ['r1c1', 'r1c1', 'apostrophe', 'r3c2']);
      const cut = `${grouped.preedit().includes("'")} ${Typing.shown.table?.lookingUp}`;
      grouped.close();
      expect(code).assertEqual('i tdut kb yijg skny et r');
      expect(first).assertEqual('不知道啊就是可以用的');
      expect(`${idle} ${separator}`).assertEqual('true false true');
      expect(`${listed} ${changed} ${put}`).assertEqual('就是 true true');
      expect(parted).assertEqual("wq'v");
      expect(written.join()).assertEqual('true true false,false false true');
      expect(cut).assertEqual('true false');
    }));
    // @Uat("TBL-467")
    it('wubiPinyinIsTypedInWholeSentences', 0, async () => harnessCase('BoardsHarness/wubiPinyinIsTypedInWholeSentences', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([WUBI_PINYIN])],
        ['engine/WubiPinyin/Sentence', 'True']));
      taps(h, 'trwudzhongguoipnu'.split(''));
      const code = h.preedit();
      const first = Typing.shown.candidates[0];
      const separator = h.scene().keys.some((k: KeyNode) => k.id === 'apostrophe');
      // zhongguo's part listed alone
      const row = Typing.shown.codeSyllables;
      Typing.tapCode(Array.from(Typing.shown.preedit.substring(0, row[2 * 2 + 1] + 1)).length);
      h.settle();
      const listed = Typing.shown.candidates[0];
      Typing.pick(0, listed);
      h.settle();
      taps(h, ['space']);
      const put = field.text;
      h.close();
      expect(`${code} ${first} ${separator} ${listed}`).assertEqual('trwu d zhongguo ipnu 我们在中国学习 true 中国');
      expect(put).assertEqual('我们在中国学习');
    }));
    // @Uat("TBL-463")
    it('erbisMarksAreKeysOfTheirOwnWhereItsTableReadsThem', 0, async () => harnessCase('BoardsHarness/erbisMarksAreKeysOfTheirOwnWhereItsTableReadsThem', async () => {
      const said: string[] = [];
      for (const keyboard of ['Keys18', 'Keys14', 'NineKeys']) {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([ERBI, WUBI])],
          ['erbi_keyboard', keyboard], ['wubi_keyboard', keyboard]));
        taps(h, [keyboard === 'NineKeys' ? '2' : 'r1c1']);
        const before = Typing.shown.preedit.length;
        taps(h, ['semicolon']);
        const read = Typing.shown.preedit.length > before && field.text.length === 0;
        Typing.chooseMethod(WUBI);
        h.settle();
        said.push(`${read} ${h.scene().keys.some((k: KeyNode) => k.id === 'semicolon')}`);
        h.close();
      }
      expect(said.join()).assertEqual('true false,true false,true false');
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
    // the engine's word is not in the field yet there, so a digit of the pad picks, as on the Chinese nine keys
    // @Uat("KB-170")
    it('aDigitOfThePadPicksOnTheEnglishNine', 0, async () => harnessCase('BoardsHarness/aDigitOfThePadPicksOnTheEnglishNine', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_keyboard', 'NineKeys']));
      english(h);
      taps(h, ['4', '6', '6', '3']);
      const second = Typing.shown.candidates[1] ?? '';
      taps(h, ['numbers', '2']);
      h.settle();
      h.close();
      expect(second.length > 0).assertTrue();
      expect(field.text.trim()).assertEqual(second);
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
    // 句首自动大写 turned off is told to the engine there is at the next field, and to the next one as it opens
    // @Uat("EN-47")
    it('theSentenceCapitalsSettingIsToldToEachEngine', 0, async () => harnessCase('BoardsHarness/theSentenceCapitalsSettingIsToldToEachEngine',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['double_space', 'FullStop'], ['english_auto_caps', true]));
        english(h);
        // the words offered after "ok. "
        const offered = (): string => {
          h.type('ok');
          taps(h, ['space', 'space']);
          h.clock.advance(500);
          h.settle();
          const words = Typing.shown.candidates.filter((c: string) => ['the', 'this', 'it'].includes(c.toLowerCase()));
          return words.length === 0 ? `none of ${Typing.shown.candidates.slice(0, 9).join()}` :
            words.every((c: string) => c === c.toLowerCase()) ? 'small' : 'capital';
        };
        const on = offered();
        await h.put('english_auto_caps', false);
        h.switchField(new FakeField());
        const off = offered();
        const opens = Typing.shown.opens;
        Typing.close();
        h.switchField(new FakeField());
        await h.until(() => Typing.shown.opens > opens && Typing.shown.gate === undefined, 20000);
        h.settle();
        const reopened = offered();
        h.close();
        expect(on).assertEqual('capital');
        expect(off).assertEqual('small');
        expect(reopened).assertEqual('small');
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
    // its keywords are typed on letters: opened on 注音, 笔画 or 乱序17 the 26 keys show, their own again after
    // @Uat("QU-342")
    it('quickInputOnKeysWithNoLettersShowsTheTwentySix', 0, async () => harnessCase('BoardsHarness/quickInputOnKeysWithNoLettersShowsTheTwentySix',
      async () => {
        const rows: [string, Map<string, preferences.ValueType>][] = [
          ['注音九键', settings([PINYIN_KEYBOARD, 'ZhuyinNine'])], ['大千', settings([PINYIN_KEYBOARD, 'ZhuyinFull'])],
          ['笔画', settings([ENABLED_METHODS, JSON.stringify([STROKE, ENGLISH])])],
          ['乱序17', settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])], [storedAs(SHUANGPIN_SCHEME), 'Luan17'])]];
        const seen: string[] = [];
        for (const row of rows) {
          const h = await KeyboardHarness.typing(new FakeField(), row[1]);
          const ids = (): string => h.scene().keys.map((k: KeyNode) => k.id).join();
          const own = ids();
          Typing.quickPhrase();
          h.settle();
          const letters = 'qwertyuiopasdfghjklzxcvbnm'.split('').every((c: string) => h.scene().keys.some((k: KeyNode) => k.id === c));
          const typed = letters ? ['g', 'h'].map((k: string) => {
            h.tap(k);
            h.settle();
            return k;
          }).length : 0;
          const code = Typing.shown.preedit;
          for (let i = 0; i <= typed; i++) {
            h.tap('backspace');
            h.settle();
          }
          const left = `${letters} ${code.includes('gh')} ${Typing.shown.quick} ${ids() === own}`;
          Typing.quickPhrase();
          h.settle();
          const again = ids() !== own;
          h.switchField(new FakeField());
          h.settle();
          seen.push(`${row[0]} ${left} ${again} ${ids() === own}`);
          h.close();
        }
        expect(seen.join('; ')).assertEqual(rows.map((r: [string, Map<string, preferences.ValueType>]) => `${r[0]} true true false true true true`).join('; '));
      }));
    // docs/layout-format.md's commands as a key's own tap, and code: whatever Shift is
    // @Uat("ST-720")
    it('anImportedLayoutsCommandsAreTapped', 0, async () => harnessCase('BoardsHarness/anImportedLayoutsCommandsAreTapped', async () => {
      const seen: string[] = [];
      const sends: string[] = ['ime-picker', 'quickphrase', 'unicode', 'newline', 'shortcut:select_all', 'code:U+00E9'];
      let gen = 0;
      for (const send of sends) {
        const h = await KeyboardHarness.typing(new FakeField());
        const q = /<key id="comma"[^>]*\/>/;
        await ownSwapped(h, 'qwerty', q, q, ++gen, (text: string) =>
          text.replace('id="comma" role="comma"', 'id="cmd"').replace('label="{comma}" send="," shortcut="comma"', `label="令" send="${send}"`));
        const field = present(h.field, 'field');
        field.insertTextSync('字');
        h.tap('shift');
        h.settle();
        h.tap('cmd');
        h.settle();
        seen.push([send, h.view.picker.length > 0, Typing.shown.quick, h.preedit().startsWith('Unicode'), field.text.replace('\n', '|'), field.calls.some((c: string) => c.startsWith('extend'))].join(' '));
        h.close();
      }
      expect(seen.join('; ')).assertEqual('ime-picker true false false 字 false; quickphrase false true false 字 false; ' +
        'unicode false false true 字 false; newline false false false 字| false; shortcut:select_all false false false 字 true; ' +
        'code:U+00E9 false false false 字é false');
    }));
    // each tapped with 你好|世界 in the field, on 双拼's nine keys; 清空 takes what is before the cursor, 恢复 after it; 复制 and 剪切 after 全选
    // @Uat("ST-720")
    it('aRowOfEditingKeysEditsTheText', 0, async () => harnessCase('BoardsHarness/aRowOfEditingKeysEditsTheText', async () => {
      const seen: string[] = [];
      const nine = /<key id="backspace"[^>]*\/>/;
      let gen = 0;
      for (const k of EDIT_KEYS) {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
          [storedAs(SHUANGPIN_SCHEME), 'Ziranma'], [SHUANGPIN_KEYBOARD, CUSTOM], [SHUANGPIN_LAYOUT, 'my-nine']));
        await ownSwapped(h, 'nine', nine, nine, ++gen, (text: string) => commandsOnTop(text, ' width="10"', EDIT_KEYS));
        const field = present(h.field, 'field');
        field.insertTextSync('你好世界');
        field.selectByRangeSync({ start: 2, end: 2 });
        h.settle();
        const first = new Map([['restore', 'clear'], ['copy', 'select_all'], ['cut', 'select_all']]).get(k[0]);
        if (first !== undefined) {
          h.tap(first);
          h.settle();
        }
        const before = field.calls.length;
        h.tap(k[0]);
        h.settle();
        const pasted = field.calls.slice(before).includes(`extend ${inputMethodEngine.ExtendAction.PASTE}`);
        seen.push(`${k[0]} ${field.text} ${field.start}-${field.end} ${field.copied} ${pasted}`);
        h.close();
      }
      expect(seen.join('; ')).assertEqual(['field_start 你好世界 0-0  false', 'field_end 你好世界 4-4  false', 'select_to_start 你好世界 0-2  false',
        'select_to_end 你好世界 2-4  false', 'select_all 你好世界 0-4  false', 'copy 你好世界 0-4 你好世界 false', 'cut  0-0 你好世界 false',
        'paste 你好世界 2-2  true', 'clear 世界 0-0  false', 'restore 你好世界 2-2  false'].join('; '));
    }));
    // a board of the user's with 一丨丿丶乛 and the four tones on it: which of some characters each tap leaves, and ⌫ after it
    // @Uat("ST-737")
    it('aRowOfFilterKeysNarrowsTheCandidates', 0, async () => harnessCase('BoardsHarness/aRowOfFilterKeysNarrowsTheCandidates', async () => {
      const nine = /<key id="backspace"[^>]*\/>/;
      const comma = /<key id="comma"[^>]*\/>/;
      const shuang: [string, preferences.ValueType][] = [[ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])], [storedAs(SHUANGPIN_SCHEME), 'Ziranma'],
        [SHUANGPIN_KEYBOARD, CUSTOM]];
      const boards: [string, RegExp, string[], string, [string, preferences.ValueType][]][] = [
        ['nine', nine, ['4', '2', '6'], '好绀搞耗糕', []],
        ['nine', nine, ['4', '5'], '好孩搞耗糕', [...shuang, [SHUANGPIN_LAYOUT, 'my-nine']]],
        ['qwerty', comma, ['h', 'a', 'o'], '好耗薅', []]];
      const taps: string[][] = [['stroke_z'], ['stroke_z', 'stroke_p'], ['tone_1'], ['tone_3'], ['tone_4', 'stroke_h']];
      const seen: string[] = [];
      let gen = 0;
      for (const b of boards) {
        for (const drawing of [DRAWS_NOTHING, DRAWS_STROKES]) {
          const h = await KeyboardHarness.typing(new FakeField(), settings([KEY_DRAWING, drawing], ...b[4]));
          await ownSwapped(h, b[0], b[1], b[1], ++gen, (text: string) => commandsOnTop(text, b[0] === 'nine' ? ' width="11"' : ''));
          const tap = (id: string): void => {
            h.tap(id);
            h.settle();
          };
          const left = (): string => {
            const words = Typing.candidatesFrom(0, 400).words;
            return Array.from(b[3]).filter((c: string) => words.includes(c)).join('');
          };
          FILTER_KEYS.forEach((k: [string, string]) => tap(k[0]));
          const idle = `${h.preedit()}|${present(h.field, 'field').text}|${Typing.shown.candidates.length}`;
          b[2].forEach(tap);
          const typed = h.preedit();
          const all = left();
          const said = taps.map((keys: string[]) => {
            keys.forEach(tap);
            const kept = left();
            // the last of them goes first, what is typed stays
            const back = keys.map((_: string) => {
              tap('backspace');
              return left();
            });
            return `${kept} ${back.join(' ')} ${h.preedit() === typed}`;
          });
          tap('backspace');
          said.push(`${h.preedit().length < typed.length} ${present(h.field, 'field').text}`);
          seen.push(`${idle}; ${all}; ${said.join('; ')}`);
          h.close();
        }
      }
      // by a tone, every one the engine knows of a character counts: 好 has all of them
      const same = (all: string, z: string, first: string, third: string, fourth: string): string =>
        `||0; ${all}; ${z} ${all} true; 好 ${z} ${all} true; ${first} ${all} true; ${third} ${all} true; 耗 ${fourth} ${all} true; true `;
      const wanted = [same('好绀搞耗糕', '好绀', '好糕', '好搞', '好绀耗'), same('好孩搞耗糕', '好孩', '好糕', '好搞', '好耗'),
        same('好耗薅', '好', '好薅', '好', '好耗')];
      expect(seen.join('\n')).assertEqual(wanted.map((w: string) => `${w}\n${w}`).join('\n'));
    }));
    // direction="horizontal": its items side by side
    // @Uat("ST-721")
    it('anImportedLayoutsScrollListMayGoAcross', 0, async () => harnessCase('BoardsHarness/anImportedLayoutsScrollListMayGoAcross', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const slot = /<slot id="side"[^>]*\/>/;
      const across = (): string => h.scene().slots.map((s: SlotNode) => `${s.across}`).join();
      h.tap('numbers');
      h.settle();
      const app = across();
      h.tap('back');
      await h.put(NUMBER_LAYOUT, 'my-number');
      await ownSwapped(h, 'number', slot, slot, 1, (text: string) => text.replace('list="number"', 'list="number" direction="horizontal"'));
      h.tap('numbers');
      h.settle();
      const own = across();
      h.close();
      expect(`${app} ${own}`).assertEqual('false true');
    }));
    // 五笔's 全部字根 at 紧凑: two lines of roots cannot be read, so names, held as names; the roots again at another height
    // @Uat("TBL-51")
    it('wubisAllRootsAreItsNamesAtCompact', 0, async () => harnessCase('BoardsHarness/wubisAllRootsAreItsNamesAtCompact', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([WUBI, ENGLISH])], ['engine/Wubi/KeyLabels', 'Roots']));
      const g = (): string => `${h.key('g').label} ${Object.keys(present(Typing.shown.table, 'table').roots).length}`;
      const standard = g();
      afterCase(() => {
        PANEL_ROOM.compact = false;
      });
      PANEL_ROOM.compact = true;
      h.acts.rebuild();
      const low = g();
      PANEL_ROOM.compact = false;
      h.acts.rebuild();
      const after = g();
      h.close();
      expect(`${low}; ${after === standard}; ${standard.includes('\n')}`).assertEqual('王 0; true; true');
    }));
    // @Uat("QU-321")
    it('aPhraseIsSavedThoughWhenItWasUsedIsNot', 0, async () => harnessCase('BoardsHarness/aPhraseIsSavedThoughWhenItWasUsedIsNot', () => {
      const host = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness-host`;
      const dir = `${host}/data/quickphrase.d`;
      afterCase(() => {
        fileIo.rmdirSync(host);
      });
      // in the way of the file that takes the times' place
      fileIo.mkdirSync(`${dir}/mine.used.new`, true);
      const files = new QuickPhrases(host);
      const put = files.put(null, { key: 'dz', content: '北京', note: '', folder: '', variables: false }, 1);
      expect(put).assertTrue();
      expect(files.list().entries.map((e: QuickPhrase) => e.content).join()).assertEqual('北京');
      expect(fileIo.accessSync(`${dir}/mine.used`)).assertFalse();
    }));
    // @Uat("QU-310")
    it('quickInputsMenuDeletesAnEntryAndUndoesIt', 0, async () => harnessCase('BoardsHarness/quickInputsMenuDeletesAnEntryAndUndoesIt',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const files = new QuickPhrases(`${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness/host`);
        for (let i = 0; i < 20; i++) {
          files.put(null, { key: `k${i}`, content: `text${i}`, note: `note${i}`, folder: '', variables: false }, i + 1);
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
          const p = want.parameters;
          const ask = new PanelAsk(undefined, undefined, undefined, undefined, p?.['phrase'], p?.['key'], p?.['note']);
          wants.push(`${p?.['page']} ${ask.key} ${ask.phrase} ${askedPhrase(files.list().entries, ask)?.note}`);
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
        expect(wants.join()).assertEqual(`${PHRASES_PAGE} ${held.replace('text', 'k')} ${held} ${held.replace('text', 'note')}`);
        expect(gone).assertEqual('false 19 已删除 true');
        expect(back).assertEqual('true 20 true');
      }));

    // with a word half typed a digit on the pad picks, as Android's and the iPhone's; its marks go after the first
    // candidate, and in an address every one is typed
    // @Uat("KB-481")
    it('aDigitOnThePadPicksWithAWordHalfTyped', 0, async () => harnessCase('BoardsHarness/aDigitOnThePadPicksWithAWordHalfTyped',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        taps(h, ['n', 'i']);
        h.settle();
        const words = Typing.candidatesFrom(0, 2).words;
        taps(h, ['numbers', '2']);
        h.settle();
        const picked = `${field.text}|${h.preedit()}`;
        taps(h, ['2']);
        h.settle();
        const typed = field.text;
        taps(h, ['back', 'n', 'i']);
        h.settle();
        const first = Typing.candidatesFrom(0, 1).words[0];
        taps(h, ['numbers', '=']);
        h.settle();
        const marked = field.text;
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        h.switchField(email);
        taps(h, ['n', 'i', 'numbers', '2']);
        h.settle();
        // English's word is in the field already: its digit goes on after it
        taps(h, ['back']);
        const latin = new FakeField();
        h.switchField(latin);
        english(h);
        taps(h, ['t', 'h', 'numbers', '2']);
        h.settle();
        h.close();
        expect(words.length).assertEqual(2);
        expect(picked).assertEqual(`${words[1]}|`);
        expect(typed).assertEqual(`${words[1]}2`);
        expect(marked).assertEqual(`${words[1]}2${first}=`);
        expect(email.text).assertEqual('ni2');
        expect(latin.text).assertEqual('th2');
      }));
    // @Uat("PAN-70", "PAN-39", "PAN-42")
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
        // the symbols over the letters, done with, are not what the emoji on the pad was opened over
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        taps(h, ['numbers']);
        h.acts.openPanel('Emoji');
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        const overEmoji = h.acts.board;
        h.acts.showLayout('Text');
        h.settle();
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
        // the symbols asked for again over themselves, and over the emoji opened there
        h.acts.showLayout('Symbol');
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        seen.push(h.acts.board);
        h.acts.openPanel('Emoji');
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        seen.push(h.acts.board);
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
        expect(overEmoji).assertEqual('Number');
        expect(quick).assertEqual('Text');
        expect(kept).assertEqual('Number Number Number Text Text');
        expect(locks).assertEqual('Number+');
        expect(locked).assertEqual('Number+ Text+ Number+ Number+ Number Number Text');
        expect(unlocked).assertEqual('Number');
        expect(seen.join()).assertEqual('Text');
      }));

    // @Uat("PAN-39")
    it('theNumberPadStaysWhereTheNextKeyHidesTheKeyboardForAMoment', 0, async () => harnessCase('BoardsHarness/theNumberPadStaysWhereTheNextKeyHidesTheKeyboardForAMoment',
      async () => {
        const NEXT = inputMethodEngine.ENTER_KEY_TYPE_NEXT;
        const h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_TEXT, NEXT));
        let n = 0;
        // as an app's →| was seen to: the panel hidden, the next field's start, the panel shown
        const next = (ms: number, pattern: number = inputMethodEngine.PATTERN_TEXT): string => {
          taps(h, ['enter']);
          h.hide();
          h.clock.advance(ms);
          h.switchField(new FakeField(pattern, NEXT, `${++n}`));
          h.acts.shownAgain();
          return h.acts.board;
        };
        taps(h, ['numbers']);
        const kept = [next(20), next(20, inputMethodEngine.PATTERN_NUMBER), next(20), next(20)].join(' ');
        const later = next(2000);
        h.close();
        expect(kept).assertEqual('Number Number Number Number');
        expect(later).assertEqual('Text');
      }));

    // @Uat("ST-693")
    it('aThemesMovingPictureMovesWhileItMayAndStopsWhereItIs', 0, async () => harnessCase('BoardsHarness/aThemesMovingPictureMovesWhileItMayAndStopsWhereItIs',
      async () => {
        // each frame shown, by its colour, in [ms]; the last one stands
        const seen = async (webp: string, may: () => boolean, ms: number, then: (p: MovingPicture) => Promise<string>): Promise<string> => {
          const p = moving(may, undefined);
          p.use('t', webpFile('moving', webp), 80);
          p.built(pictured());
          const shown = await colours(p, ms);
          const after = await then(p);
          p.end();
          return `${shown} ${after} ${p.on}`;
        };
        const colours = async (p: MovingPicture, ms: number): Promise<string> => {
          let out = '';
          const until = Date.now() + ms;
          while (Date.now() < until) {
            if (p.frame !== undefined) {
              const px = new ArrayBuffer(4);
              p.frame.readPixelsSync({ pixels: px, offset: 0, stride: 4, region: { size: { width: 1, height: 1 }, x: 4, y: 4 } });
              // BGRA
              const c = new Uint8Array(px)[2] > 128 ? 'r' : 'b';
              out += out.endsWith(c) ? '' : c;
            }
            await realWait(5);
          }
          return out.length > 4 ? `${out.substring(0, 4)}…` : out;
        };
        let may = true;
        const on = await seen(RED_BLUE, () => may, 1500, async (p: MovingPicture) => {
          may = false;
          await realWait(200);
          const stopped = await colours(p, 300);
          may = true;
          p.shownAgain();
          return `${stopped.length} ${(await colours(p, 1000)).length > 2}`;
        });
        const never = await seen(RED_BLUE, () => false, 400, async () => '');
        const once = await seen(RED_BLUE_ONCE, () => true, 600, async () => '');
        const wide = await seen(RED_BLUE_WIDE, () => true, 300, async () => '');
        expect(on).assertEqual('rbrb… 1 true false');
        expect(never).assertEqual('r  false');
        expect(once).assertEqual('rb  false');
        expect(wide).assertEqual('  false');
      }));

    // @Uat("ST-693")
    it('aMovingPictureIsMarkedThroughItsFirstLoopAndOneThatEndedTheKeyboardIsStill', 0,
      async () => harnessCase('BoardsHarness/aMovingPictureIsMarkedThroughItsFirstLoopAndOneThatEndedTheKeyboardIsStill', async () => {
        const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().cacheDir}/moving-guard`;
        if (fileIo.accessSync(dir)) {
          fileIo.rmdirSync(dir);
        }
        fileIo.mkdirSync(dir);
        const marked = (): boolean => fileIo.accessSync(`${dir}/theme-moving-drawing`);
        const file = webpFile('guarded', RED_BLUE);
        // a keyboard's process: its guard reads the mark the last one left
        const start = (key: string, shown: boolean): MovingPicture => {
          const p = moving(() => true, NATIVE.guard(dir, true));
          p.showing = () => shown;
          p.use(key, file, 80);
          p.built(pictured());
          return p;
        };
        // loaded unseen: nothing decoded, nothing marked
        let p = start('a@1', false);
        await realWait(200);
        const unseen = `${p.on} ${marked()}`;
        // hidden in the first loop, its last frame's wait over or not; shown again, marked till the loop is through
        let up = true;
        p.showing = () => up;
        p.shownAgain();
        const seen = marked();
        up = false;
        p.hidden();
        const hid = marked();
        await realWait(200);
        const stayed = marked();
        up = true;
        p.shownAgain();
        const again = marked();
        await realWait(600);
        const through = `${p.on} ${marked()}`;
        p.end();
        // the page gone in the first loop
        p = start('b@1', true);
        const began = marked();
        p.end();
        const gone = marked();
        // the process ended in it: decoding here goes on, but no loop of 60 ms frames is through yet
        const dies = (): void => {
          const dead = start('b@1', true);
          const mark = fileIo.readTextSync(`${dir}/theme-moving-drawing`);
          dead.end();
          const f = fileIo.openSync(`${dir}/theme-moving-drawing`, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY);
          fileIo.writeSync(f.fd, mark);
          fileIo.closeSync(f);
        };
        // once may be the system's doing: it is tried again
        dies();
        dies();
        p = start('b@1', true);
        await realWait(200);
        const still = `${p.on} ${marked()}`;
        p.end();
        p = start('b@1', true);
        await realWait(200);
        const stillLater = p.on;
        p.end();
        p = start('b@2', true);
        await realWait(200);
        const anew = p.on;
        p.end();
        expect(unseen).assertEqual('false false');
        expect(`${seen} ${hid} ${stayed} ${again}`).assertEqual('true false false true');
        expect(through).assertEqual('true false');
        expect(`${began} ${gone}`).assertEqual('true false');
        expect(`${still} ${stillLater}`).assertEqual('false false false');
        expect(anew).assertTrue();
      }));

    // @Uat("ST-693")
    it('theKeyboardsMovingPictureFollowsEachFieldsSettingsAndTheSceneShown', 0,
      async () => harnessCase('BoardsHarness/theKeyboardsMovingPictureFollowsEachFieldsSettingsAndTheSceneShown', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const floating = STYLE.floating;
        afterCase(() => {
          STYLE.floating = floating;
          MOVING.end();
        });
        STYLE.floating = false;
        const file = webpFile('b', RED_BLUE);
        const picture = '<picture src="b.webp" animated="true"><cut orientation="portrait" file="b.webp"/></picture><style';
        const styles = '<style select="keyboard" fill="picture"/><style select="@floating keyboard" fill="@background"/></theme>';
        const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
        const theme = new SceneTheme(textOf(context.resourceManager, 'scene/pixel.xml').replace('<style', picture)
          .replace('</theme>', styles), false, {}, {}, file.substring(0, file.lastIndexOf('/')));
        const shown = theme.picture();
        Typing.shown.showing = false;
        MOVING.use('harness-moving', shown?.moving, shown?.brightness ?? 0);
        h.acts.theme = theme;
        h.acts.rebuild();
        await realWait(200);
        const unseen = MOVING.on;
        Typing.shown.showing = true;
        MOVING.shownAgain();
        await realWait(200);
        // whether another frame comes
        const moves = async (): Promise<boolean> => {
          await realWait(200);
          const before = MOVING.frame;
          for (let i = 0; i < 40; i++) {
            await realWait(10);
            if (MOVING.frame !== before) {
              return true;
            }
          }
          return false;
        };
        const first = await moves();
        await h.put(KEYBOARD_MOTION, false);
        h.switchField(new FakeField());
        h.settle();
        const off = `${await moves()} ${MOVING.on}`;
        await h.put(KEYBOARD_MOTION, true);
        h.switchField(new FakeField());
        h.settle();
        const back = await moves();
        STYLE.floating = true;
        h.acts.rebuild();
        const elsewhere = `${MOVING.on} ${await moves()}`;
        STYLE.floating = false;
        h.acts.rebuild();
        const here = await moves();
        h.hide();
        const hidden = `${await moves()} ${MOVING.on}`;
        h.close();
        expect(shown?.moving).assertEqual(file);
        expect(unseen).assertFalse();
        expect(first).assertTrue();
        expect(off).assertEqual('false true');
        expect(back).assertTrue();
        expect(elsewhere).assertEqual('false false');
        expect(here).assertTrue();
        expect(hidden).assertEqual('false true');
      }));

    it('aStillPicturesOwnImageGoesOnceItIsMade', 0, async () => harnessCase('BoardsHarness/aStillPicturesOwnImageGoesOnceItIsMade', async () => {
      const density = display.getDefaultDisplaySync().densityPixels;
      const file = webpFile('own', RED_BLUE);
      const files = new ThemeFiles({}, {}, () => {});
      files.show({ portrait: file, blurDp: 0, brightness: 100 });
      const made = present(files.picture(0, 100, 40, 80, density), 'the picture');
      const own = present(files.image(file), 'its image');
      const kept = files.image(file) === own;
      await realWait(3500);
      const same = files.picture(0, 100, 40, 80, density) === made;
      const anew = files.image(file) !== own;
      const another = files.picture(0, 100, 40, 90, density) !== undefined;
      files.release();
      expect(`${kept} ${same} ${anew} ${another}`).assertEqual('true true true true');
    }));

    // the keys docked at a side, the bar over all of it and the side area
    it('aPictureIsKeptAtEachSizeDrawn', 0, async () => harnessCase('BoardsHarness/aPictureIsKeptAtEachSizeDrawn', () => {
      const density = display.getDefaultDisplaySync().densityPixels;
      const files = new ThemeFiles({}, {}, () => {});
      files.show({ portrait: webpFile('sizes', RED_BLUE), blurDp: 0, brightness: 100 });
      const at = (wide: number): ImageBitmap => present(files.picture(0, 100, wide, 80, density), 'the picture');
      const first = [40, 60, 20].map(at);
      const kept = [40, 60, 20].every((wide: number, i: number) => at(wide) === first[i]);
      // a fourth takes the place of the one longest not drawn
      at(50);
      const after = [60, 20].every((wide: number, i: number) => at(wide) === first[i + 1]) && at(40) !== first[0];
      files.release();
      expect(`${kept} ${after}`).assertEqual('true true');
    }));

    it('aPicturesOwnImageGoesThoughAnotherIsShownSince', 0,
      async () => harnessCase('BoardsHarness/aPicturesOwnImageGoesThoughAnotherIsShownSince', async () => {
        const density = display.getDefaultDisplaySync().densityPixels;
        const light = webpFile('light', RED_BLUE);
        const files = new ThemeFiles({}, {}, () => {});
        files.show({ portrait: light, blurDp: 0, brightness: 100 });
        files.picture(0, 100, 40, 80, density);
        const own = present(files.image(light), 'its image');
        files.show({ portrait: webpFile('dark', RED_BLUE), blurDp: 0, brightness: 100 });
        files.picture(0, 100, 40, 80, density);
        await realWait(3500);
        const gone = files.image(light) !== own;
        files.release();
        expect(gone).assertTrue();
      }));

    // @Uat("ST-693")
    it('whatShowsAMovingPictureOnlyDarkensIt', 0, async () => harnessCase('BoardsHarness/whatShowsAMovingPictureOnlyDarkensIt', async () => {
      const density = display.getDefaultDisplaySync().densityPixels;
      const files = new ThemeFiles({}, {}, () => {});
      files.show({ portrait: webpFile('still', RED_BLUE), blurDp: 0, brightness: 80 });
      const alpha = (blurDp: number, brightness: number): number => {
        // its size is in vp whatever unit it draws in
        const g = new OffscreenCanvasRenderingContext2D(4 / density, 4 / density, new RenderingContextSettings(true), LengthMetricsUnit.PX);
        g.drawImage(present(files.picture(blurDp, brightness, 40, 80, density), 'the picture'), 0, 0, 4, 4);
        return Math.round(g.getImageData(1, 1, 1, 1).data[3] / 255 * 100);
      };
      const still = alpha(0, 40);
      files.seeThrough(true);
      const over = [alpha(10, 40), alpha(0, 80), alpha(0, 100)];
      files.release();
      expect(still).assertEqual(100);
      expect(over.join()).assertEqual('50,0,0');
    }));

    // the expanded candidates' side keys, their filter bar and the wide side area are each one of these
    it('aBoardBesideTheKeysDrawsAndHearsItsTaps', 0, async () => harnessCase('BoardsHarness/aBoardBesideTheKeysDrawsAndHearsItsTaps', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const told: string[] = [];
      let drawn = 0;
      const board = new SmallBoard({
        act: (key: KeyNode, act: TouchAct) => told.push(`${act.kind} ${key.id} ${act.n}`),
        under: () => {
          drawn++;
        }
      });
      board.touchedAt(PAGE_DENSITY, () => h.acts.live(), () => h.acts.fieldNow());
      board.draw();
      expect(`${board.laidOut} ${drawn}`).assertEqual('false 0');
      board.px = [240, 600];
      board.paintsAt(PAGE_DENSITY, new Map<string, IconData>(), new NoAssets());
      const layout = new SceneLayout(textOf(present(Typing.resourcesOf(), 'resources'), 'scene/expanded-side.xml'), h.acts.fragments);
      board.shows(h.acts.areaScene('expanded-side', layout, () => h.acts.sideEnv(240, 600, PAGE_DENSITY, [true, true])),
        (k: KeyNode) => h.acts.touchKey(k, '', undefined));
      board.draw();
      expect(`${board.laidOut} ${drawn}`).assertEqual('true 1');
      const b = present(board.scene?.keys.find((k: KeyNode) => k.id === 'page-down'), 'page-down').hit.bounds;
      const at: TouchPoint = { id: 1, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 };
      const fingers = present(board.fingers, 'fingers');
      fingers.down(at, Clock.now(), [1]);
      expect(told.splice(0).filter((t: string) => t.startsWith('pressed')).join()).assertEqual('pressed page-down 1');
      expect(drawn).assertEqual(2);
      h.clock.advance(40);
      fingers.up(at, Clock.now());
      expect(told.splice(0).join()).assertEqual('pressed page-down 0,click page-down 0');
      expect(drawn).assertEqual(3);
      fingers.down(at, Clock.now(), [1]);
      told.splice(0);
      board.cancel();
      expect(told.filter((t: string) => t.startsWith('pressed')).join()).assertEqual('pressed page-down 0');
    }));
  });
}
