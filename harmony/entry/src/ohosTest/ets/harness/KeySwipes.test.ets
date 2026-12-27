import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { inputMethodEngine } from '@kit.IMEKit';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { chooseTones, tonesChosen } from '../../../main/ets/ime/FilterBar';
import { KEYBOARD_PICKER } from '../../../main/ets/ime/KeyboardPicker';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { CLIPBOARD } from '../../../main/ets/ime/ClipboardPanel';
import { EMOJI_PANEL } from '../../../main/ets/ime/EmojiPanel';
import { SymbolStore } from '../../../main/ets/ime/Symbols';
import { act, TOOLBAR } from '../../../main/ets/ime/Toolbar';
import { BarToggle, petActionsRead, petActionsSet, SwipeCommandGroup, SwipePageDoor, SwipeSlotData, SwipeStored, twoFingerOffered } from 'libyoumo_ohos.so';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';
import { PET_ACTIONS } from '../../../main/ets/common/FxSettings';
import { commandGroupName, commandKnown, commandMark, commandName } from '../../../main/ets/common/CommandNames';
import { storedOf } from '../../../main/ets/common/KeySwipes';
import { KEY_LISTS, KEY_SWIPES, SCROLL_LISTS, Settings } from '../../../main/ets/common/Settings';
import { SwipeEdits } from '../../../main/ets/common/SwipeEdits';
import { CANDIDATE_READING, optionIn, storedAs } from '../../../main/ets/common/InputMethods';

// uat.py's slide: a key's width is the unit, down positive
const UP = -1.5;
const DOWN = 1.5;

function typed(h: KeyboardHarness, words: string): void {
  for (const w of words.split(' ')) {
    h.type(w);
    h.tap('space');
    h.settle();
  }
}

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function saysText(text: string): SwipeSlotData {
  return { kind: 'text', text: text, variables: false, label: '', command: '', asText: false, key: '' };
}

export default function keySwipesHarnessTest() {
  describe('KeySwipesHarness', () => {
    it('everyCommandAndTabOfferedHasItsNames', 0, async () => harnessCase('KeySwipesHarness/everyCommandAndTabOfferedHasItsNames', () => {
      const door = new SwipePageDoor(storedOf(new Settings()), {}, {});
      const groups = door.commandGroups(false).concat(door.commandGroups(true), twoFingerOffered());
      const unnamed = groups.filter((g: SwipeCommandGroup) => commandGroupName(g.group) === g.group).map((g: SwipeCommandGroup) => g.group);
      groups.forEach((g: SwipeCommandGroup) => unnamed.push(
        ...g.commands.filter((c: string) => !commandKnown(c) || commandName(c) === c || commandMark(c).length === 0)));
      expect(unnamed.join()).assertEqual('');
      expect(`${commandName('toolbar')} ${commandMark('toolbar')} ${commandGroupName('stroke')}`).assertEqual('展开/收起工具栏 工具 笔画声调');
      // another platform's has its name here too, a later version's is said by its key
      expect(`${commandName('undo')} ${commandName('later')} ${commandKnown('later')}`).assertEqual('撤销 later false');
    }));

    // the page's settings, its door and what it stores stay one: over the pet's gestures too, which open the door again
    // @Uat("ST-655")
    it('theSwipePagesSettingsFollowItsDoor', 0, async () => harnessCase('KeySwipesHarness/theSwipePagesSettingsFollowItsDoor', () => {
      const s = new Settings();
      const edits = new SwipeEdits(s);
      const none: SwipeSlotData = { kind: 'empty', text: '', variables: false, label: '', command: '', asText: false, key: '' };
      const stored = (): string => edits.taken().puts.map((p: [string, preferences.ValueType]) => p[0]).join();
      expect(stored()).assertEqual('');
      edits.open((now: SwipeStored) => new SwipePageDoor(now, {}, {}));
      const door = (): SwipePageDoor => present(edits.door, 'door');
      const change = (key: string): void => {
        door().openKey(`full/${key}`, `full/${key}`, 'qwerty');
        door().saveKey(`full/${key}`, saysText(`the ${key}`), none);
      };
      expect(stored()).assertEqual('');
      change('q');
      expect(stored()).assertEqual(KEY_SWIPES);
      expect(stored()).assertEqual('');
      edits.petPut(petActionsSet(s.petActions, 0, 'copy'));
      // the card's own to store
      expect(stored()).assertEqual('');
      change('w');
      expect(stored()).assertEqual(KEY_SWIPES);
      expect(s.keySwipes.includes('the q') && s.keySwipes.includes('the w')).assertTrue();
      expect(petActionsRead(s.petActions).commands[0]).assertEqual('copy');
      door().resetAll();
      // the swipes are not of what it resets
      expect(stored()).assertEqual([KEY_LISTS, SCROLL_LISTS, PET_ACTIONS].join());
      expect(petActionsRead(s.petActions).commands[0]).assertEqual('');
      door().undo();
      stored();
      edits.petPut(petActionsSet(s.petActions, 1, 'paste'));
      expect(petActionsRead(s.petActions).commands.join()).assertEqual('copy,paste,');
      // 上下滑 turned round is the page's to say at once
      door().flipAll();
      stored();
      expect(`${s.swipeUpAt} ${s.swipeDownAt}`).assertEqual(`${door().stored().upAt} ${door().stored().downAt}`);
      // the keyboard's column menu stored a list meanwhile: not the page's to store again
      const lists = 'number\t+ -';
      edits.scrollMoved(lists);
      expect(`${s.scrollLists === lists} ${stored()}`).assertEqual('true ');
    }));
    // as the page does: an action stored, the page left and opened on what the files hold, and the keyboard's next field
    // @Uat("ST-655")
    it('whatTheSwipePageStoresIsThereWhenItOpensAgain', 0, async () => harnessCase('KeySwipesHarness/whatTheSwipePageStoresIsThereWhenItOpensAgain', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const opened = (): SwipeEdits => {
        const edits = new SwipeEdits(h.store().read());
        edits.open((now: SwipeStored) => new SwipePageDoor(now, {}, {}));
        return edits;
      };
      const save = async (edits: SwipeEdits): Promise<void> => {
        const w = edits.taken();
        await h.store().change(w.puts, w.removes);
      };
      const first = opened();
      const door = present(first.door, 'door');
      door.openKey('full/q', 'full/q', 'qwerty');
      door.saveKey('full/q', saysText('整句'), saysText('下面'));
      await save(first);
      const again = opened();
      const kept = `${present(again.door, 'door').isSet('full/q', true)} ${again.taken().puts.length}`;
      h.switchField(field);
      h.settle();
      h.swipe('q', 0, UP);
      h.settle();
      const swiped = field.text;
      present(again.door, 'door').resetKey('full/q', 'full/q');
      await save(again);
      const reset = present(opened().door, 'door').isSet('full/q', true);
      h.close();
      expect(`${kept} ${swiped} ${reset}`).assertEqual('true 0 整句 false');
    }));
    // @Uat("KB-550")
    it('aKeyHeldOnTheKeyboardIsFoundOnThePage', 0, async () => harnessCase('KeySwipesHarness/aKeyHeldOnTheKeyboardIsFoundOnThePage', async () => {
      const door = new SwipePageDoor(storedOf(new Settings()), {}, {});
      const named = (name: string): string => {
        const at = door.placeOf(name);
        return at === null ? '' : door.tabs()[at[0]].rows[at[1]][at[2]].slotKey;
      };
      expect(['full/s', 'fn/comma', 'full/none'].map(named).join()).assertEqual('full/s,fn/comma,');
    }));
    // 展开候选's 全/单: the folded bar lists lone characters, one switch with the page's key; English keeps its word
    // @Uat("KB-486")
    it('singlesIsTheExpandedBarsKey', 0, async () => harnessCase('KeySwipesHarness/singlesIsTheExpandedBarsKey', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const lone = (): boolean => Typing.shown.candidates.every((c: string) => Array.from(c).length === 1);
      h.acts.command('singles');
      h.settle();
      expect(Typing.shown.singlesOnly).assertFalse();
      h.type('changcheng');
      expect(lone()).assertFalse();
      h.acts.command('singles');
      h.settle();
      expect(Typing.shown.singlesOnly && lone()).assertTrue();
      h.acts.flipSingles();
      h.settle();
      expect(Typing.shown.singlesOnly || lone()).assertFalse();
      expect(h.preedit().replace(/[^a-z]/g, '')).assertEqual('changcheng');
      expect(field.text).assertEqual('');
      h.close();
    }));
    // @Uat("KB-148")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb148
    it('letterSwipesHoldAndQuickTaps', 0, async () => harnessCase('KeySwipesHarness/letterSwipesHoldAndQuickTaps', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('nihao');
      h.swipe('a', 0, DOWN);
      const typing = `${field.text}|${h.preedit().replace(/ /g, '')}`;
      h.hold('backspace', 600);
      h.swipe('e', 0, UP);
      const up = field.text;
      typed(h, 'nihao');
      h.swipe('a', 0, DOWN);
      typed(h, 'women');
      const down = field.text;
      h.hold('q', 600);
      const held = field.text;
      for (const c of 'nihaonihao') {
        h.tap(c, 10);
      }
      h.settle();
      const quick = h.preedit().replace(/[ ']/g, '');
      for (let i = 0; i < 3; i++) {
        const n = h.press('n');
        const a = h.press('a');
        h.clock.advance(30);
        h.lift(n, 'n');
        h.lift(a, 'a');
      }
      const two = h.preedit().replace(/[ ']/g, '').substring(10).split('').sort().join('');
      h.close();
      expect(typing).assertEqual('|nihao');
      expect(up).assertEqual('3');
      expect(down).assertEqual('我们');
      expect(held).assertEqual('我们1');
      expect(quick).assertEqual('nihaonihao');
      expect(two).assertEqual('aaannn');
    }));
    // @Uat("KB-162")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb162
    it('hiddenWhileBackspaceHeldStopsDeleting', 0, async () => harnessCase('KeySwipesHarness/hiddenWhileBackspaceHeldStopsDeleting',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['key_swipes', `@1\tfirst-up\nfull/d.up\ttext:${'好'.repeat(100)}`]));
        for (let i = 0; i < 3; i++) {
          h.swipe('d', 0, UP);
        }
        const typed = field.text.length;
        const f = h.press('backspace');
        h.clock.advance(1000);
        h.settle();
        h.hide();
        const one = field.text.length;
        h.clock.advance(1500);
        h.settle();
        const two = field.text.length;
        h.lift(f, 'backspace');
        h.close();
        expect(typed).assertEqual(300);
        expect(one > 0 && one < 300).assertTrue();
        expect(two).assertEqual(one);
      }));
    // 0.8.0's: what is typed put in first; 拆字 is u on full pinyin, from the number pad too
    it('panelAndToggleCommands', 0, async () => harnessCase('KeySwipesHarness/panelAndToggleCommands', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_swipes',
        '@1\tfirst-up\nfull/a.up\tsymbols\nfull/s.up\tnumber_pad\nfull/d.up\tchaizi\nfull/f.up\tcandidate_reading']));
      h.type('hao');
      h.swipe('a', 0, UP);
      const symbols = h.acts.board;
      const first = field.text;
      h.acts.showLayout('Text');
      h.settle();
      h.swipe('s', 0, UP);
      const numbers = h.acts.board;
      h.acts.chaizi();
      h.settle();
      const letters = h.acts.board;
      const code = h.preedit();
      h.acts.showLayout('Text');
      h.swipe('f', 0, UP);
      // the store answers in its own time
      await h.until(() => optionIn(Typing.settingsNow().options, CANDIDATE_READING) === 'Pinyin', 5000);
      h.close();
      expect(symbols).assertEqual('Symbol');
      expect(first).assertEqual('好');
      expect(numbers).assertEqual('Number');
      expect(letters).assertEqual('Text');
      expect(code).assertEqual('u');
    }));
    // voice is wired here: a swipe to it opens the microphone, or says why not (this build has no voice pack), and types no letter
    // @Uat("KB-393")
    it('voiceCommandRunsVoice', 0, async () => harnessCase('KeySwipesHarness/voiceCommandRunsVoice', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_swipes', '@1\tfirst-up\nfull/s.up\tvoice']));
      h.swipe('s', 0, UP);
      const said = Typing.shown.said;
      const typed = `${field.text}|${h.preedit()}`;
      h.close();
      expect(typed).assertEqual('|');
      expect(said.length > 0).assertTrue();
    }));
    // what is typed goes in first, as before every command, and each flips its own
    // @Uat("KB-392")
    it('toggleCommandsCommitFirst', 0, async () => harnessCase('KeySwipesHarness/toggleCommandsCommitFirst', async () => {
      const left: string[] = [];
      const reading = (): string => optionIn(Typing.settingsNow().options, CANDIDATE_READING) ?? '';
      const state = (name: string): string => name === 'candidate_reading' ? reading() :
        name === 'handwriting' ? `${Typing.shown.handwriting}` : name === 'floating' ? STYLE.shown() :
          `${Typing.shown.toggles.find((t: BarToggle) => t.key === name)?.on}`;
      for (const name of ['full_width', 'punctuation', 'candidate_reading', 'handwriting', 'floating']) {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('hao');
        const was = state(name);
        h.acts.command(name);
        h.settle();
        // the store answers 候选词注音 in its own time
        try {
          await h.until(() => state(name) !== was, 5000);
        } catch (e) {
          left.push(`${name}: not flipped (${(e as Error).message})`);
        }
        if (h.preedit() !== '' || field.text !== '好') {
          left.push(`${name}: ${field.text}|${h.preedit()}`);
        }
        h.close();
      }
      expect(left.join(', ')).assertEqual('');
    }));
    // off and on again, it is back in the style it was on in
    // @Uat("KB-392")
    it('candidateReadingComesBackInItsStyle', 0, async () => harnessCase('KeySwipesHarness/candidateReadingComesBackInItsStyle', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([storedAs(CANDIDATE_READING), 'Zhuyin']));
      const reading = (): string => optionIn(Typing.settingsNow().options, CANDIDATE_READING) ?? '';
      const at = reading();
      h.acts.command('candidate_reading');
      await h.until(() => reading() === 'Off' && Typing.settingsNow().readingLast === 'Zhuyin', 5000);
      h.acts.command('candidate_reading');
      await h.until(() => reading() !== 'Off', 5000);
      const back = reading();
      h.close();
      expect(at).assertEqual('Zhuyin');
      expect(back).assertEqual('Zhuyin');
    }));
    // 切输入法 with no other: the picker, which says so and offers to add one, as the 🌐 key's tap
    // @Uat("KB-113")
    it('switchingWithNoOtherOpensThePicker', 0, async () => harnessCase('KeySwipesHarness/switchingWithNoOtherOpensThePicker', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['input_methods', '["engine-pinyin"]']));
      h.acts.command('switch_input_method');
      const rows = h.view.picker.join();
      // the toolbar's 🌐 too
      h.view.picker = [];
      act('globe', () => {});
      h.settle();
      const fromBar = h.view.picker.join();
      h.close();
      expect(rows).assertEqual('engine-pinyin');
      expect(fromBar).assertEqual('engine-pinyin');
    }));
    // KeyboardWindow.lettersForSwitch: run over the number pad opened by hand they show the letters they are for; a number
    // field keeps its own
    // @Uat("KB-113", "KB-488")
    it('switchesOverTheNumberPadShowTheLetters', 0, async () => harnessCase('KeySwipesHarness/switchesOverTheNumberPadShowTheLetters', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['input_methods', '["engine-pinyin","keyboard-us"]']));
      // 🌐 as a user's number layout may have it: the letters' own
      const lang = h.acts.scene?.keys.find((k: KeyNode) => k.actions.get('send') === 'lang');
      const runs: (() => void)[] = [() => h.acts.command('switch_input_method'), () => h.acts.command('choose_input_method'),
        () => h.acts.command('choose_keyboard'), () => h.acts.typeItem('', 'method:engine-pinyin')];
      if (lang !== undefined) {
        runs.push(() => h.acts.act(lang, 'lang'), () => h.acts.heldLong(0, lang));
      }
      const after = (opened: boolean): string => runs.map((run: () => void): string => {
        if (opened) {
          h.acts.command('number_pad');
          h.settle();
        }
        const before = h.acts.board;
        run();
        h.settle();
        h.view.picker = [];
        KEYBOARD_PICKER.close();
        return `${before}>${h.acts.board}`;
      }).join(' ');
      const byHand = after(true);
      // locked, it stays
      h.acts.command('number_pad');
      h.settle();
      h.hold('back', 700);
      const locked = after(false);
      h.hold('back', 700);
      h.switchField(new FakeField(inputMethodEngine.PATTERN_NUMBER));
      const field = after(false);
      h.close();
      const each = (went: string): string => new Array<string>(6).fill(went).join(' ');
      expect(byHand).assertEqual(each('Number>Text'));
      expect(locked).assertEqual(each('Number>Number'));
      expect(field).assertEqual(each('Number>Number'));
    }));
    // pinyin types in an address as anywhere; a number's keys type themselves, so nothing there opens 拆字
    // @Uat("KB-391")
    it('chaiziInAnAddressNotInANumber', 0, async () => harnessCase('KeySwipesHarness/chaiziInAnAddressNotInANumber', async () => {
      const typed: string[] = [];
      // the engine opens in a field that types Chinese
      const h = await KeyboardHarness.typing(new FakeField());
      for (const pattern of [inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_NUMBER]) {
        const field = new FakeField(pattern);
        h.switchField(field);
        h.settle();
        h.acts.chaizi();
        h.settle();
        typed.push(`${h.preedit()}|${field.text}|${Typing.shown.said}`);
      }
      h.close();
      expect(typed.join('\n')).assertEqual('u||\nu||\n||这里不能拆字：只有拼音和双拼能拆，设置里的「拆字」也要开着');
    }));
    // half typed in an address, every way out of it but a candidate's leaves the letters (commitAndReset's address), not 百度
    // @Uat("KB-391")
    it('addressesKeepTheLettersUnderCommands', 0, async () => harnessCase('KeySwipesHarness/addressesKeepTheLettersUnderCommands',
      async () => {
        const ways: [string, () => void][] = [
          ['chaizi', () => h.acts.command('chaizi')], ['quick_input', () => h.acts.command('quick_input')],
          ['clipboard', () => h.acts.command('clipboard')], ['symbols', () => h.acts.command('symbols')],
          ['number_pad', () => h.acts.command('number_pad')], ['select_all', () => h.acts.command('select_all')],
          ['field_start', () => h.acts.command('field_start')], ['swipe_select', () => Typing.beginSwipeSelect()],
          ['arrow', () => Typing.editArrow(inputMethodEngine.Direction.CURSOR_LEFT, false)],
          ['newline', () => h.acts.command('newline')], ['punctuation', () => h.acts.command('punctuation')],
          ['unicode', () => Typing.unicode()]
        ];
        // the engine opens in a field that types Chinese
        const h = await KeyboardHarness.typing(new FakeField());
        const left: string[] = [];
        for (const pattern of [inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_TEXT]) {
          for (const way of ways) {
            const field = new FakeField(pattern, inputMethodEngine.ENTER_KEY_TYPE_GO);
            // the main thread let go between rounds: held for seconds on a busy machine, the system kills the app
            await h.wait(1);
            h.switchField(field);
            h.acts.showLayout('Text');
            h.settle();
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
    // @Uat("KB-163")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb163
    it('swipeSelectUpALine', 0, async () => harnessCase('KeySwipesHarness/swipeSelectUpALine', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field,
        settings(['key_swipes', '@1\tfirst-up\nfull/g.up\tswipe_select'], ['swipe_guard_typing', false]));
      typed(h, 'nihao');
      h.tap('enter');
      h.settle();
      typed(h, 'women');
      const was = field.text;
      h.swipe('g', -1.0, -3.0);
      h.tap('backspace');
      h.settle();
      const left = field.text;
      h.close();
      expect(was).assertEqual('你好\n我们');
      expect(left.length < 3).assertTrue();
    }));
    // @Uat("KB-351")
    it('anEditingSwipeWhileTypingDoesNothing', 0, async () => harnessCase('KeySwipesHarness/anEditingSwipeWhileTypingDoesNothing',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['key_swipes', '@1\tfirst-up\nfull/g.down\tfield_start']));
        typed(h, 'nihao');
        h.type('hao');
        h.swipe('g', 0, DOWN);
        h.settle();
        const typing = `${field.text}|${field.start}|${h.preedit().replace(/ /g, '')}`;
        h.tap('space');
        h.settle();
        const committed = field.start;
        h.swipe('g', 0, DOWN);
        h.settle();
        const ran = field.start;
        h.close();
        expect(typing).assertEqual('你好|2|hao');
        expect(committed > 2).assertTrue();
        expect(ran).assertEqual(0);
      }));
    // @Uat("KB-171")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb171
    it('bracketsInPairs', 0, async () => harnessCase('KeySwipesHarness/bracketsInPairs', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.swipe('k', 0, UP);
      const pair = field.text;
      typed(h, 'nihao');
      const inside = field.text;
      h.swipe('l', 0, UP);
      typed(h, 'women');
      const closed = field.text;
      h.swipe('k', 0, UP);
      h.tap('backspace');
      h.settle();
      const back = field.text;
      h.swipe('k', 0, UP, false);
      h.tap('backspace');
      h.settle();
      const backAtOnce = field.text;
      h.swipe('k', 0, UP, false);
      for (const c of 'nihao') {
        h.tap(c);
      }
      h.tap('space');
      h.settle();
      const typedAtOnce = field.text;
      h.close();
      expect(pair).assertEqual('（）');
      expect(inside).assertEqual('（你好）');
      expect(closed).assertEqual('（你好）我们');
      expect(back).assertEqual('（你好）我们');
      expect(backAtOnce).assertEqual('（你好）我们');
      expect(typedAtOnce).assertEqual('（你好）我们（你好）');
    }));
    // @Uat("KB-489", "KB-491")
    it('aSwipeAsAnothersTapAndOneOfADigit', 0, async () => harnessCase('KeySwipesHarness/aSwipeAsAnothersTapAndOneOfADigit',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['key_swipes',
          '@1\tfirst-up\nfull/x.down\tpress_n\nfull/w.down\tpress_u0027']));
        h.swipe('x', 0, DOWN);
        h.type('ihao');
        const code = h.preedit().replace(/ /g, '');
        h.swipe('e', 0, UP);
        const digit = field.text;
        h.type('ni');
        h.swipe('w', 0, DOWN);
        const divided = h.preedit();
        const after = field.text;
        h.close();
        expect(code).assertEqual('nihao');
        expect(digit).assertEqual('你好3');
        expect(divided).assertContain("'");
        expect(after).assertEqual('你好3');
      }));
    // @Uat("KB-508", "KB-509", "KB-510")
    it('candidatesAndMethodsByCommand', 0, async () => harnessCase('KeySwipesHarness/candidatesAndMethodsByCommand', async () => {
      const field = new FakeField();
      const slots = ['full/q.down\tcandidate_2', 'full/w.down\tcandidate_3', 'full/e.down\tswitch_language',
        'full/r.down\tim_wubi', 'full/t.down\tim_erbi'];
      const h = await KeyboardHarness.typing(field, settings(['key_swipes', `@1\tfirst-up\n${slots.join('\n')}`],
        ['swipe_guard_typing', false], ['input_methods', '["engine-pinyin","engine-wubi","keyboard-us"]']));
      h.swipe('q', 0, DOWN);
      const none = field.text;
      h.type('ni');
      const second = Typing.shown.candidates[1];
      h.swipe('q', 0, DOWN);
      h.type('ni');
      const third = Typing.shown.candidates[2];
      h.swipe('w', 0, DOWN);
      const picked = field.text;
      h.swipe('t', 0, DOWN);
      const lacking = `${Typing.shown.im}|${Typing.shown.said}`;
      h.swipe('r', 0, DOWN);
      const wubi = Typing.shown.im;
      h.swipe('e', 0, DOWN);
      const english = Typing.shown.im;
      h.swipe('e', 0, DOWN);
      const back = Typing.shown.im;
      h.close();
      expect(none).assertEqual('');
      expect(picked).assertEqual(second + third);
      expect(lacking).assertEqual('engine-pinyin|还没添加二笔，在设置的「输入法」里添加');
      expect(`${wubi} ${english} ${back}`).assertEqual('engine-wubi keyboard-us engine-wubi');
    }));
    // @Uat("KB-511", "KB-512")
    it('newLineAndTheWordBefore', 0, async () => harnessCase('KeySwipesHarness/newLineAndTheWordBefore', async () => {
      const field = new FakeField();
      const slots = ['full/q.down\tdelete_word', 'full/w.down\tnew_line', 'full/e.down\trestore'];
      const swipes = settings(['key_swipes', `@1\tfirst-up\n${slots.join('\n')}`], ['swipe_guard_typing', false]);
      const h = await KeyboardHarness.typing(field, swipes);
      typed(h, 'women');
      h.type('nihao');
      h.swipe('q', 0, DOWN);
      const dropped = `${field.text}|${h.preedit()}`;
      h.swipe('q', 0, DOWN);
      h.settle();
      const gone = field.text;
      h.swipe('e', 0, DOWN);
      h.settle();
      const back = field.text;
      h.swipe('w', 0, DOWN);
      h.settle();
      const line = field.text;
      const one = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH);
      h.switchField(one);
      h.swipe('w', 0, DOWN);
      const said = `${one.text}|${Typing.shown.said}`;
      // a web page's, its Return a new line as far as it says: the page may send on the key
      const page = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_NEWLINE, '', '', true);
      h.switchField(page);
      h.swipe('w', 0, DOWN);
      h.settle();
      const broken = page.text;
      const pressed = page.calls.filter((c: string) => c.startsWith('key') || c === 'insert \n');
      // an app that says '' past its start: ⌫, and at its start nothing
      const untold = new FakeField();
      untold.untold = true;
      untold.text = 'two words';
      untold.start = 9;
      untold.end = 9;
      h.switchField(untold);
      h.swipe('q', 0, DOWN);
      h.settle();
      const oneLess = `${untold.text}|${untold.calls.filter((c: string) => c.startsWith('deleteForward')).join()}`;
      untold.start = 0;
      untold.end = 0;
      untold.calls.length = 0;
      h.swipe('q', 0, DOWN);
      h.settle();
      const atStart = untold.calls.filter((c: string) => c.startsWith('delete')).join();
      const word = new FakeField();
      h.switchField(word);
      Typing.chooseMethod('keyboard-us');
      h.settle();
      h.type('hel');
      const english = word.text;
      h.swipe('q', 0, DOWN);
      h.settle();
      const noWord = word.text;
      h.swipe('e', 0, DOWN);
      h.settle();
      const itsBack = word.text;
      h.close();
      expect(oneLess).assertEqual('two word|deleteForward 1');
      expect(atStart).assertEqual('');
      expect(broken).assertEqual('\n');
      expect(pressed.join()).assertEqual('');
      expect(field.calls.filter((c: string) => c.startsWith('key')).join()).assertEqual('');
      expect(`${english}|${noWord}|${itsBack}`).assertEqual('hel||hel');
      expect(dropped).assertEqual('我们|');
      expect(gone).assertEqual('');
      expect(back).assertEqual('我们');
      expect(line).assertEqual('我们\n');
      expect(said).assertEqual('|这个框不能换行');
    }));
    // in the emoji and the clipboard search what takes away or puts back does it to the letters searched for
    // @Uat("KB-511")
    it('theWordBeforeInASearch', 0, async () => harnessCase('KeySwipesHarness/theWordBeforeInASearch', async () => {
      const field = new FakeField();
      const slots = ['fn/backspace.up\tdelete_word', 'fn/backspace.down\trestore'];
      const h = await KeyboardHarness.typing(field, settings(['key_swipes', `@1\tfirst-up\n${slots.join('\n')}`]));
      typed(h, 'women');
      // 搜索 is a key of the emoji panel's: opened without it, the search has no skin tone and fails
      h.acts.openPanel('Emoji');
      h.acts.openPanel('EmojiSearch');
      h.type('xiao');
      const asked = EMOJI_PANEL.typed;
      const found = EMOJI_PANEL.found.length;
      h.swipe('backspace', 0, UP);
      const none = EMOJI_PANEL.typed;
      h.swipe('backspace', 0, UP);
      h.swipe('backspace', 0, DOWN);
      const back = EMOJI_PANEL.typed;
      h.acts.command('new_line');
      h.settle();
      const lines = `${EMOJI_PANEL.typed}|${field.text}`;
      h.acts.openPanel('Text');
      EMOJI_PANEL.close();
      CLIPBOARD.open();
      Typing.shown.clipboard = true;
      CLIPBOARD.startSearch();
      CLIPBOARD.asked(CLIPBOARD.query.letters('gy'));
      h.acts.command('new_line');
      const line = `${CLIPBOARD.typed}|${field.text}`;
      h.acts.command('delete_word');
      const clips = CLIPBOARD.typed;
      h.acts.command('restore');
      const clipsBack = CLIPBOARD.typed;
      CLIPBOARD.endSearch();
      Typing.shown.clipboard = false;
      h.settle();
      h.close();
      expect(`${asked}|${none}|${back}`).assertEqual('xiao||xiao');
      expect(found > 0).assertTrue();
      expect(`${clips}|${clipsBack}`).assertEqual('|gy');
      expect(`${lines}|${line}`).assertEqual('xiao|我们|gy|我们');
      expect(field.text).assertEqual('我们');
    }));
    // @Uat("KB-511")
    it('aPasswordsDeletionsAreNotPutBack', 0, async () => harnessCase('KeySwipesHarness/aPasswordsDeletionsAreNotPutBack', async () => {
      const seen: string[] = [];
      const h = await KeyboardHarness.typing(new FakeField());
      for (const pattern of [inputMethodEngine.PATTERN_TEXT, inputMethodEngine.PATTERN_PASSWORD]) {
        for (const command of ['backspace', 'delete_word']) {
          const field = new FakeField(pattern);
          field.text = 'mima ok';
          field.start = field.end = field.text.length;
          h.switchField(field);
          h.settle();
          if (command === 'backspace') {
            Typing.key('backspace');
          } else {
            h.acts.command(command);
          }
          h.settle();
          const left = field.text;
          h.acts.command('restore');
          h.settle();
          seen.push(`${left}>${field.text}`);
        }
      }
      h.close();
      expect(seen.join('|')).assertEqual('mima o>mima ok|mima >mima ok|mima o>mima o|mima o>mima o');
    }));
    // @Uat("KB-513", "KB-514")
    it('panelsAndSwitchesByCommand', 0, async () => harnessCase('KeySwipesHarness/panelsAndSwitchesByCommand', async () => {
      const slots = ['full/q.down\tone_handed', 'full/w.down\tkey_sound', 'full/e.down\tclipboard_favorites', 'full/r.down\tkaomoji',
        'full/t.down\tvibration'];
      const h = await KeyboardHarness.typing(new FakeField(), settings(['key_swipes', `@1\tfirst-up\n${slots.join('\n')}`]));
      h.swipe('w', 0, DOWN);
      await h.until(() => Typing.shown.said.startsWith('按键音'), 3000);
      const first = Typing.shown.said;
      h.swipe('w', 0, DOWN);
      await h.until(() => Typing.shown.said.startsWith('按键音') && Typing.shown.said !== first, 3000);
      const second = Typing.shown.said;
      const buzzes: string[] = [];
      for (let i = 0; i < 2; i++) {
        h.swipe('t', 0, DOWN);
        await h.until(() => Typing.shown.said.startsWith('振动') && !buzzes.includes(Typing.shown.said), 3000);
        buzzes.push(Typing.shown.said);
      }
      h.swipe('q', 0, DOWN);
      const hand = STYLE.shown();
      h.swipe('q', 0, DOWN);
      const both = STYLE.shown();
      h.swipe('e', 0, DOWN);
      CLIPBOARD.open();
      const favorites = Typing.shown.clipboard && CLIPBOARD.favorites;
      CLIPBOARD.show(false);
      Typing.shown.clipboard = false;
      h.swipe('r', 0, DOWN);
      const board = h.acts.board;
      h.close();
      expect(`${hand} ${both}`).assertEqual('ONE_HANDED NORMAL');
      expect([first, second].sort().join()).assertEqual(['按键音：关', '按键音：开'].sort().join());
      expect(buzzes.sort().join()).assertEqual(['振动：关', '振动：开'].sort().join());
      expect(favorites).assertTrue();
      expect(board).assertEqual('Emoticon');
    }));
    // the word, not the space after it; nothing while typing; forgotten once put away
    // @Uat("KB-492")
    it('theLastWordAgain', 0, async () => harnessCase('KeySwipesHarness/theLastWordAgain', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_swipes', '@1\tfirst-up\nfull/w.down\trepeat_commit'],
        ['swipe_guard_typing', false]));
      typed(h, 'nihao');
      h.tap('space');
      h.settle();
      h.swipe('w', 0, DOWN);
      const again = field.text;
      h.type('ni');
      h.swipe('w', 0, DOWN);
      const typing = `${field.text}|${h.preedit()}`;
      const next = new FakeField();
      h.switchField(next);
      h.swipe('w', 0, DOWN);
      const there = next.text;
      // an app may hide the panel between two of its fields: one started at once is no putting away (REFOCUS_MS)
      h.hide();
      const moved = new FakeField();
      h.switchField(moved);
      h.swipe('w', 0, DOWN);
      h.hide();
      h.clock.advance(2000);
      const last = new FakeField();
      h.switchField(last);
      h.swipe('w', 0, DOWN);
      const said = Typing.shown.said;
      h.close();
      expect(again).assertEqual('你好 你好');
      expect(typing).assertEqual('你好 你好|ni');
      expect(there).assertEqual('你好');
      expect(moved.text).assertEqual('你好');
      expect(last.text).assertEqual('');
      expect(said).assertEqual('还没有可以重复的内容');
    }));
    // @Uat("KB-493")
    it('theCursorAStepASwipe', 0, async () => harnessCase('KeySwipesHarness/theCursorAStepASwipe', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_swipes',
        '@1\tfirst-up\nfull/q.down\tcursor_left\nfull/w.down\tcursor_right\nfull/e.down\ttext:x']));
      typed(h, 'nihao');
      h.swipe('q', 0, DOWN);
      h.swipe('e', 0, DOWN);
      const inside = field.text;
      h.swipe('w', 0, DOWN);
      h.swipe('e', 0, DOWN);
      const end = field.text;
      h.close();
      expect(inside).assertEqual('你x好');
      expect(end).assertEqual('你x好x');
    }));
    // @Uat("KB-301")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb301
    it('swipeCommandsToTheEnds', 0, async () => harnessCase('KeySwipesHarness/swipeCommandsToTheEnds', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_swipes',
        '@1\tfirst-up\nfull/d.up\ttext:好\nfull/f.down\tfield_start\nfull/g.down\tfield_end\n' +
          'full/j.down\tselect_to_end\nfull/k.down\tselect_to_start'], ['swipe_guard_typing', false]));
      typed(h, 'nihao women');
      h.swipe('f', 0, DOWN);
      h.swipe('d', 0, UP);
      const start = field.text;
      h.swipe('g', 0, DOWN);
      h.swipe('d', 0, UP);
      const end = field.text;
      h.swipe('f', 0, DOWN);
      h.swipe('d', 0, UP);
      h.swipe('j', 0, DOWN);
      h.tap('backspace');
      h.settle();
      const toEnd = field.text;
      typed(h, 'nihao');
      h.swipe('k', 0, DOWN);
      h.tap('backspace');
      h.settle();
      const toStart = field.text;
      h.close();
      expect(start).assertEqual('好你好我们');
      expect(end).assertEqual('好你好我们好');
      expect(toEnd).assertEqual('好');
      expect(toStart).assertEqual('');
    }));
    // @Uat("KB-161")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb161
    it('strokeFilterOnTheLetters', 0, async () => harnessCase('KeySwipesHarness/strokeFilterOnTheLetters', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_drawing', 'StrokeFilter']));
      h.type('shi');
      const was = Typing.shown.candidates.slice();
      h.swipe('f', 2);
      const c = Typing.shown.candidates.slice();
      h.tap('backspace');
      h.settle();
      const back = Typing.shown.candidates.slice();
      const q = h.key('q').hit.bounds;
      const across = (q.bottom - q.top) / (h.key('w').hit.bounds.left - q.left);
      h.swipe('f', 0.3 * across);
      const p = h.preedit().replace(/[ ']/g, '');
      h.close();
      expect(was.includes('是') && !c.includes('是') && c.includes('十')).assertTrue();
      expect(back.includes('是')).assertTrue();
      expect(p).assertEqual('shif');
    }));
    // @Uat("TBL-141")
    it('aTableFiltersByStrokeAndTone', 0, async () => harnessCase('KeySwipesHarness/aTableFiltersByStrokeAndTone', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['key_drawing', 'StrokeFilter'],
        ['input_methods', '["engine-wubi"]']));
      const context = Typing.contextOf()!;
      chooseTones(context, false);
      try {
        h.type('w');
        const was = Typing.shown.candidates.slice();
        h.swipe('f', 2);
        const stroked = h.preedit();
        const kept = Typing.shown.candidates.slice();
        h.tap('backspace');
        h.settle();
        const back = Typing.shown.candidates.slice();
        chooseTones(context, true);
        h.swipe('x', 2, -1.5);
        const toned = h.preedit();
        const text = field.text;
        h.close();
        expect(stroked.slice(-1)).assertEqual('一');
        expect(kept[0] !== was[0]).assertTrue();
        expect(back[0]).assertEqual(was[0]);
        expect(toned.slice(-1)).assertEqual('ˊ');
        expect(text).assertEqual('');
      } finally {
        chooseTones(context, false);
      }
    }));
    // @Uat("KB-450")
    it('withTonesChosenALineDrawnIsATone', 0, async () => harnessCase('KeySwipesHarness/withTonesChosenALineDrawnIsATone',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['key_drawing', 'StrokeFilter']));
        const context = Typing.contextOf()!;
        chooseTones(context, true);
        try {
          h.type('zhong');
          h.swipe('w', 3);
          h.swipe('x', 2, -1.5);
          // ˋ from its lower end
          h.swipe('n', -1.5, -1.5);
          // straight down: no tone, no key
          h.swipe('t', 0, 2);
          const toned = h.preedit();
          chooseTones(context, false);
          h.swipe('t', 0, 2);
          const stroked = h.preedit();
          h.close();
          expect(toned.slice(-3)).assertEqual('ˉˊˋ');
          // the engine shows strokes before tones
          expect(stroked.slice(-4)).assertEqual('丨ˉˊˋ');
        } finally {
          chooseTones(context, false);
        }
      }));
    // @Uat("KB-451")
    it('twoFingersLeftFlipToTonesAndALineIsATone', 0, async () => harnessCase('KeySwipesHarness/twoFingersLeftFlipToTonesAndALineIsATone',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['key_drawing', 'StrokeFilter']));
        const context = Typing.contextOf()!;
        chooseTones(context, false);
        try {
          h.type('zhong');
          h.twoFingers('s', 'k', -2.5, 0);
          const tones = tonesChosen(context);
          const swiped = h.preedit();
          h.swipe('x', 2, -1.5);
          const toned = h.preedit();
          h.twoFingers('s', 'k', 2.5, 0);
          const strokes = !tonesChosen(context);
          h.close();
          expect(tones).assertTrue();
          expect(swiped.replace('|', '')).assertEqual('zhong');
          expect(toned.slice(-1)).assertEqual('ˊ');
          expect(strokes).assertTrue();
        } finally {
          chooseTones(context, false);
        }
      }));
    // @Uat("KB-474")
    it('thePanelOpensOverWhatIsTypedAndShutsAgain', 0, async () => harnessCase('KeySwipesHarness/thePanelOpensOverWhatIsTypedAndShutsAgain',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['key_swipes', '@1\tfirst-up\nfull/q.up\tpanel']));
        h.type('ni');
        h.twoFingers('s', 'k', 0, 1.5);
        const swiped = TOOLBAR.more && TOOLBAR.moreTitled;
        h.acts.command('panel');
        const shut = TOOLBAR.more;
        h.swipe('q', 0, UP);
        const again = TOOLBAR.more;
        h.acts.command('panel');
        const left = `${field.text}|${h.preedit().replace('|', '')}`;
        h.close();
        expect(swiped).assertTrue();
        expect(shut).assertFalse();
        expect(again).assertTrue();
        expect(left).assertEqual('|ni');
      }));
    // the pet's, 快速输入's list over the keys: it would lie over the panel
    // @Uat("KB-474")
    it('thePanelPutsTheQuickListAway', 0, async () => harnessCase('KeySwipesHarness/thePanelPutsTheQuickListAway', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      Typing.shown.quickList = true;
      h.acts.command('panel');
      const open = `${TOOLBAR.more}|${Typing.shown.quickList}`;
      h.acts.command('panel');
      h.close();
      expect(open).assertEqual('true|false');
    }));
    // @Uat("KB-474")
    it('thePanelsButtonsLeaveWhatIsTyped', 0, async () => harnessCase('KeySwipesHarness/thePanelsButtonsLeaveWhatIsTyped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const typed = (): string => `${field.text}|${h.preedit().replace('|', '')}|${TOOLBAR.more && TOOLBAR.moreTitled}`;
      const toggled = (): string => Typing.shown.toggles.map((t: BarToggle) => `${t.on}`).join(',');
      const left: string[] = [];
      h.type('ni');
      h.acts.command('panel');
      for (const key of ['trad_simp', 'full_width', 'punctuation']) {
        const was = toggled();
        act(key, () => {});
        h.settle();
        if (toggled() === was || typed() !== '|ni|true') {
          left.push(`${key}: ${toggled()} ${typed()}`);
        }
        act(key, () => {});
        h.settle();
      }
      // typed on after each flip: what is drawn may have nothing behind it
      for (const word of ['你好', '你好你好']) {
        const habits = Typing.settingsNow().useHabits;
        act('habits', () => {});
        await h.until(() => Typing.settingsNow().useHabits !== habits, 5000);
        h.settle();
        h.type('ha');
        h.tap('backspace');
        h.type('ao');
        h.tap('space');
        if (field.text !== word || h.preedit().length > 0) {
          left.push(`habits: ${typed()}`);
        }
        h.type('ni');
      }
      act('keyboard', () => {});
      KEYBOARD_PICKER.open();
      KEYBOARD_PICKER.pick('Keys18');
      h.settle();
      if (typed() !== '你好你好||false') {
        left.push(`keyboard: ${typed()}`);
      }
      h.close();
      expect(left.join(' ')).assertEqual('');
    }));
    // @Uat("KB-474")
    it('clearingPutsInWhatIsTyped', 0, async () => harnessCase('KeySwipesHarness/clearingPutsInWhatIsTyped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('ni');
      Typing.clearRecent('Hour');
      h.settle();
      const cleared = `${field.text}|${h.preedit()}|${Typing.shown.candidates.length}`;
      h.type('hao');
      h.tap('space');
      const on = field.text;
      h.close();
      expect(cleared).assertEqual('你||0');
      expect(on).assertEqual('你好');
    }));
    // the panels' 最近 go with it; those used before the span stay
    // @Uat("TB-313")
    it('clearingTakesThePanelsRecents', 0, async () => harnessCase('KeySwipesHarness/clearingTakesThePanelsRecents', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      // the test's context opens no preferences: a panel's store in memory, as before the first unlock
      const kept = SymbolStore.open(() => {
        throw new Error('none');
      });
      const now = Date.now();
      kept.recent.use('@', now - 7200000, true);
      kept.recent.use('#', now, true);
      const before = kept.shown(true).join('');
      Typing.clearRecent('Hour');
      h.settle();
      const left = kept.shown(true).join('');
      h.close();
      expect(`${before}|${left}`).assertEqual('#@|@');
    }));
    // Unicode input's code over English is not the field's word: it stays on the bar, and its first character goes in
    // @Uat("KB-474")
    it('clearingOverUnicodeFromEnglish', 0, async () => harnessCase('KeySwipesHarness/clearingOverUnicodeFromEnglish', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['input_methods', '["engine-pinyin","keyboard-us"]']));
      h.tap('lang');
      h.settle();
      Typing.unicode();
      h.type('smile');
      h.settle();
      const typed = `${field.text}|${h.preedit()}`;
      const first = Typing.shown.candidates[0];
      Typing.clearRecent('Hour');
      h.settle();
      const cleared = `${field.text}|${h.preedit()}|${Typing.shown.candidates.length}`;
      h.close();
      expect(typed).assertEqual('|Unicode：smile');
      expect(cleared).assertEqual(`${first}||0`);
    }));
    // in an address the letters go in, as before any panel: baidu, not 百度
    // @Uat("KB-474")
    it('clearingInAnAddressPutsTheLettersIn', 0, async () => harnessCase('KeySwipesHarness/clearingInAnAddressPutsTheLettersIn', async () => {
      const field = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
      const h = await KeyboardHarness.typing(field);
      h.type('baidu');
      Typing.clearRecent('Hour');
      h.settle();
      const cleared = `${field.text}|${h.preedit()}|${Typing.shown.candidates.length}`;
      h.close();
      expect(cleared).assertEqual('baidu||0');
    }));
    // @Uat("KB-453")
    it('twoThumbsTypingTypeBothKeysInTurn', 0, async () => harnessCase('KeySwipesHarness/twoThumbsTypingTypeBothKeysInTurn',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['key_drawing', 'StrokeFilter']));
        h.twoFingers('n', 'i', 0, 0);
        h.twoFingers('h', 'a', 0, 0);
        const p = h.preedit();
        h.close();
        expect(p.replace('|', '').replace(/ /g, '')).assertEqual('niha');
      }));
    // only a password field draws no strokes: an address's or a mail's field draws them as a text field does
    it('strokesDrawInAnyFieldButAPasswords', 0, async () => harnessCase('KeySwipesHarness/strokesDrawInAnyFieldButAPasswords',
      async () => {
        // the engine opens in a field that types Chinese, as the others are reached
        const h = await KeyboardHarness.typing(new FakeField(), settings(['key_drawing', 'StrokeFilter']));
        const seen: string[] = [`${Typing.strokeLift()}`];
        const patterns: number[] = [inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_EMAIL,
          inputMethodEngine.PATTERN_PASSWORD];
        for (const pattern of patterns) {
          h.switchField(new FakeField(pattern));
          seen.push(`${Typing.strokeLift()}`);
        }
        h.close();
        expect(seen.join(' ')).assertEqual('Medium Medium Medium undefined');
      }));
    // @Uat("HW-65")
    it('strokeKeysAreWrittenOnAndTypeAgain', 0, async () => harnessCase('KeySwipesHarness/strokeKeysAreWrittenOnAndTypeAgain',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(
          // the clock goes on with the waits below: at 中 it could end the piece by itself
          ['handwriting_pause', 'Slowest'], ['input_methods', '["engine-pinyin","engine-stroke"]']));
        Typing.chooseMethod('engine-stroke');
        h.settle();
        if (!Typing.shown.handwriting) {
          Typing.flipHandwriting();
        }
        // the keys made anew for writing before the first dot
        h.settle();
        await h.until(() => Typing.shown.writing, 5000);
        // not tap, which wants the key pressed
        const dot = (id: string): void => {
          const f = h.press(id);
          h.clock.advance(40);
          h.lift(f, id);
        };
        const written = (): boolean => Typing.ink?.written() ?? false;
        dot('n');
        const one = written();
        h.tap('backspace');
        // behind the recognizer's read of the dot
        await h.until(() => !written(), 5000);
        const none = `${written()}|${h.preedit()}`;
        dot('comma');
        dot('period');
        const two = written();
        await h.until(() => h.preedit().length > 0, 5000);
        const waiting = `${h.key('any').label}${h.key('split').label}`;
        h.tap('reset');
        await h.until(() => !(Typing.ink?.busy() ?? false), 5000);
        const reset = `${written()}|${h.preedit()}|${field.text}`;
        h.acts.command('handwriting');
        await h.until(() => !Typing.shown.writing, 5000);
        h.tap('n');
        h.settle();
        const typed = h.preedit();
        const faces = `${h.key('any').label}${h.key('split').label}`;
        h.close();
        expect(`${one} ${none} ${two}`).assertEqual('true false| true');
        expect(`${waiting} ${faces}`).assertEqual('*、 通配分词');
        expect(reset).assertEqual('false||');
        expect(typed.replace('|', '')).assertEqual('丶');
      }));
  });
}
