import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { Typing, VoiceHooks } from '../../../main/ets/ime/Typing';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { nearestEdge } from '../../../main/ets/ime/CodeEdges';
import { choose, toggleToolbar, Toolbar, TOOLBAR } from '../../../main/ets/ime/Toolbar';
import type { AddressOffer } from 'libyoumo_ohos.so';
import { ADDRESSES } from '../../../main/ets/ime/AddressOffers';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { Want } from '@kit.AbilityKit';
import { ComponentContent, FrameNode, UIContext, window } from '@kit.ArkUI';
import { abilityDelegatorRegistry } from '@kit.TestKit';

// 连按两下空格打出 「。」
const FULL_STOP: Map<string, preferences.ValueType> = new Map<string, preferences.ValueType>([['double_space', 'FullStop']]);

// space tapped twice, [apartMs] between the taps
function twoSpaces(h: KeyboardHarness, apartMs: number): void {
  h.tap('space');
  h.settle();
  h.clock.advance(apartMs);
  h.tap('space');
  h.settle();
}

@Builder
function barAlone(_of: Object) {
  Row() {
    Toolbar()
  }
  .width('100%')
  .height(44)
}

// the bar itself, drawn over the app's own page: this module's, so with the case's keyboard
async function drawBar(h: KeyboardHarness): Promise<UIContext> {
  const delegator = abilityDelegatorRegistry.getAbilityDelegator();
  await delegator.startAbility({ bundleName: 'io.github.sraw.youmo', abilityName: 'EntryAbility' });
  const top = await delegator.getCurrentTopAbility();
  const ui = (await window.getLastWindow(top.context)).getUIContext();
  const content = new ComponentContent<Object>(ui, wrapBuilder<[Object]>(barAlone), new Object());
  ui.getOverlayManager().addComponentContent(content);
  afterCase(() => {
    ui.getOverlayManager().removeComponentContent(content);
    content.dispose();
  });
  await h.until(() => widthOf(ui, 'bar-hide') > 0, 5000);
  return ui;
}

function widthOf(ui: UIContext, id: string): number {
  const node: FrameNode | null = ui.getFrameNodeById(id);
  return node === null ? 0 : node.getMeasuredSize().width;
}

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
    // what a field going away leaves to say is said at the next one's start, once
    // @Uat("VO-96")
    it('whatTheLastFieldLeftToSayIsSaidAtTheNext', 0, async () => harnessCase('TypingHarness/whatTheLastFieldLeftToSayIsSaidAtTheNext',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        Typing.tellAtNext('离开了输入框');
        ImeEvents.inputStop();
        const gone = Typing.shown.said;
        h.switchField(new FakeField());
        const next = Typing.shown.said;
        ImeEvents.inputStop();
        h.switchField(field);
        const after = Typing.shown.said;
        h.close();
        expect(gone).assertEqual('');
        expect(next).assertEqual('离开了输入框');
        expect(after).assertEqual('');
      }));
    // @Uat("VO-96")
    it('whatTheLastFieldLeftToSayIsNotSaidMuchLater', 0, async () => harnessCase('TypingHarness/whatTheLastFieldLeftToSayIsNotSaidMuchLater',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.tellAtNext('离开了输入框');
        ImeEvents.inputStop();
        h.clock.advance(6 * 60 * 1000);
        h.switchField(new FakeField());
        const next = Typing.shown.said;
        h.close();
        expect(next).assertEqual('');
      }));
    // the system turns to the next field before it tells: the preview a talk put meanwhile is in that one
    // @Uat("VO-96")
    it('aTalksPreviewPutAsTheFieldChangedIsTakenOffTheNext', 0, async () => harnessCase('TypingHarness/aTalksPreviewPutAsTheFieldChangedIsTakenOffTheNext',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        let same = true;
        const talk: VoiceHooks = {
          field: '', restarted: (kept: boolean) => {
            same = kept;
          }, taken: () => {}
        };
        Typing.voiceBegan(talk);
        const shown = Typing.voiceCompose('', '今天');
        const next = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        next.text = '今天';
        next.start = next.end = 2;
        next.preview = '今天';
        h.switchField(next);
        h.clock.advance(100);
        const took = Typing.voiceCommit('今天');
        const calls = next.calls.filter((c: string) => c.startsWith('insert'));
        const left = next.preview;
        h.close();
        expect(shown).assertTrue();
        expect(same).assertFalse();
        expect(took).assertFalse();
        expect(calls.length).assertEqual(0);
        expect(left).assertEqual('');
      }));
    // the preview stayed in the field talked into, and the next one has all of it selected (an address bar)
    // @Uat("VO-96")
    it('whatTheNextFieldHasSelectedStaysThoughATalksPreviewWasJustPut', 0, async () => harnessCase('TypingHarness/whatTheNextFieldHasSelectedStaysThoughATalksPreviewWasJustPut',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.voiceBegan({ field: '', restarted: () => {}, taken: () => {} });
        Typing.voiceCompose('', '今天');
        const next = new FakeField(inputMethodEngine.PATTERN_URI);
        next.text = 'example.com';
        next.end = next.text.length;
        h.switchField(next);
        h.clock.advance(100);
        const text = next.text;
        h.close();
        expect(text).assertEqual('example.com');
      }));
    // the preview's own cursor told back is no tap away: the code is in first, and the talk after it
    // @Uat("VO-82")
    it('whatIsTypedGoesInBeforeATalk', 0, async () => harnessCase('TypingHarness/whatIsTypedGoesInBeforeATalk',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        let taken = 0;
        h.type('nihao');
        Typing.commitFirst();
        Typing.voiceBegan({ field: '', restarted: () => {}, taken: () => {
          taken++;
        } });
        Typing.voiceCompose('', '今天');
        h.clock.advance(100);
        Typing.voiceCompose('', '今天天气');
        h.clock.advance(100);
        Typing.voiceCommit('今天天气不错');
        h.clock.advance(100);
        const text = field.text;
        h.close();
        expect(taken).assertEqual(0);
        expect(text).assertEqual('你好今天天气不错');
      }));
    // @Uat("VO-82")
    it('aTalkShowsNothingOverWhatIsSelected', 0, async () => harnessCase('TypingHarness/aTalkShowsNothingOverWhatIsSelected',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        let owns = true;
        field.insertTextSync('明天下午三点开会');
        h.clock.advance(100);
        Typing.voiceBegan({ field: '', restarted: (_same: boolean, kept: boolean) => {
          owns = kept;
        }, taken: () => {} });
        field.selectByRangeSync({ start: 2, end: 6 });
        h.clock.advance(100);
        Typing.voiceCompose('', '上午');
        const kept = field.text;
        Typing.voiceCommit('上午九点');
        const text = field.text;
        h.close();
        expect(owns).assertFalse();
        expect(kept).assertEqual('明天下午三点开会');
        expect(text).assertEqual('明天上午九点开会');
      }));
    // @Uat("VO-96")
    it('whatAFieldCouldNotTakeIsOfferedToTheNextButAPassword', 0, async () => harnessCase('TypingHarness/whatAFieldCouldNotTakeIsOfferedToTheNextButAPassword',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.offerAtNext('你好');
        h.switchField(new FakeField(inputMethodEngine.PATTERN_PASSWORD));
        const hidden = Typing.shown.said;
        Typing.offerAtNext('你好');
        const next = new FakeField();
        h.switchField(next);
        const said = Typing.shown.said;
        const before = next.text;
        Typing.undoAct();
        const after = next.text;
        h.close();
        expect(hidden).assertEqual('');
        expect(said).assertEqual('刚才没上屏的：你好');
        expect(before).assertEqual('');
        expect(after).assertEqual('你好');
      }));
    // @Uat("VO-96")
    it('anOfferGoesAsItsFieldTurnsIntoAPasswordAndAfterFiveMinutes', 0, async () => harnessCase('TypingHarness/anOfferGoesAsItsFieldTurnsIntoAPasswordAndAfterFiveMinutes',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.offerAtNext('你好');
        const next = new FakeField();
        h.switchField(next);
        const said = Typing.shown.said;
        const password = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
        Typing.attributesChanged(password.getEditorAttributeSync());
        const hidden = Typing.shown.said;
        Typing.undoAct();
        const text = next.text;
        Typing.offerAtNext('你好');
        h.clock.advance(5 * 60 * 1000 + 100);
        h.switchField(new FakeField());
        const late = Typing.shown.said;
        h.close();
        expect(said).assertEqual('刚才没上屏的：你好');
        expect(hidden).assertEqual('');
        expect(text).assertEqual('');
        expect(late).assertEqual('');
      }));
    // @Uat("VO-82")
    it('aTalkShowsInTheFieldAgainOnceNothingIsSelected', 0, async () => harnessCase('TypingHarness/aTalkShowsInTheFieldAgainOnceNothingIsSelected',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const told: boolean[] = [];
        field.insertTextSync('明天下午三点开会');
        h.clock.advance(100);
        Typing.voiceBegan({ field: '', restarted: (_same: boolean, owns: boolean) => {
          told.push(owns);
        }, taken: () => {} });
        field.selectByRangeSync({ start: 2, end: 6 });
        h.clock.advance(100);
        field.selectByRangeSync({ start: 8, end: 8 });
        h.clock.advance(100);
        h.close();
        expect(told.join()).assertEqual('false,true');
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
    // the pair's second after a candidate committed: the mark after it
    it('twoSpacesAfterPinyinTypeTheMark', 0, async () => harnessCase('TypingHarness/twoSpacesAfterPinyinTypeTheMark',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, FULL_STOP);
        h.type('nihao');
        twoSpaces(h, 0);
        const text = field.text;
        h.close();
        expect(text).assertEqual('你好。');
      }));
    // the first typed a space: the mark in its place; a third is a space again, the pair used up
    it('twoSpacesReplaceTheFirstAndAThirdIsASpace', 0, async () => harnessCase('TypingHarness/twoSpacesReplaceTheFirstAndAThirdIsASpace',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, FULL_STOP);
        twoSpaces(h, 0);
        const two = field.text;
        h.tap('space');
        h.settle();
        const three = field.text;
        h.close();
        expect(two).assertEqual('。');
        expect(three).assertEqual('。 ');
      }));
    // the first picked a part, the rest still typed: the second goes to the engine and uses the pair up all the same
    it('aSecondSpaceStillTypingUsesThePairUp', 0, async () => harnessCase('TypingHarness/aSecondSpaceStillTypingUsesThePairUp',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, FULL_STOP);
        h.type('nihao');
        // the bar's list is the whole list; paged, as a hardware keyboard's window, it is the page Space picks from
        Typing.hardwarePaging(true);
        h.settle();
        // a page that starts with a single character: Space picks it, hao left typed
        for (let i = 0; i < 30 && (Typing.shown.candidates[0] ?? '').length !== 1; i++) {
          Typing.key('pageDown', '');
          h.settle();
        }
        const part = Typing.shown.candidates[0] ?? '';
        h.tap('space');
        h.settle();
        const typing = Typing.composing();
        h.tap('space');
        h.settle();
        h.tap('space');
        h.settle();
        const text = field.text;
        h.close();
        expect(part.length).assertEqual(1);
        expect(typing).assertTrue();
        expect(text.startsWith(part)).assertTrue();
        expect(text.includes('。')).assertFalse();
        expect(text.slice(-1)).assertEqual(' ');
      }));
    // too far apart: two spaces
    it('twoSlowSpacesAreSpaces', 0, async () => harnessCase('TypingHarness/twoSlowSpacesAreSpaces', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, FULL_STOP);
      twoSpaces(h, 1000);
      const text = field.text;
      h.close();
      expect(text).assertEqual('  ');
    }));
    // a field whose keys type themselves (a password's) keeps its spaces as typed
    it('twoSpacesInAPasswordAreSpaces', 0, async () => harnessCase('TypingHarness/twoSpacesInAPasswordAreSpaces',
      async () => {
        // the engine opens in a field that types Chinese (a plain one opens none), as a password field is reached
        const h = await KeyboardHarness.typing(new FakeField(), FULL_STOP);
        const field = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
        h.switchField(field);
        h.settle();
        twoSpaces(h, 0);
        const text = field.text;
        h.close();
        expect(text).assertEqual('  ');
      }));
    // a tap on the code row's 你 goes back to it, 你 first; ⌫ takes the pick back, no letter gone
    // @Uat("PY-42")
    it('aTapOnAPickGoesBackToItAndBackspaceTakesItBack', 0, async () =>
      harnessCase('TypingHarness/aTapOnAPickGoesBackToItAndBackspaceTakesItBack', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        h.type('nihao');
        Typing.pick(Typing.shown.candidates.indexOf('你'), '你');
        h.settle();
        const picked = Typing.shown.code;
        Typing.codeCursorTo(1);
        h.settle();
        const back = Typing.shown.code;
        const first = Typing.shown.candidates[0];
        h.tap('backspace');
        h.settle();
        const undone = Typing.shown.code;
        h.close();
        expect(picked.replace(/ /g, '')).assertEqual('你hao');
        expect(back.startsWith('你|')).assertTrue();
        expect(first).assertEqual('你');
        expect(undone).assertEqual('ni| hao');
      }));
    // @Uat("LC-53")
    it('aPageTheSystemRefusesIsSaidAboveTheKeys', 0, async () =>
      harnessCase('TypingHarness/aPageTheSystemRefusesIsSaidAboveTheKeys', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const pages: string[] = [];
        let refused = true;
        afterCase(() => {
          Typing.pageStarter = undefined;
        });
        Typing.pageStarter = async (want: Want) => {
          pages.push(`${want.parameters?.['page']}`);
          if (refused) {
            throw new Error('refused');
          }
        };
        Typing.openApp('themes');
        await h.until(() => Typing.shown.said !== '', 1000);
        const said = Typing.shown.said;
        const undoable = Typing.shown.undoable;
        h.clock.advance(60000);
        const later = Typing.shown.said;
        refused = false;
        Typing.openApp('themes');
        await new Promise<void>((done: () => void) => {
          setTimeout(done, 100);
        });
        const opened = Typing.shown.said;
        // refused with the field gone before the answer: not said. Read with no field, as the next one's start clears it
        refused = true;
        Typing.openApp('themes');
        ImeEvents.inputStop();
        await new Promise<void>((done: () => void) => {
          setTimeout(done, 100);
        });
        const gone = Typing.shown.said;
        h.close();
        expect(pages.join()).assertEqual('themes,themes,themes');
        expect(gone).assertEqual('');
        expect(said).assertEqual('页面没有打开，可以从桌面点幽默输入法的图标');
        expect(undoable).assertFalse();
        expect(later).assertEqual('');
        expect(opened).assertEqual('');
      }));
    // a tap on the code line is no edit of English's word, whose letters are the field's
    it('aTapOnTheCodeLineLeavesEnglishsWord', 0, async () => harnessCase('TypingHarness/aTapOnTheCodeLineLeavesEnglishsWord', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      Typing.chooseMethod('keyboard-us');
      h.settle();
      h.type('hel');
      Typing.codeCursorTo(0);
      h.settle();
      h.type('p');
      const text = field.text;
      h.close();
      expect(text).assertEqual('help');
    }));
    // a pin the bar has no room for is refused and said, the bar as it was
    // @Uat("TB-372")
    it('aPinWithNoRoomIsRefused', 0, async () => harnessCase('TypingHarness/aPinWithNoRoomIsRefused', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const room = TOOLBAR.room;
      const works = TOOLBAR.works;
      const menu = TOOLBAR.menu;
      afterCase(() => {
        TOOLBAR.room = room;
        TOOLBAR.works = works;
        TOOLBAR.menu = menu;
      });
      TOOLBAR.works = ['undo', 'redo', 'clipboard', 'globe', 'emoji', 'voice', 'hide'];
      TOOLBAR.menu = true;
      TOOLBAR.room = 100;
      const start = Typing.toolbar();
      // seven slots at the least: 表情 语音 收起, ⋯'s and three more
      for (const key of ['globe', 'undo', 'redo']) {
        const before = Typing.toolbar();
        choose(key, 'left');
        await h.until(() => Typing.toolbar() !== before, 5000);
      }
      const was = Typing.toolbar();
      choose('clipboard', 'left');
      const said = Typing.shown.said;
      await new Promise<void>((done: () => void) => {
        setTimeout(done, 100);
      });
      const refused = Typing.toolbar();
      TOOLBAR.room = 393;
      choose('clipboard', 'left');
      await h.until(() => Typing.toolbar() !== was, 5000);
      h.close();
      expect(was !== start).assertTrue();
      expect(said).assertEqual('栏太窄，放不下');
      expect(refused).assertEqual(was);
    }));
    // three buttons over the whole bar, the gaps theirs; the addresses offered as the user types cover it
    // @Uat("TB-396")
    it('evenlySpacedAndCoveredByAddresses', 0, async () => harnessCase('TypingHarness/evenlySpacedAndCoveredByAddresses', async () => {
      const field = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      const h = await KeyboardHarness.typing(field, new Map<string, preferences.ValueType>([
        ['toolbar_buttons', 'undo,|,emoji,hide,|,clipboard,+'], ['toolbar_expand_button', false], ['toolbar_even_spacing', true],
        ['pinyin_keyboard', 'QwertyKeys']]));
      ADDRESSES.offer([]);
      const ui = await drawBar(h);
      const wide = ['clipboard', 'emoji', 'hide'].map((k: string) => widthOf(ui, `bar-${k}`));
      const lefts = ['clipboard', 'emoji', 'hide'].map((k: string) => ui.getFrameNodeById(`bar-${k}`)?.getPositionToWindow().x ?? -1);
      const offer: AddressOffer = { shown: '@qq.com', text: '@qq.com', deleteBefore: 0, deleteAfter: 0, cursor: 7 };
      ADDRESSES.offer([offer]);
      await h.until(() => widthOf(ui, 'address-0') > 0, 5000);
      const covered = ui.getFrameNodeById('bar-emoji') === null;
      ADDRESSES.offer([]);
      await h.until(() => widthOf(ui, 'bar-emoji') > 0, 5000);
      h.close();
      expect(covered).assertTrue();
      expect(lefts[0]).assertEqual(0);
      expect(Math.abs(wide[0] - wide[2]) <= 1 && wide[1] > wide[0]).assertTrue();
      expect(wide[0] + wide[1] + wide[2] > ui.vp2px(300)).assertTrue();
    }));
    // the arrow over a sum, with a toolbar to open: opened, and the sum does not cover it again as the bar is drawn anew
    // @Uat("TB-395")
    it('theArrowOverASumOpensTheToolbar', 0, async () => harnessCase('TypingHarness/theArrowOverASumOpensTheToolbar', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const fold = TOOLBAR.fold;
      const more = TOOLBAR.moreOnly;
      afterCase(() => {
        fold.dropSum();
        TOOLBAR.moreOnly = more;
      });
      TOOLBAR.moreOnly = false;
      if (fold.open(false)) {
        toggleToolbar();
      }
      fold.offerSum('3+3', '', 3);
      fold.open(false);
      const sum = fold.sumShown();
      // the menu key's tap, there or taken off
      toggleToolbar();
      const open = fold.open(false);
      const after = fold.sumShown();
      toggleToolbar();
      const folded = !fold.open(false) && fold.sumShown() === null;
      h.close();
      expect(sum).assertEqual('6');
      expect(open).assertTrue();
      expect(after).assertNull();
      expect(folded).assertTrue();
    }));
    // from ⋯'s panel onto a full toolbar: in its last button's slot, that one named, the panel open still
    // @Uat("TB-381")
    it('aButtonPutOnAFullToolbarNamesTheOneItMoved', 0, async () => harnessCase('TypingHarness/aButtonPutOnAFullToolbarNamesTheOneItMoved', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const room = TOOLBAR.room;
      const works = TOOLBAR.works;
      const menu = TOOLBAR.menu;
      const reserved = TOOLBAR.reserved;
      afterCase(() => {
        TOOLBAR.room = room;
        TOOLBAR.works = works;
        TOOLBAR.menu = menu;
        TOOLBAR.reserved = reserved;
        TOOLBAR.more = false;
        TOOLBAR.pressingInPanel = false;
      });
      // the menu key, ⌄ and ⋯ leave one slot, the clipboard's
      TOOLBAR.works = ['clipboard', 'theme', 'hide'];
      TOOLBAR.menu = true;
      TOOLBAR.reserved = 0;
      TOOLBAR.room = 176;
      const was = Typing.toolbar();
      TOOLBAR.more = true;
      TOOLBAR.pressingInPanel = true;
      TOOLBAR.pressing = 'theme';
      choose('theme', 'toolbar');
      await h.until(() => Typing.toolbar() !== was, 5000);
      const said = Typing.shown.said;
      const open = TOOLBAR.more;
      h.close();
      expect(said).assertEqual('主题放进展开栏了，剪贴板挪到了面板');
      expect(open).assertTrue();
    }));
    it('theNearestEdgeOfALineIsFoundInFewMeasures', 0, async () => harnessCase('TypingHarness/theNearestEdgeOfALineIsFoundInFewMeasures', () => {
      let measures = 0;
      // ten a character, 𠮷 (two units) one of them; Array.from would count its units on the device
      const width = (start: string): number => {
        measures++;
        let wide = 0;
        for (const _ of start) {
          wide += 10;
        }
        return wide;
      };
      expect([-5, 0, 4, 5, 6, 14, 16, 25, 29, 99].map((x: number) => nearestEdge('a𠮷b', x, width)).join())
        .assertEqual('0,0,0,0,1,1,3,3,4,4');
      expect(nearestEdge('', 5, width)).assertEqual(0);
      measures = 0;
      nearestEdge('a'.repeat(60), 333, width);
      expect(measures <= 7).assertTrue();
    }));
  });
}
