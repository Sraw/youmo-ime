import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { clipActions, ClipCard, ClipChip, SceneTheme, syllableKey } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { Want } from '@kit.AbilityKit';
import { afterCase, harnessCase, present } from './Strict';
import { BAR_NAMES, BAR_WORKS } from '../../../main/ets/common/BarButtons';
import { LONG_PRESS_DELAY } from '../../../main/ets/common/Settings';
import { EDITING } from '../../../main/ets/ime/TextEditPanel';
import { act } from '../../../main/ets/ime/Toolbar';
import { Typing } from '../../../main/ets/ime/Typing';
import { CLIPBOARD_PAGE, ENABLED_METHODS, ENGLISH, KEYBOARD_PAGES, KEYS_PAGE, PINYIN } from '../../../main/ets/common/InputMethods';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { CODE_ROW, CODE_ROW_IN_FIELD } from '../../../main/ets/common/SizeStyle';
import { CLIPBOARD, MenuLine, SweepScroll } from '../../../main/ets/ime/ClipboardPanel';
import { chipName, PanelAsk } from '../../../main/ets/common/QuickPhrases';
import { EMOJI_PANEL } from '../../../main/ets/ime/EmojiPanel';
import { EmojiCategory, PanelRow } from '../../../main/ets/ime/EmojiData';
import { styleKey } from '../../../main/ets/common/StyleSettings';
import { CandidateState, cornersOf, hidesKeyboard, holdMs, pressedOver } from '../../../main/ets/ime/CandidateBar';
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

function splits(on: boolean): void {
  [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), on ? 'SPLIT' : 'NORMAL'));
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
    // @Uat("PAN-192")
    it('whatIsPickedInTheAppsOwnBoxesIsNotAmongTheRecentlyUsed', 0, async () =>
      harnessCase('PanelsHarness/whatIsPickedInTheAppsOwnBoxesIsNotAmongTheRecentlyUsed', async () => {
      const box = (app: string): FakeField =>
        new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, '', app);
      const own = box(abilityDelegatorRegistry.getAbilityDelegator().getAppContext().applicationInfo.name);
      const h = await KeyboardHarness.typing(own);
      const recent = (): string => {
        EMOJI_PANEL.open('Emoji');
        return EMOJI_PANEL.rows.filter((r: PanelRow) => r.category === 0).map((r: PanelRow) => r.cells.join('')).join('');
      };
      h.acts.openPanel('Emoji');
      EMOJI_PANEL.pick('🐙');
      h.settle();
      const inOwn = recent();
      const others = box('com.example.chat');
      h.switchField(others);
      h.acts.openPanel('Emoji');
      EMOJI_PANEL.pick('🐙');
      h.settle();
      const inOthers = recent();
      EMOJI_PANEL.close();
      h.close();
      expect(`${own.text} ${others.text}`).assertEqual('🐙 🐙');
      expect(inOwn.includes('🐙')).assertFalse();
      expect(inOthers.includes('🐙')).assertTrue();
    }));
    // @Uat("PAN-191")
    it('whatWasLeftOpenIsThereForTheNextProcess', 0, async () => harnessCase('PanelsHarness/whatWasLeftOpenIsThereForTheNextProcess', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      // the settings as a new process has them: its files' alone
      const again = (): void => {
        const s = Typing.settingsNow();
        s.symbolsLocked = false;
        s.lastPicker = 'Emoji';
        s.clipboardPage = 'Recent';
        CLIPBOARD.favorites = false;
        h.switchField(new FakeField());
        h.settle();
      };
      const opened = (): string => {
        let to = '';
        act('emoji', (board: string) => {
          to = board;
        });
        return to;
      };
      h.acts.act(h.scene().keys[0], 'panel-lock');
      h.acts.act(h.scene().keys[0], 'picker:Emoticon');
      EMOJI_PANEL.close();
      CLIPBOARD.open();
      CLIPBOARD.show(true);
      CLIPBOARD.leave();
      again();
      const kept = `${h.acts.locked} ${opened()}`;
      CLIPBOARD.open();
      const page = CLIPBOARD.favorites;
      CLIPBOARD.leave();
      CLIPBOARD.copies++;
      CLIPBOARD.open();
      const copied = CLIPBOARD.favorites;
      CLIPBOARD.leave();
      const backup = h.store().appValues();
      const carried = `${backup?.get('symbol_panel_locked')} ${backup?.has('last_picker_type')} ${backup?.has('clipboard_page')}`;
      // a command opens its own and leaves the emoji key's as it was
      h.acts.command('emoji');
      again();
      const after = opened();
      EMOJI_PANEL.close();
      h.close();
      expect(kept).assertEqual('true Emoticon');
      expect(page).assertTrue();
      expect(copied).assertFalse();
      expect(carried).assertEqual('true false false');
      expect(after).assertEqual('Emoticon');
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
    // the texts of 收藏's folders, each after its name; a clip in none under 全部 alone
    const kept = (): string => {
      CLIPBOARD.show(true);
      const named = CLIPBOARD.folders.map((f: string) => {
        CLIPBOARD.choose(0, f);
        return `${f}:${CLIPBOARD.list.map((c: ClipCard) => c.shown).join(' ')}`;
      });
      CLIPBOARD.choose(0);
      return `${CLIPBOARD.list.map((c: ClipCard) => c.shown).join(' ')}|${named.join('|')}`;
    };
    // a line of the menu open now
    const line = (text: string): void => present(CLIPBOARD.menuLines().find((l: MenuLine) => l.text === text), text).run();
    const lines = (): string => CLIPBOARD.menuLines().map((l: MenuLine) => (l.on ? '✓' : '') + l.text).join(' ');
    const hold = (text: string): void => {
      const c = present(CLIPBOARD.list.find((c: ClipCard) => c.shown === text), text);
      CLIPBOARD.menu = { id: c.id, folder: c.folder, actions: clipActions(CLIPBOARD.favorites, false) };
    };
    const openWith = async (folders: string[], texts: string[]): Promise<KeyboardHarness> => {
      const h = await KeyboardHarness.typing(new FakeField());
      const now = Date.now();
      texts.forEach((t: string, i: number) => clip(t, now - 5000 + i));
      folders.forEach((f: string) => present(Typing.clips(), 'the clipboard').newFolder(f, null, now));
      Typing.openClipboard();
      CLIPBOARD.open();
      CLIPBOARD.show(false);
      h.settle();
      return h;
    };
    const shut = (h: KeyboardHarness): void => {
      CLIPBOARD.close();
      Typing.shown.clipboard = false;
      h.close();
    };
    const chips = (): string => CLIPBOARD.row.map((c: ClipChip) => chipName(c)).join(' ');

    // nothing of clearing but where the file does not read
    // @Uat("PR-152")
    it('aClipboardBusyOrUnwrittenIsNotToBeCleared', 0, async () => harnessCase('PanelsHarness/aClipboardBusyOrUnwrittenIsNotToBeCleared', async () => {
      const h = await openWith([], ['明天见']);
      const dir = h.clipboardDir();
      const told = (): string => {
        Typing.shown.said = '';
        CLIPBOARD.open();
        return `${CLIPBOARD.unread ? CLIPBOARD.trouble.id : CLIPBOARD.page.map((c: ClipCard) => c.shown).join(' ')}|${Typing.shown.said}`;
      };
      const write = (name: string, text: string): void => {
        const f = fileIo.openSync(`${dir}/${name}`, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
        fileIo.writeSync(f.fd, text);
        fileIo.closeSync(f);
      };
      const lock = fileIo.openSync(`${dir}/.lock`, fileIo.OpenMode.READ_WRITE);
      // a panel's reading on another thread may still have it
      await h.until(() => {
        try {
          lock.tryLock(true);
          return true;
        } catch (_) {
          return false;
        }
      }, 5000);
      const busy = told();
      fileIo.closeSync(lock);
      // a restore's wait, and cannot be written in (a disk cannot be full here: youmo-kept's tests)
      write('favorites-to-merge.json', '{"v":1,"items":[{"text":"公园","time":1}]}');
      fileIo.mkdirSync(`${dir}/clips.json.new`);
      const unwritten = told();
      fileIo.rmdirSync(`${dir}/clips.json.new`);
      const freed = told();
      write('favorites-to-merge.json', '{');
      const lost = `${told()} ${told()}`;
      CLIPBOARD.show(true);
      const favorites = CLIPBOARD.page.map((c: ClipCard) => c.shown).join(' ');
      CLIPBOARD.show(false);
      write('clips.json', '{');
      const broken = told();
      present(Typing.clips(), 'the clipboard').clear(Date.now());
      shut(h);
      expect(busy).assertEqual('clip-busy|剪贴板正忙，过一会儿再试');
      expect(unwritten).assertEqual('明天见|上次恢复的收藏还没放进来：剪贴板现在用不了，过一会儿再试');
      expect(freed).assertEqual('明天见|');
      expect(lost).assertEqual('明天见|上次恢复的收藏读不出，没有放进来，可以把那份备份再恢复一次 明天见|');
      expect(favorites).assertEqual('公园');
      expect(broken).assertEqual('clip-unread|剪贴板现在读不出，过一会儿再试');
    }));

    // @Uat("TB-435")
    it('aClipGoesStraightIntoAFolder', 0, async () => harnessCase('PanelsHarness/aClipGoesStraightIntoAFolder', async () => {
      const h = await openWith(['工作', '家'], ['明天见', 'https://example.com/a', '13800000001']);
      hold('明天见');
      const first = lines();
      line('收藏到… ▸');
      const second = lines();
      line('工作');
      const said = [Typing.shown.said];
      hold('https://example.com/a');
      line('收藏到… ▸');
      line('家');
      said.push(Typing.shown.said);
      hold('13800000001');
      line('收藏');
      said.push(Typing.shown.said);
      const open = CLIPBOARD.menuOpen();
      await h.until(() => CLIPBOARD.offered === 3, 5000);
      const recent = chips();
      const all = kept();
      await h.until(() => CLIPBOARD.offered === 3, 5000);
      const row = chips();
      CLIPBOARD.choose(0, '工作');
      CLIPBOARD.open();
      CLIPBOARD.show(true);
      const again = `${CLIPBOARD.folder}|${CLIPBOARD.list.length}`;
      CLIPBOARD.choose(0, '工作');
      CLIPBOARD.show(false);
      CLIPBOARD.show(true);
      const back = CLIPBOARD.folder;
      shut(h);
      expect(first).assertEqual('收藏 收藏到… ▸ 切词 编辑 存为快速输入 分享 删除');
      expect(second).assertEqual('工作 家 新建分类');
      expect(said.join()).assertEqual('已收藏到「工作」,已收藏到「家」,已收藏');
      expect(open).assertFalse();
      expect(recent).assertEqual('全部 号码 链接');
      expect(all).assertEqual('13800000001 https://example.com/a 明天见|工作:明天见|家:https://example.com/a');
      expect(row).assertEqual('全部 工作 家 号码 链接 ＋');
      expect(again).assertEqual('|3');
      expect(back).assertEqual('');
    }));

    // the names are typed in the app: what the keyboard asks it for, and nothing kept till then
    // @Uat("TB-436")
    it('aFoldersNameIsAskedOfTheApp', 0, async () => harnessCase('PanelsHarness/aFoldersNameIsAskedOfTheApp', async () => {
      const h = await openWith([], ['明天见', '后天见']);
      const pages: string[] = [];
      afterCase(() => {
        Typing.pageStarter = undefined;
      });
      Typing.pageStarter = async (want: Want) => {
        const p = want.parameters;
        const ask = new PanelAsk(p?.['clip'], p?.['add'], p?.['scroll'], p?.['folder']);
        pages.push(`${p?.['page'] === CLIPBOARD_PAGE} ${ask.clip === undefined ? 'no clip' : 'clip'} ${ask.add} ${ask.folder}`);
      };
      hold('明天见');
      line('收藏');
      const one = kept();
      const none = chips();
      CLIPBOARD.show(false);
      hold('后天见');
      const id = present(CLIPBOARD.menu, 'its menu').id;
      line('收藏到… ▸');
      const only = lines();
      line('新建分类');
      const before = kept();
      // as the app's form does
      const made = present(Typing.clips(), 'the clipboard').newFolder(' 工作 ', id, Date.now());
      const after = kept();
      const row = chips();
      CLIPBOARD.held = '工作';
      line('改名');
      hold('明天见');
      line('移到分类 ▸');
      line('新建分类');
      CLIPBOARD.choose(0, '工作');
      hold('后天见');
      line('取消收藏');
      const empty = `${CLIPBOARD.folder}:${CLIPBOARD.list.length} ${chips()}`;
      shut(h);
      expect(one).assertEqual('明天见|');
      expect(none).assertEqual('全部 ＋');
      expect(only).assertEqual('新建分类');
      expect(before).assertEqual('明天见|');
      expect(`${made.said} ${made.name}`).assertEqual('added 工作');
      expect(after).assertEqual('后天见 明天见|工作:后天见');
      expect(row).assertEqual('全部 工作 ＋');
      expect(pages.join('|')).assertEqual('true clip true undefined|true no clip false 工作|true clip true undefined');
      expect(empty).assertEqual('工作:0 全部 工作 ＋');
    }));

    // @Uat("TB-455")
    it('aFolderIsMadeBeforeAnyFavourite', 0, async () => harnessCase('PanelsHarness/aFolderIsMadeBeforeAnyFavourite', async () => {
      const h = await openWith([], ['明天见']);
      const seen = [chips()];
      const now = (): number => seen.push(`${chips()}:${CLIPBOARD.folder}:${CLIPBOARD.list.length}`);
      CLIPBOARD.show(true);
      now();
      const pages: string[] = [];
      afterCase(() => {
        Typing.pageStarter = undefined;
      });
      Typing.pageStarter = async (want: Want) => {
        pages.push(`${want.parameters?.['page'] === CLIPBOARD_PAGE} ${want.parameters?.['clip'] ?? 'no clip'}`);
      };
      Typing.openClipFolder();
      present(Typing.clips(), 'the clipboard').newFolder('工作', null, Date.now());
      CLIPBOARD.show(true);
      CLIPBOARD.choose(0, '工作');
      now();
      CLIPBOARD.held = '工作';
      const menu = lines();
      line('删除分类');
      now();
      Typing.undoAct();
      CLIPBOARD.show(false);
      hold('明天见');
      line('收藏到… ▸');
      line('工作');
      CLIPBOARD.show(true);
      now();
      hold('明天见');
      line('取消收藏');
      now();
      present(Typing.clips(), 'the clipboard').clear(Date.now());
      CLIPBOARD.show(true);
      now();
      shut(h);
      expect(seen.join('|')).assertEqual('|全部 ＋::0|全部 工作 ＋:工作:0|全部 ＋::0|全部 工作 ＋::1|全部 工作 ＋::0|全部 ＋::0');
      expect(menu).assertEqual('改名 删除分类');
      expect(pages.join()).assertEqual('true no clip');
    }));

    // @Uat("TB-437", "TB-440")
    it('aFavouriteMovesBetweenFolders', 0, async () => harnessCase('PanelsHarness/aFavouriteMovesBetweenFolders', async () => {
      const h = await openWith(['工作', '家'], ['明天见', '后天见']);
      hold('明天见');
      line('收藏到… ▸');
      line('工作');
      hold('后天见');
      line('收藏');
      const seen: string[] = [];
      const see = (): void => {
        seen.push(`${Typing.shown.said}|${kept()}`);
      };
      CLIPBOARD.show(true);
      hold('明天见');
      const menu = lines();
      line('移到分类 ▸');
      const ticked = lines();
      line('家');
      see();
      hold('明天见');
      line('移到分类 ▸');
      line('未分类');
      see();
      CLIPBOARD.show(false);
      hold('明天见');
      line('收藏到… ▸');
      line('工作');
      see();
      CLIPBOARD.choose(0, '工作');
      hold('明天见');
      line('移到分类 ▸');
      line('家');
      const gone = `${CLIPBOARD.folder}:${CLIPBOARD.list.length}`;
      shut(h);
      expect(menu).assertEqual('取消收藏 移到分类 ▸ 移到最前 切词 编辑 存为快速输入 分享');
      expect(ticked).assertEqual('未分类 ✓工作 家 新建分类');
      expect(seen.join('\n')).assertEqual(['已移到「家」|后天见 明天见|工作:|家:明天见', '已移出分类|后天见 明天见|工作:|家:',
        '已移到「工作」|后天见 明天见|工作:明天见|家:'].join('\n'));
      expect(gone).assertEqual('工作:0');
    }));

    // @Uat("TB-437", "TB-440")
    it('aHitsFavouriteMovesAndItsUndoGoesBack', 0, async () => harnessCase('PanelsHarness/aHitsFavouriteMovesAndItsUndoGoesBack', async () => {
      const h = await openWith(['工作', '家'], ['明天见']);
      hold('明天见');
      line('收藏到… ▸');
      line('工作');
      CLIPBOARD.startSearch();
      CLIPBOARD.asked(CLIPBOARD.query.letters('mingtian'));
      await h.until(() => CLIPBOARD.hits.length === 1, 5000);
      const hit = CLIPBOARD.hits[0];
      CLIPBOARD.menu = { id: hit.id, favorite: hit.favorite, folder: hit.folder, actions: hit.actions };
      const menu = lines();
      line('移到分类 ▸');
      const ticked = lines();
      line('家');
      await h.until(() => CLIPBOARD.hits.length === 1 && CLIPBOARD.hits[0].folder === '家', 5000);
      const searching = CLIPBOARD.searching;
      CLIPBOARD.endSearch();
      const moved = kept();
      hold('明天见');
      line('取消收藏');
      const without = kept();
      Typing.undoAct();
      const back = kept();
      shut(h);
      expect(menu.startsWith('取消收藏 移到分类 ▸')).assertTrue();
      expect(ticked).assertEqual('未分类 ✓工作 家 新建分类');
      expect(searching).assertTrue();
      expect(moved).assertEqual('明天见|工作:|家:明天见');
      expect(without).assertEqual('|工作:|家:');
      expect(back).assertEqual('明天见|工作:|家:明天见');
    }));

    // @Uat("TB-438")
    it('aFolderMovesAndGoesWithItsClipsKept', 0, async () => harnessCase('PanelsHarness/aFolderMovesAndGoesWithItsClipsKept', async () => {
      const h = await openWith(['一', '二', '三'], ['甲', '乙']);
      ['甲', '乙'].forEach((t: string) => {
        hold(t);
        line('收藏到… ▸');
        line('二');
      });
      CLIPBOARD.show(true);
      const menu = (folder: string): string => {
        CLIPBOARD.held = folder;
        const shown = lines();
        CLIPBOARD.dropMenu();
        return shown;
      };
      const menus = ['一', '二', '三'].map(menu).join('|');
      const act = (folder: string, does: string): string => {
        CLIPBOARD.held = folder;
        line(does);
        return CLIPBOARD.folders.join('');
      };
      const moved = [act('二', '左移'), act('二', '右移'), act('二', '右移'), act('二', '左移')].join();
      CLIPBOARD.choose(0, '二');
      act('二', '删除分类');
      const said = `${Typing.shown.said} ${Typing.shown.undoable} ${CLIPBOARD.folder}:${CLIPBOARD.list.length}`;
      Typing.undoAct();
      const back = kept();
      act('二', '删除分类');
      hold('甲');
      line('移到分类 ▸');
      line('一');
      const all = kept();
      present(Typing.clips(), 'the clipboard').clear(Date.now());
      const cleared = kept();
      // the app deletes a folder while its line is up
      present(Typing.clips(), 'the clipboard').newFolder('四', null, Date.now());
      clip('丙', Date.now());
      CLIPBOARD.show(false);
      hold('丙');
      line('收藏到… ▸');
      present(Typing.clips(), 'the clipboard').deleteFolder('四');
      line('四');
      const late = `${Typing.shown.said} ${CLIPBOARD.folders.length} ${kept()}`;
      // the menu of a folder that goes meanwhile, or is moved to the end already
      const toldOf = (does: string, gone: boolean): string => {
        const clips = present(Typing.clips(), 'the clipboard');
        ['五', '六'].forEach((f: string) => clips.newFolder(f, null, Date.now()));
        CLIPBOARD.show(true);
        Typing.hush(true);
        CLIPBOARD.held = '五';
        const run = present(CLIPBOARD.menuLines().find((l: MenuLine) => l.text === does), does).run;
        if (gone) {
          clips.deleteFolder('五');
        } else {
          clips.moveFolder('五', 1);
        }
        run();
        const told = `${Typing.shown.said}:${CLIPBOARD.row.map((c: ClipChip) => c.folder).join('')}`;
        ['五', '六'].forEach((f: string) => clips.deleteFolder(f));
        return told;
      };
      const gone = [toldOf('右移', true), toldOf('删除分类', true), toldOf('右移', false)].join();
      present(Typing.clips(), 'the clipboard').newFolder('七', null, Date.now());
      CLIPBOARD.show(true);
      act('七', '删除分类');
      present(Typing.clips(), 'the clipboard').clear(Date.now());
      Typing.undoAct();
      const tooLate = `${Typing.shown.said} ${CLIPBOARD.folders.length}`;
      shut(h);
      expect(late).assertEqual('没有这个分类了 0 |');
      expect(gone).assertEqual('没有这个分类了:六,没有这个分类了:六,:六五');
      expect(tooLate).assertEqual('已经撤销不了了 0');
      expect(menus).assertEqual('改名 右移 删除分类|改名 左移 右移 删除分类|改名 左移 删除分类');
      expect(moved).assertEqual('二一三,一二三,一三二,一二三');
      expect(said).assertEqual('已删除分类「二」，内容还在收藏里 true :2');
      expect(back).assertEqual('乙 甲|一:|二:乙 甲|三:');
      expect(all).assertEqual('乙 甲|一:甲|三:');
      expect(cleared).assertEqual('|');
    }));

    // how it is drawn is for screenshots
    // @Uat("TB-439")
    it('manyFoldersAllHaveTheirButtonsAndLines', 0, async () => harnessCase('PanelsHarness/manyFoldersAllHaveTheirButtonsAndLines', async () => {
      const long = '名字有二十个字的一个分类它的名字有二十个字';
      const names = Array.from(new Array<number>(19).keys()).map((i: number) => `分类${i}`).concat(long.substring(0, 20));
      const h = await openWith(names, ['明天见']);
      hold('明天见');
      line('收藏到… ▸');
      line(names[19]);
      CLIPBOARD.show(true);
      const row = chips();
      CLIPBOARD.choose(0, names[19]);
      hold('明天见');
      line('移到分类 ▸');
      const into = lines();
      CLIPBOARD.dropMenu();
      const out = `${CLIPBOARD.menuOpen()} ${CLIPBOARD.folder === names[19]} ${CLIPBOARD.list.length}`;
      shut(h);
      expect(row).assertEqual(`全部 ${names.join(' ')} ＋`);
      expect(into).assertEqual(`未分类 ${names.slice(0, 19).join(' ')} ✓${names[19]} 新建分类`);
      expect(out).assertEqual('false true 1');
    }));

    // @Uat("LS-03", "LS-04")
    it('bothHalvesOfASplitKeyboardType', 0, async () => harnessCase('PanelsHarness/bothHalvesOfASplitKeyboardType', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      splits(true);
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
        splits(false);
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
    // the field tells where in the code it was tapped; it can mark nothing there, so the strip shows the syllable picked out
    // @Uat("PY-430")
    it('aTapInTheFieldsCodeListsItsSyllable', 0, async () => harnessCase('PanelsHarness/aTapInTheFieldsCodeListsItsSyllable',
      async () => {
        const field = previewing();
        const h = await KeyboardHarness.typing(field, settings([CODE_ROW, CODE_ROW_IN_FIELD]));
        const seen: string[] = [];
        const tap = (at: number): void => {
          h.clock.advance(2000);
          ImeEvents.selectionChanged(at, at);
          h.settle();
          seen.push(`${field.text}${field.preview} ${Typing.shown.syllableListed} ${h.preedit().replace('|', '')} ${Typing.shown.candidates[0]}`);
        };
        h.type('nihao');
        const whole = Typing.shown.candidates[0];
        tap(4);
        tap(4);
        tap(1);
        const at = Typing.shown.candidates.indexOf('泥');
        Typing.pick(at, '泥');
        h.settle();
        const changed = `${field.text}${field.preview} ${Typing.shown.candidates[0]}`;
        taps(h, ['space']);
        const written = `${field.text}|${field.preview}`;
        h.close();
        expect(whole).assertEqual('你好');
        expect(seen.join('; ')).assertEqual('ni hao 1 ni hao 好; ni hao -1  你好; ni hao 0 ni hao 你');
        expect(`${at > 0} ${changed} ${written}`).assertEqual('true 泥 hao 泥好 泥好|');
      }));
    // a commit and the next code in one turn: the field tells the word's end only then, which is the new code's start
    // @Uat("PY-430")
    it('aCommitToldAfterTheNextCodeIsNoTap', 0, async () => harnessCase('PanelsHarness/aCommitToldAfterTheNextCodeIsNoTap',
      async () => {
        const seen: string[] = [];
        const cases: string[][] = [[WUBI, 'ggll', 'g', 'g'], [PINYIN, 'nihao', ' n', 'i']];
        for (const row of cases) {
          const field = previewing();
          const h = await KeyboardHarness.typing(field,
            settings([CODE_ROW, CODE_ROW_IN_FIELD], [ENABLED_METHODS, JSON.stringify([row[0], ENGLISH])]));
          h.type(row[1]);
          h.clock.advance(5000);
          row[2].split('').forEach((c: string) => h.tap(c === ' ' ? 'space' : c));
          h.settle();
          h.type(row[3]);
          seen.push(`${field.text.length} ${field.preview} ${Typing.shown.syllableListed} ${h.preedit()}`);
          h.close();
        }
        expect(seen.join('; ')).assertEqual('1 gg -1 ; 2 ni -1 ');
      }));
    // @Uat("PY-430")
    it('aTapToldTwiceIsOne', 0, async () => harnessCase('PanelsHarness/aTapToldTwiceIsOne', async () => {
      const h = await KeyboardHarness.typing(previewing(), settings([CODE_ROW, CODE_ROW_IN_FIELD]));
      h.type('nihao');
      h.clock.advance(2000);
      ImeEvents.selectionChanged(4, 4);
      ImeEvents.selectionChanged(4, 4);
      h.settle();
      const once = Typing.shown.syllableListed;
      ImeEvents.selectionChanged(4, 4);
      h.settle();
      const again = Typing.shown.syllableListed;
      h.close();
      expect(`${once} ${again}`).assertEqual('1 -1');
    }));
    // an app that sends as it is typed: what it emptied is not filled again
    // @Uat("PY-430")
    it('aFieldTheAppEmptiedIsNotTapped', 0, async () => harnessCase('PanelsHarness/aFieldTheAppEmptiedIsNotTapped', async () => {
      const field = previewing();
      const h = await KeyboardHarness.typing(field, settings([CODE_ROW, CODE_ROW_IN_FIELD]));
      h.type('ni');
      h.clock.advance(2000);
      field.preview = '';
      const calls = field.calls.length;
      ImeEvents.selectionChanged(0, 0);
      h.settle();
      const now = `${field.preview}|${field.calls.length - calls}|${Typing.shown.syllableListed}`;
      h.close();
      expect(now).assertEqual('|0|-1');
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
    // the bars, the panels and the columns take it at the next field, as the keys do
    // @Uat("KB-530")
    it('theLongPressDelayIsEveryonesAtTheNextField', 0,
      async () => harnessCase('PanelsHarness/theLongPressDelayIsEveryonesAtTheNextField', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([LONG_PRESS_DELAY, 200]));
        const first = holdMs(Typing.shown.fieldStarts);
        const starts = Typing.shown.fieldStarts;
        await h.put(LONG_PRESS_DELAY, 450);
        h.switchField(new FakeField());
        const then = holdMs(Typing.shown.fieldStarts);
        const told = Typing.shown.fieldStarts !== starts;
        h.close();
        expect(first).assertEqual(200);
        expect(told).assertTrue();
        expect(then).assertEqual(450);
      }));
    // @Uat("TB-460")
    it('theKeySettingsButtonOpensTheirPage', 0, async () => harnessCase('PanelsHarness/theKeySettingsButtonOpensTheirPage', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const pages: string[] = [];
      afterCase(() => {
        Typing.pageStarter = undefined;
      });
      Typing.pageStarter = async (want: Want) => {
        pages.push(`${want.parameters?.['page']}`);
      };
      act('key_settings', () => {});
      h.close();
      expect(BAR_WORKS.includes('key_settings')).assertTrue();
      expect(BAR_NAMES.get('key_settings')).assertEqual('按键设置');
      expect(pages.join()).assertEqual(KEYS_PAGE);
      expect(KEYBOARD_PAGES.includes(KEYS_PAGE)).assertTrue();
    }));
    // held it repeats and stops at the search's end; its swipes clear and put back the search's, never the field's
    // @Uat("TB-93")
    it('theClipboardSearchsBackspaceIsAKeysBackspace', 0,
      async () => harnessCase('PanelsHarness/theClipboardSearchsBackspaceIsAKeysBackspace', async () => {
        const field = fieldWith('框里的');
        const h = await KeyboardHarness.typing(field);
        clip('公园', Date.now());
        Typing.openClipboard();
        CLIPBOARD.open();
        CLIPBOARD.searching = true;
        h.settle();
        const far = h.scene().height;
        const seen: string[] = [];
        const type = (): void => {
          CLIPBOARD.asked(CLIPBOARD.query.letters('gongyuan'));
        };
        const touch = (dy: number, ms: number, dx: number = 0): void => {
          CLIPBOARD.backspaceTouch(TouchType.Down, 0, 0);
          h.clock.advance(20);
          if (dy !== 0 || dx !== 0) {
            CLIPBOARD.backspaceTouch(TouchType.Move, dx / 2, dy / 2);
            CLIPBOARD.backspaceTouch(TouchType.Move, dx, dy);
          }
          h.clock.advance(ms);
          CLIPBOARD.backspaceTouch(TouchType.Up, dx, dy);
          CLIPBOARD.backspaceClick();
          h.settle();
          seen.push(CLIPBOARD.query.text());
        };
        type();
        touch(0, 20);
        touch(0, 3000);
        type();
        touch(-far / 4, 20);
        touch(far / 4, 20);
        // sideways it selects and deletes in a field, not in the App's behind the search
        touch(0, 20, -far / 2);
        // a screen reader's click has no touch
        h.clock.advance(100);
        CLIPBOARD.backspaceClick();
        seen.push(CLIPBOARD.query.text());
        CLIPBOARD.close();
        Typing.shown.clipboard = false;
        h.close();
        expect(seen.join('|')).assertEqual('gongyua|||gongyuan|gongyuan|gongyua');
        expect(field.text).assertEqual('框里的');
      }));
    // another finger's tap ends the search, whose ⌫ may get no touch's end
    // @Uat("TB-93")
    it('aBackspaceHeldEndsWithTheSearch', 0, async () => harnessCase('PanelsHarness/aBackspaceHeldEndsWithTheSearch', async () => {
      const seen: string[] = [];
      const ends: [string, () => void][] = [
        ['搜索', () => CLIPBOARD.endSearch()],
        ['收藏', () => CLIPBOARD.show(true)],
        ['返回', () => {
          Typing.shown.clipboard = false;
        }],
        ['its key gone', () => {
          CLIPBOARD.letBackspaceGo();
          CLIPBOARD.searching = false;
        }]
      ];
      for (const end of ends) {
        const field = fieldWith('框里的字还在');
        const h = await KeyboardHarness.typing(field);
        clip('公园', Date.now());
        Typing.openClipboard();
        CLIPBOARD.open();
        CLIPBOARD.searching = true;
        h.settle();
        CLIPBOARD.asked(CLIPBOARD.query.letters('gongyuan'));
        CLIPBOARD.backspaceTouch(TouchType.Down, 0, 0);
        h.clock.advance(600);
        const held = CLIPBOARD.query.text().length < 'gongyuan'.length;
        end[1]();
        h.clock.advance(3000);
        h.settle();
        seen.push(`${end[0]} ${held} ${field.text}`);
        CLIPBOARD.close();
        Typing.shown.clipboard = false;
        h.close();
      }
      expect(seen.join('|')).assertEqual(ends.map((e: [string, () => void]) => `${e[0]} true 框里的字还在`).join('|'));
    }));
    // held at an edge of the pieces: on and on to their end, and no further once let go
    // @Uat("TB-93")
    it('aSweepAtTheEdgeScrollsThePieces', 0, async () => harnessCase('PanelsHarness/aSweepAtTheEdgeScrollsThePieces', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const high = 200;
      let at = 0;
      const edge = new SweepScroll((dy: number) => {
        at = Math.max(0, Math.min(400, at + dy));
        return at > 0 && at < 400;
      });
      edge.down(100);
      edge.moved(150, true, high);
      h.clock.advance(200);
      const inside = at;
      edge.moved(190, false, high);
      h.clock.advance(200);
      const unswept = at;
      edge.moved(190, true, high);
      h.clock.advance(100);
      const some = at;
      h.clock.advance(5000);
      const end = at;
      edge.moved(10, true, high);
      h.clock.advance(100);
      const back = at;
      edge.end();
      h.clock.advance(1000);
      const left = at;
      h.close();
      expect(inside).assertEqual(0);
      expect(unswept).assertEqual(0);
      expect(some > 0 && some < 400).assertTrue();
      expect(end).assertEqual(400);
      expect(back < 400 && back > 0).assertTrue();
      expect(left).assertEqual(back);
    }));
    // @Uat("TB-461")
    it('theEditPanelsClipboardButton', 0, async () => harnessCase('PanelsHarness/theEditPanelsClipboardButton', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      EDITING.show();
      const edits = EDITING.open;
      EDITING.toClipboard();
      h.settle();
      const after = `${EDITING.open} ${Typing.shown.clipboard}`;
      CLIPBOARD.close();
      Typing.shown.clipboard = false;
      h.close();
      expect(edits).assertTrue();
      expect(after).assertEqual('false true');
    }));
    // @Uat("TB-462")
    it('aSwipeDownOnTheArrowIsTheBarsHeight', 0, async () => harnessCase('PanelsHarness/aSwipeDownOnTheArrowIsTheBarsHeight', async () => {
      expect([[0, 40], [10, 60], [0, 39], [50, 45], [0, -60]].map((d: number[]) => hidesKeyboard(d[0], d[1], 40)).join())
        .assertEqual('true,true,false,false,false');
    }));
    // on, 手写 is lit where the keys are written on and greyed in its place elsewhere, its tap saying why
    // @Uat("HW-54")
    it('handwritingIsLitOnlyWhereItWrites', 0, async () => harnessCase('PanelsHarness/handwritingIsLitOnlyWhereItWrites', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      Typing.flipHandwriting();
      h.settle();
      const seen: string[] = [];
      const look = (where: string): void => {
        h.settle();
        seen.push(`${where} ${Typing.shown.handwriting} ${Typing.shown.handwritingHere} ${Typing.shown.handwritable}`);
      };
      look('letters');
      h.tap('numbers');
      look('numbers');
      Typing.flipHandwriting();
      const said = Typing.shown.said;
      look('tapped');
      h.tap('back');
      look('letters');
      h.acts.showLayout('Symbol');
      look('symbols');
      h.acts.closeSymbols();
      h.acts.openPanel('Emoji');
      look('emoji');
      h.acts.closeSymbols();
      look('letters');
      Typing.quickPhrase();
      look('quick');
      Typing.drop();
      look('letters');
      Typing.unicode();
      look('unicode');
      Typing.drop();
      look('letters');
      Typing.flipHandwriting();
      h.close();
      expect(seen.join()).assertEqual('letters true true true,numbers true true false,tapped true true false,letters true true true,' +
        'symbols true true false,emoji true true false,letters true true true,quick true true false,letters true true true,' +
        'unicode true true false,letters true true true');
      expect(said).assertEqual('这里不能手写：数字、符号、表情、快速输入、Unicode 和反查里没有手写');
    }));
  });
}
