import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { ClipCard, SceneTheme, syllableKey } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { ENABLED_METHODS, ENGLISH, PINYIN } from '../../../main/ets/common/InputMethods';
import { CODE_ROW, CODE_ROW_IN_FIELD } from '../../../main/ets/common/SizeStyle';
import { CLIPBOARD } from '../../../main/ets/ime/ClipboardPanel';
import { EMOJI_PANEL } from '../../../main/ets/ime/EmojiPanel';
import { EmojiCategory, PanelRow } from '../../../main/ets/ime/EmojiData';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { CandidateState, cornersOf, pressedOver } from '../../../main/ets/ime/CandidateBar';
import { CodePiece, codePieces } from '../../../main/ets/ime/OverApp';
import { Shown } from '../../../main/ets/ime/Typing';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';

const WUBI = 'engine-wubi';

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[]): void {
  for (const k of keys) {
    h.tap(k);
    h.settle();
  }
}

function fieldWith(text: string, start: number = text.length, end: number = start): FakeField {
  const f = new FakeField();
  f.text = text;
  f.start = start;
  f.end = end;
  return f;
}

// one that shows the code typed, as ArkUI's fields do
function previewing(): FakeField {
  return new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, '', '', true);
}

// the scene's keys, a row a line, each row from the left
function rows(h: KeyboardHarness): string[] {
  const at: Map<number, KeyNode[]> = new Map();
  h.scene().keys.forEach((k: KeyNode) => {
    const top = Math.round(k.bounds.top);
    at.set(top, (at.get(top) ?? []).concat(k));
  });
  return Array.from(at.keys()).sort((a: number, b: number) => a - b).map((top: number) => (at.get(top) ?? [])
    .sort((a: KeyNode, b: KeyNode) => a.bounds.left - b.bounds.left).map((k: KeyNode) => k.id).join(' '));
}

// one of a split keyboard's two of a letter, by its place from the left
function tapNth(h: KeyboardHarness, id: string, n: number): void {
  const key = h.scene().keys.filter((k: KeyNode) => k.id === id).sort((a: KeyNode, b: KeyNode) => a.bounds.left - b.bounds.left)[n];
  const b = present(key, `${id} ${n}`).hit.bounds;
  const x = (b.left + b.right) / 2;
  const y = (b.top + b.bottom) / 2;
  const fingers = present(h.acts.fingers, 'fingers');
  fingers.down({ id: 800, x: x, y: y }, h.clock.now(), [800]);
  h.clock.advance(40);
  fingers.up({ id: 800, x: x, y: y }, h.clock.now());
  h.settle();
}

function clip(text: string, at: number): void {
  present(Typing.clips(), 'the clipboard').add(text, at, 50);
}

function idOf(text: string): number {
  return present(CLIPBOARD.list.find((c: ClipCard) => c.shown === text), text).id;
}

export default function panelsHarnessTest() {
  describe('PanelsHarness', () => {
    // @Uat("SET-03", "SET-08")
    it('pinyinAndEnglishAndTheGlobeGoesRound', 0, async () => harnessCase('PanelsHarness/pinyinAndEnglishAndTheGlobeGoesRound',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const enabled = Typing.enabledMethods().join(' ');
        const face = (): string => `${Typing.shown.im} ${h.key('space').label} ${h.key('q').id}`;
        const seen = [face()];
        taps(h, ['lang']);
        seen.push(face());
        taps(h, ['lang']);
        seen.push(face());
        h.close();
        expect(enabled).assertEqual(`${PINYIN} ${ENGLISH}`);
        expect(seen.join()).assertEqual(`${PINYIN} 拼音 q,${ENGLISH} 英文 q,${PINYIN} 拼音 q`);
      }));
    // @Uat("SET-26")
    it('theGlobeAfterAWhileGoesBackToTheLastUsed', 0, async () => harnessCase('PanelsHarness/theGlobeAfterAWhileGoesBackToTheLastUsed',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([PINYIN, ENGLISH, WUBI])]));
        const seen: string[] = [];
        const globe = (waitMs: number): void => {
          h.clock.advance(waitMs);
          taps(h, ['lang']);
          seen.push(Typing.shown.im.replace('engine-', '').replace('keyboard-', ''));
        };
        globe(3000);
        globe(300);
        h.switchField(new FakeField(inputMethodEngine.PATTERN_PASSWORD));
        const password = `${Typing.shown.plain}`;
        h.switchField(new FakeField());
        seen.push(`(${Typing.shown.im.replace('engine-', '')})`);
        globe(2000);
        globe(2000);
        globe(2000);
        globe(2000);
        globe(300);
        globe(300);
        const quick = seen.splice(0).join(' ');
        await h.put('quick_switch_input_methods', false);
        h.switchField(new FakeField());
        globe(2000);
        globe(2000);
        h.close();
        expect(password).assertEqual('true');
        expect(quick).assertEqual('us wubi (wubi) pinyin wubi pinyin wubi us pinyin');
        expect(seen.join(' ')).assertEqual('us wubi');
      }));
    // @Uat("T9-01", "T9-03")
    it('theNineKeysAndTheirSyllableColumn', 0, async () => harnessCase('PanelsHarness/theNineKeysAndTheirSyllableColumn', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'NineKeys']));
      const keys = rows(h);
      const one = h.key('1').label;
      const two = h.key('2').label;
      const idle = Typing.shown.syllables.length;
      taps(h, ['6', '4']);
      const column = Typing.shown.syllables.slice();
      const at = column.indexOf('mi');
      Typing.key(syllableKey(at, Typing.shown.syllablesId) ?? '');
      h.settle();
      const code = h.preedit();
      const words = Typing.shown.candidates.slice(0, 5);
      h.close();
      expect(keys.join(' / ')).assertEqual('1 2 3 backspace / 4 5 6 reset / 7 8 9 0 / symbols numbers space lang enter');
      expect(one).assertEqual('：；～');
      expect((two ?? '').toUpperCase()).assertEqual('ABC');
      expect(idle).assertEqual(0);
      expect(column.includes('ni') && at >= 0 && column.includes('o')).assertTrue();
      expect(code.replace('|', '')).assertEqual('mi');
      expect(words.includes('米') || words.includes('密')).assertTrue();
      expect(words.includes('你')).assertFalse();
    }));
    // @Uat("T9-18")
    it('theNumberPadsDigitsAreDigitsUnderTheNineKeys', 0, async () =>
      harnessCase('PanelsHarness/theNumberPadsDigitsAreDigitsUnderTheNineKeys', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys']));
        taps(h, ['numbers', '2', '3']);
        const digits = `${field.text}|${h.preedit()}`;
        const next = new FakeField();
        taps(h, ['back']);
        h.switchField(next);
        taps(h, ['6', '4', 'numbers']);
        const first = Typing.shown.candidates[0];
        taps(h, ['1']);
        const picked = `${next.text}|${h.preedit()}`;
        h.close();
        expect(digits).assertEqual('23|');
        expect(picked).assertEqual(`${first}|`);
      }));
    // @Uat("T9-58")
    it('englishHasItsOwnKeyboard', 0, async () => harnessCase('PanelsHarness/englishHasItsOwnKeyboard', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'NineKeys']));
      const seen: string[] = [];
      const note = (): void => {
        seen.push(`${h.acts.shownBoard()} ${h.key('space').label}`);
      };
      note();
      taps(h, ['lang']);
      note();
      taps(h, ['lang']);
      note();
      await h.put('english_keyboard', 'NineKeys');
      h.switchField(new FakeField());
      taps(h, ['lang']);
      note();
      const shift = h.key('shift').id;
      taps(h, ['lang']);
      note();
      h.close();
      expect(seen.join()).assertEqual('Nine 拼音,Text 英文,Nine 拼音,EnglishNine 英文,Nine 拼音');
      expect(shift).assertEqual('shift');
    }));
    // @Uat("PAN-01")
    it('theNumberPadAndBack', 0, async () => harnessCase('PanelsHarness/theNumberPadAndBack', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      taps(h, ['numbers']);
      const pad = rows(h).join(' / ');
      const symbols = h.key('symbols').bounds;
      const back = h.key('back').bounds;
      const column = h.key('1').bounds;
      taps(h, ['4', '2', 'back']);
      const after = h.acts.shownBoard();
      h.close();
      expect(pad).assertEqual('1 2 3 backspace / 4 5 6 space / 7 8 9 = / symbols back 0 . enter');
      expect(Math.abs(symbols.right - back.left) < 2 && Math.abs(back.right - column.right) < 2).assertTrue();
      expect(field.text).assertEqual('42');
      expect(after).assertEqual('Text');
    }));
    // @Uat("PAN-02", "PAN-16", "PAN-17", "PAN-20", "LC-05")
    it('aNumbersFieldOpensOnThePadAndLeavesItBehind', 0, async () =>
      harnessCase('PanelsHarness/aNumbersFieldOpensOnThePadAndLeavesItBehind', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        taps(h, ['numbers']);
        const plain = rows(h).join(' / ');
        taps(h, ['back']);
        const seen: string[] = [];
        for (const pattern of [inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_DATETIME]) {
          h.switchField(new FakeField(pattern));
          seen.push(`${h.acts.shownBoard()} ${rows(h).join(' / ') === plain}`);
          h.switchField(new FakeField());
          seen.push(h.acts.shownBoard());
        }
        h.switchField(new FakeField(inputMethodEngine.PATTERN_PHONE));
        taps(h, ['back']);
        seen.push(h.acts.shownBoard());
        taps(h, ['numbers']);
        seen.push(`${h.acts.shownBoard()} ${h.key('=').id}`);
        h.close();
        expect(seen.join()).assertEqual('Number true,Text,Number true,Text,Number true,Text,Text,Number =');
      }));
    // @Uat("PAN-09")
    it('theEmojiPanelsTabsAndAnEmojiTyped', 0, async () => harnessCase('PanelsHarness/theEmojiPanelsTabsAndAnEmojiTyped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.acts.openPanel('Emoji');
      const tabs = EMOJI_PANEL.tabs.map((t: EmojiCategory) => t.name);
      const nature = tabs.indexOf('动物与自然');
      EMOJI_PANEL.show(nature);
      const shown = EMOJI_PANEL.tab;
      const listed = EMOJI_PANEL.rows.some((r: PanelRow) => r.category === nature && r.cells.includes('🐱'));
      EMOJI_PANEL.pick('🐱');
      h.settle();
      const board = h.acts.shownBoard();
      h.close();
      EMOJI_PANEL.close();
      expect(tabs.join(' ')).assertEqual('最近使用 笑脸 人物 动物与自然 食物与饮料 旅行与地点 活动 物品 符号 旗帜');
      expect(shown).assertEqual(nature);
      expect(listed).assertTrue();
      expect(field.text).assertEqual('🐱');
      expect(board).assertEqual('Emoji');
    }));
    // @Uat("TB-77")
    it('theClipboardLockedStaysForMore', 0, async () => harnessCase('PanelsHarness/theClipboardLockedStaysForMore', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['clipboard_return_after_paste', true]));
      const now = Date.now();
      clip('公园', now - 2000);
      clip('散步', now - 1000);
      const open = (): void => {
        Typing.openClipboard();
        CLIPBOARD.open();
        h.settle();
      };
      open();
      CLIPBOARD.locked = true;
      CLIPBOARD.paste(idOf('散步'));
      h.settle();
      CLIPBOARD.paste(idOf('公园'));
      h.settle();
      const locked = `${field.text} ${Typing.shown.clipboard}`;
      CLIPBOARD.locked = false;
      CLIPBOARD.paste(idOf('公园'));
      h.settle();
      const unlocked = `${field.text} ${Typing.shown.clipboard}`;
      CLIPBOARD.close();
      open();
      CLIPBOARD.locked = true;
      CLIPBOARD.act('Split', { id: idOf('公园'), actions: [] });
      const pieces = CLIPBOARD.pieces.length;
      CLIPBOARD.pick(0);
      CLIPBOARD.commitPieces();
      h.settle();
      const split = `${field.text.length > 6} ${Typing.shown.clipboard} ${CLIPBOARD.pieces.length === pieces} ${CLIPBOARD.picked.length}`;
      CLIPBOARD.locked = false;
      CLIPBOARD.close();
      Typing.shown.clipboard = false;
      h.close();
      expect(locked).assertEqual('散步公园 true');
      expect(unlocked).assertEqual('散步公园公园 false');
      expect(pieces > 0).assertTrue();
      expect(split).assertEqual('true true true 0');
    }));
    // @Uat("TB-430")
    it('theClipboardFiltersByKind', 0, async () => harnessCase('PanelsHarness/theClipboardFiltersByKind', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const now = Date.now();
      ['SF0000000000012', 'https://example.com/a', '张三 13800000002 小熊路18号', '明天见'].forEach((text: string, i: number) => clip(text, now - 4000 + i));
      Typing.openClipboard();
      CLIPBOARD.open();
      h.settle();
      const shown = (): string => CLIPBOARD.list.map((c: ClipCard) => c.shown).join('|');
      await h.until(() => CLIPBOARD.offered === 7, 5000);
      CLIPBOARD.choose(1);
      const numbers = shown();
      CLIPBOARD.choose(4);
      const addresses = shown();
      CLIPBOARD.remove(idOf('张三 13800000002 小熊路18号'));
      await h.until(() => CLIPBOARD.chosen === 0, 5000);
      const offered = CLIPBOARD.offered;
      const all = CLIPBOARD.list.length;
      CLIPBOARD.close();
      Typing.shown.clipboard = false;
      h.close();
      expect(numbers).assertEqual('张三 13800000002 小熊路18号|SF0000000000012');
      expect(addresses).assertEqual('张三 13800000002 小熊路18号');
      expect(offered).assertEqual(3);
      expect(all).assertEqual(3);
    }));
    // @Uat("LS-03", "LS-04")
    it('bothHalvesOfASplitKeyboardType', 0, async () => harnessCase('PanelsHarness/bothHalvesOfASplitKeyboardType', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      STYLE.splits = true;
      try {
        h.resize(PAGE_WIDTH * 2, PAGE_HEIGHT);
        const split = rows(h);
        const middle = PAGE_WIDTH;
        const gapped = h.scene().keys.filter((k: KeyNode) => k.id !== 'space')
          .every((k: KeyNode) => k.bounds.right <= middle || k.bounds.left >= middle);
        const space = h.key('space').bounds;
        const edges = h.key('q').hit.bounds.left < 30 && h.key('p').hit.bounds.right > PAGE_WIDTH * 2 - 30;
        taps(h, ['w', 'o', 'm', 'e', 'n', 'space']);
        const typed = field.text;
        taps(h, ['lang']);
        for (const id of ['g', 'v']) {
          tapNth(h, id, 0);
          tapNth(h, id, 1);
        }
        const same = Typing.shown.candidates.includes('ggvv');
        h.close();
        expect(split.slice(0, 3).join(' / ')).assertEqual('q w e r t y u i o p / a s d f g g h j k l / shift z x c v v b n m backspace');
        expect(gapped).assertTrue();
        expect(space.left < middle && space.right > middle).assertTrue();
        expect(edges).assertTrue();
        expect(typed).assertEqual('我们');
        expect(same).assertTrue();
      } finally {
        STYLE.splits = false;
      }
    }));
    // @Uat("LC-03", "LC-04")
    it('whatIsHalfTypedStaysInNeitherField', 0, async () => harnessCase('PanelsHarness/whatIsHalfTypedStaysInNeitherField', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      const other = new FakeField();
      h.switchField(other);
      const clean = `${first.text}|${other.text}|${h.preedit()}|${Typing.shown.candidates.length}`;
      h.type('ni');
      h.hide();
      h.acts.shownAgain();
      h.switchField(first);
      const back = `${h.preedit()}|${Typing.shown.candidates.length}`;
      h.type('hao');
      taps(h, ['space']);
      h.close();
      expect(clean).assertEqual('|||0');
      expect(back).assertEqual('|0');
      expect(first.text).assertEqual('好');
      expect(other.text).assertEqual('');
    }));
    // @Uat("LC-06", "LC-07")
    it('anotherFieldShowsTheLettersAndHidingKeepsTheInputMethod', 0, async () =>
      harnessCase('PanelsHarness/anotherFieldShowsTheLettersAndHidingKeepsTheInputMethod', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        taps(h, ['symbols']);
        const open = h.acts.shownBoard();
        h.switchField(new FakeField());
        const next = h.acts.shownBoard();
        taps(h, ['lang']);
        h.hide();
        h.acts.shownAgain();
        h.switchField(new FakeField());
        const im = Typing.shown.im;
        h.close();
        expect(`${open} ${next}`).assertEqual('Symbol Text');
        expect(im).assertEqual(ENGLISH);
      }));
    // the code in the field as it is typed, gone from it as a word is picked or the keyboard hides
    // @Uat("LC-21")
    it('theCodeInTheFieldLeavesWithTheWordOrTheKeyboard', 0, async () =>
      harnessCase('PanelsHarness/theCodeInTheFieldLeavesWithTheWordOrTheKeyboard', async () => {
        const field = previewing();
        const h = await KeyboardHarness.typing(field, settings([CODE_ROW, CODE_ROW_IN_FIELD]));
        h.type('nihao');
        const typing = `${field.text} ${field.preview}|${h.preedit()}`;
        taps(h, ['space']);
        const picked = `${field.text}|${field.preview}`;
        h.type('ni');
        // ⌄
        Typing.hideKeyboard();
        h.hide();
        const hidden = `${field.text}|${field.preview}`;
        h.close();
        expect(typing).assertEqual(' ni hao|');
        expect(picked).assertEqual('你好|');
        expect(hidden).assertEqual('你好|');
      }));
    // @Uat("LC-22")
    it('whatIsSelectedStaysWhileTyping', 0, async () => harnessCase('PanelsHarness/whatIsSelectedStaysWhileTyping', async () => {
      const field = previewing();
      field.text = '前面选中的后面';
      field.start = 2;
      field.end = 4;
      const h = await KeyboardHarness.typing(field, settings([CODE_ROW, CODE_ROW_IN_FIELD]));
      const seen: string[] = [];
      const note = (): void => {
        seen.push(`${field.text} ${field.start} ${field.end}`);
      };
      h.type('ni');
      note();
      const code = h.preedit();
      h.swipe('backspace', 0, -1.5);
      note();
      const cleared = h.preedit();
      h.type('ni');
      h.hide();
      note();
      h.close();
      expect(code).assertEqual('ni');
      expect(cleared).assertEqual('');
      expect(seen.join()).assertEqual(['前面选中的后面 2 4', '前面选中的后面 2 4', '前面选中的后面 2 4'].join());
    }));
    // the page asks at each layout of the bar whether the scenes moved, and for the looks again where they did
    // @Uat("TB-446")
    it('theThemesLooksComeAgainAsTheWindowTurns', 0, async () => harnessCase('PanelsHarness/theThemesLooksComeAgainAsTheWindowTurns', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const res = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager;
      const themed = (styles: string): SceneTheme =>
        new SceneTheme(textOf(res, 'scene/pixel.xml').replace('</theme>', `${styles}</theme>`), false, {}, {}, undefined);
      const bar = new CandidateState();
      const plain = themed('');
      bar.scened(plain, false);
      expect(bar.shell?.toolOnIcon).assertEqual(plain.colors()['accentKey']);
      expect(bar.shell?.cursor === undefined && bar.shell?.editingFill === undefined && bar.shell?.sideFill === undefined).assertTrue();
      const theme = themed('<style select="picker:selected categories" fill="#0a0b0c"/><style select="toolbar:selected" icon-color="#4aa3ff"/><style select="clipboard" fill="#112233" radius="3dp"/>' +
        '<style select="@landscape toolbar:selected" icon-color="#ff0000"/><style select="@landscape candidate" color="#00ff00"/>');
      bar.scened(theme, false);
      expect(bar.scenesMoved(false)).assertFalse();
      expect(bar.tabs?.shownSide).assertEqual(0xff0a0b0c);
      expect(`${bar.shell?.toolOnIcon} ${bar.shell?.clipboardFill}`).assertEqual(`${0xff4aa3ff} ${0xff112233}`);
      expect(cornersOf(bar.shell?.clipboardRadius, 8).topLeft).assertEqual(3);
      expect(bar.scenesMoved(true)).assertTrue();
      bar.scened(theme, true);
      expect(`${bar.shell?.toolOnIcon} ${bar.look?.plain.color}`).assertEqual(`${0xffff0000} ${0xff00ff00}`);
      expect(pressedOver(0x80ffffff, 0xff000000)).assertEqual(0xff808080);
      h.close();
    }));
    // @Uat("PY-183")
    it('aPieceReadOtherThanAsTypedIsToldApart', 0, async () => harnessCase('PanelsHarness/aPieceReadOtherThanAsTypedIsToldApart', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      h.type('zhonguo');
      const read = Typing.shown.corrected.length;
      h.close();
      expect(read).assertEqual(2);
      const s = new Shown();
      s.aux = '拼';
      s.code = 'ni| hoa';
      s.preedit = 'ni hoa';
      s.codeCursor = 2;
      s.corrected = [3, 5];
      const told = (from: number): string => codePieces(s, `拼${s.code}`, from).map((p: CodePiece) => `${p.text}:${p.kind}`).join();
      expect(told(0)).assertEqual('拼ni:plain,|:cursor, :plain,hoa:corrected');
      expect(told(5)).assertEqual('…:plain,hoa:corrected');
    }));
    // @Uat("QU-32")
    it('unicodeOpenListsNothingOfTheClipboard', 0, async () => harnessCase('PanelsHarness/unicodeOpenListsNothingOfTheClipboard',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        clip('公园', Date.now());
        const seen: string[] = [];
        for (const pattern of [inputMethodEngine.PATTERN_TEXT, inputMethodEngine.PATTERN_PASSWORD]) {
          h.switchField(new FakeField(pattern));
          h.hold('numbers', 700);
          seen.push(`${Typing.shown.aux}|${Typing.shown.candidates.join('')}`);
          taps(h, ['backspace']);
          seen.push(Typing.shown.aux);
        }
        h.close();
        // a password's keyboard is the system's; ours, brought up there all the same, opens and lists nothing
        expect(seen.join()).assertEqual(['Unicode：打英文名（arrow）或编码（2192）找字符|', '', '|', ''].join());
      }));

    it('aRestoreThatDidNotReadIsToldOnceNothingElseIsSaid', 0,
      async () => harnessCase('PanelsHarness/aRestoreThatDidNotReadIsToldOnceNothingElseIsSaid', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const aside = `${h.engineDir()}/learn.restore.unreadable`;
        fileIo.mkdirSync(aside);
        fileIo.closeSync(fileIo.openSync(`${aside}/learning.fxlb`, fileIo.OpenMode.CREATE));
        // as the engine opened its look is still to come
        Typing.tell('先说的', undefined, undefined, 60000);
        h.clock.advance(4000);
        const first = Typing.shown.said;
        h.clock.advance(60000);
        h.switchField(new FakeField());
        const then = Typing.shown.said;
        h.close();
        expect(first).assertEqual('先说的');
        expect(then).assertContain('恢复的备份里学到的读不出来');
      }));
  });
}
