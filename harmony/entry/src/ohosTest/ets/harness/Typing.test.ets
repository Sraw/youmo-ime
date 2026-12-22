import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { Typing, VoiceHooks } from '../../../main/ets/ime/Typing';
import { Ink } from '../../../main/ets/ime/Ink';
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

// the bar itself, drawn over the test's own page: this module's, so with the case's keyboard
async function drawBar(h: KeyboardHarness): Promise<UIContext> {
  const delegator = abilityDelegatorRegistry.getAbilityDelegator();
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
    // @Uat("VO-91")
    it('aTalksRestIsOfferedOnceItsFieldIsSeenWithoutIt', 0, async () => harnessCase('TypingHarness/aTalksRestIsOfferedOnceItsFieldIsSeenWithoutIt',
      async () => {
        const said: string[] = [];
        const begun = '今天天气不错，下午一';
        const whole = `${begun}起去公园吧。`;
        // the panel hidden before the text or after it; the app only held up, and takes it later; told to have ended; still
        // shown, the field held up; the field alive
        for (const goes of ['hidden', 'then hidden', 'has it', 'ends', 'held up', 'refuses']) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.voiceBegan({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          Typing.voiceCompose('', begun);
          const shown = Typing.voiceShows();
          if (goes === 'refuses') {
            field.inserts = 'throws';
          } else {
            field.letGo();
          }
          if (goes === 'hidden') {
            h.hide();
          }
          const took = Typing.voiceCommit(whole);
          const rest = Typing.voiceRest(whole, shown);
          Typing.voiceEnded();
          if (!took) {
            Typing.offerAtNext(rest);
          }
          Typing.sayNext();
          const early = Typing.shown.said;
          if (goes === 'ends') {
            ImeEvents.inputStop();
          } else if (goes === 'then hidden' || goes === 'has it') {
            h.hide();
          }
          h.clock.advance(1000);
          field.readable = true;
          field.text = goes === 'has it' ? whole : field.text;
          field.start = field.text.length;
          field.end = field.start;
          Typing.shown.showing = true;
          h.switchField(field);
          said.push([goes, early, Typing.shown.said].join('|'));
          h.close();
        }
        const offer = '刚才没上屏的：起去公园吧。';
        expect(said.join(' / ')).assertEqual([`hidden||${offer}`, `then hidden||${offer}`, 'has it||', `ends||${offer}`, 'held up||',
          `refuses|刚才没上屏的：${whole}|刚才没上屏的：${whole}`].join(' / '));
      }));
    // @Uat("VO-91")
    it('aTextAFieldMayStillTakeIsOfferedOnlyAtAStart', 0, async () => harnessCase('TypingHarness/aTextAFieldMayStillTakeIsOfferedOnlyAtAStart',
      async () => {
        const text = '你好';
        const held = async (then: (h: KeyboardHarness, field: FakeField, has: (now: string) => void) => void): Promise<string> => {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.voiceBegan({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          Typing.voiceCommit(text);
          Typing.voiceEnded();
          Typing.offerAtNext(text);
          then(h, field, (now: string) => {
            field.readable = true;
            field.text = now;
            field.start = now.length;
            field.end = now.length;
            ImeEvents.selectionChanged(now.length, now.length);
          });
          const said = Typing.shown.said;
          h.close();
          return said;
        };
        const rows = [
          // read without it before the app takes it
          await held((_h: KeyboardHarness, field: FakeField) => {
            field.readable = true;
            Typing.sayNext();
          }),
          // taken, and a key typed after it
          await held((_h: KeyboardHarness, _field: FakeField, has: (now: string) => void) => has(`${text}a`)),
          // started again still held up, and it stays shown: let go of
          await held((h: KeyboardHarness, field: FakeField, has: (now: string) => void) => {
            h.hide();
            h.clock.advance(2000);
            Typing.shown.showing = true;
            h.switchField(field);
            h.clock.advance(1000);
            has('');
            h.switchField(field);
          }),
          // what is known not to be in waits for no other
          await held(() => {
            Typing.offerAtNext('再见');
            Typing.sayNext();
          }),
          // taken before the field is told to have ended, and not
          await held((h: KeyboardHarness, _field: FakeField, has: (now: string) => void) => {
            h.hide();
            has(text);
            ImeEvents.inputStop();
            h.switchField(new FakeField());
          }),
          await held((h: KeyboardHarness) => {
            h.hide();
            ImeEvents.inputStop();
            h.switchField(new FakeField());
          })
        ];
        expect(rows.join(' / ')).assertEqual(' /  /  / 刚才没上屏的：再见 /  / 刚才没上屏的：你好');
      }));
    // @Uat("VO-82")
    it('aTalkShowsNothingOverWhatIsSelected', 0, async () => harnessCase('TypingHarness/aTalkShowsNothingOverWhatIsSelected',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        let owns = true;
        field.insertTextSync('明天下午三点开会');
        h.settle();
        h.clock.advance(100);
        Typing.voiceBegan({ field: '', restarted: (_same: boolean, kept: boolean) => {
          owns = kept;
        }, taken: () => {} });
        field.selectByRangeSync({ start: 2, end: 6 });
        h.settle();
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
    // @Uat("HW-70")
    it('whatIsWrittenIsOfferedInTheNextBoxNotPutIn', 0, async () => harnessCase('TypingHarness/whatIsWrittenIsOfferedInTheNextBoxNotPutIn',
      async () => {
        // by its own key, not the system's back
        const putAway = (h: KeyboardHarness): void => {
          Typing.hideKeyboard();
          h.hide();
        };
        // [away] with 一 written and not yet put in; what the next box offers, and what the first has
        const left = async (first: FakeField, away: (h: KeyboardHarness, first: FakeField) => void): Promise<string> => {
          const h = await KeyboardHarness.typing(first);
          first.insertTextSync('甲');
          h.settle();
          if (!Typing.shown.handwriting) {
            Typing.flipHandwriting();
          }
          const ink = Typing.ink as Ink;
          ink.down(80, 150);
          ink.moved([140, 150, 200, 150, 260, 150, 320, 150]);
          ink.up();
          await h.until(() => Typing.composing(), 10000);
          away(h, first);
          const next = new FakeField();
          h.switchField(next);
          const said = `${Typing.shown.said}|${first.text}|${next.text}`;
          h.close();
          return said;
        };
        const rows = [
          await left(new FakeField(), () => {}),
          await left(new FakeField(), (h: KeyboardHarness) => putAway(h)),
          await left(new FakeField(), (h: KeyboardHarness, first: FakeField) => {
            first.inserts = 'throws';
            putAway(h);
          }),
          await left(new FakeField(), (h: KeyboardHarness, first: FakeField) => {
            first.inserts = 'throws-in';
            putAway(h);
          }),
          await left(new FakeField(), (h: KeyboardHarness) =>
            h.switchField(new FakeField(inputMethodEngine.PATTERN_NUMBER)))];
        expect(rows.join()).assertEqual('刚才没上屏的：一|甲|,|甲一|,刚才没上屏的：一|甲|,|甲一|,|甲|');
      }));
    // @Uat("HW-70")
    it('whatWasLeftIsOfferedInItsOrderTillPutInOnce', 0, async () => harnessCase('TypingHarness/whatWasLeftIsOfferedInItsOrderTillPutInOnce',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        // a talk's told first, though what was written was typed before it; then another field's
        Typing.offerAtNext('说的');
        Typing.offerAtNext('写的', false);
        const second = new FakeField();
        h.switchField(second);
        const first = Typing.shown.said;
        Typing.offerAtNext('后来的', false);
        h.clock.advance(7000);
        const next = new FakeField();
        h.switchField(next);
        const all = Typing.shown.said;
        h.hide();
        const away = Typing.shown.said;
        Typing.shownAgain();
        const back = Typing.shown.said;
        h.clock.advance(7900);
        const stays = Typing.shown.said;
        Typing.undoAct();
        const text = next.text;
        const last = new FakeField();
        h.switchField(last);
        const none = Typing.shown.said;
        h.close();
        expect(first).assertEqual('刚才没上屏的：写的说的');
        expect(all).assertEqual('刚才没上屏的：写的说的后来的');
        expect(away).assertEqual('');
        expect(back).assertEqual(all);
        expect(stays).assertEqual(all);
        expect(text).assertEqual('写的说的后来的');
        expect(second.text + last.text + none).assertEqual('');
      }));
    // @Uat("HW-70")
    it('anOfferGoesAfterEightSecondsAtAKeyAndInANumbersField', 0, async () => harnessCase('TypingHarness/anOfferGoesAfterEightSecondsAtAKeyAndInANumbersField',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const goes = (away: () => void): string => {
          Typing.offerAtNext('写的', false);
          h.switchField(new FakeField());
          const said = Typing.shown.said;
          away();
          h.switchField(new FakeField());
          return `${said}|${Typing.shown.said}`;
        };
        const left = [goes(() => h.clock.advance(8100)), goes(() => Typing.key('a')),
          goes(() => h.switchField(new FakeField(inputMethodEngine.PATTERN_NUMBER)))];
        h.close();
        left.forEach((l: string) => expect(l).assertEqual('刚才没上屏的：写的|'));
      }));
    // @Uat("LC-60")
    it('aThrowThatWentInIsNotOfferedAfterMoreIsTyped', 0, async () => harnessCase('TypingHarness/aThrowThatWentInIsNotOfferedAfterMoreIsTyped',
      async () => {
        // 你 throws and [way], then [next]; the notice and the text after
        const rows: string[] = [];
        const nexts = [() => Typing.text('好'), () => Typing.key('enter'), () => Typing.moveCursor(false, -1)];
        for (const way of ['throws-in', 'throws'] as ('throws-in' | 'throws')[]) {
          for (const next of nexts) {
            const field = new FakeField();
            const h = await KeyboardHarness.typing(field);
            field.insertTextSync('甲');
            h.settle();
            field.inserts = way;
            Typing.text('你');
            field.inserts = 'made';
            h.clock.advance(300);
            next();
            h.settle();
            h.clock.advance(3000);
            rows.push(`${field.text.trim()}${Typing.shown.kept}`);
            h.close();
          }
        }
        expect(rows.join()).assertEqual('甲你好,甲你,甲你,甲好,甲,甲');
      }));
    // @Uat("LC-60")
    it('aBoxSentByItsOwnButtonOffersNothing', 0, async () => harnessCase('TypingHarness/aBoxSentByItsOwnButtonOffersNothing',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.settle();
        field.inserts = 'throws-in';
        Typing.text('你');
        field.inserts = 'made';
        Typing.text('好吗');
        h.settle();
        const typed = field.text;
        field.clear();
        h.settle();
        h.clock.advance(3000);
        const kept = Typing.shown.kept;
        h.close();
        expect(typed).assertEqual('你好吗');
        expect(kept).assertEqual('');
      }));
    // @Uat("LC-60")
    it('twoPiecesTakenLateGoOneAtATime', 0, async () => harnessCase('TypingHarness/twoPiecesTakenLateGoOneAtATime',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        field.insertTextSync('甲');
        h.settle();
        field.inserts = 'late';
        for (const text of ['你', '好']) {
          Typing.text(text);
          h.clock.advance(900);
        }
        const kept = [Typing.shown.kept];
        for (let i = 0; i < 2; i++) {
          field.catchUp(1);
          h.settle();
          kept.push(Typing.shown.kept);
        }
        Typing.writeKept();
        h.settle();
        const text = field.text;
        h.close();
        expect(kept.join()).assertEqual('没写进去：你好，点一下输入框,没写进去：好，点一下输入框,');
        expect(text).assertEqual('甲你好');
      }));
    // @Uat("LC-60")
    it('aFieldThatCannotBeReadIsGivenNoCopies', 0, async () => harnessCase('TypingHarness/aFieldThatCannotBeReadIsGivenNoCopies',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        field.insertTextSync('甲');
        h.settle();
        field.inserts = 'throws';
        Typing.text('你');
        h.clock.advance(900);
        field.inserts = 'late';
        field.readable = false;
        for (let i = 0; i < 3; i++) {
          Typing.writeKept();
          h.clock.advance(900);
        }
        const asked = field.calls.filter((c: string) => c === 'insert 你').length;
        field.readable = true;
        field.catchUp();
        Typing.writeKept();
        h.settle();
        const text = field.text;
        // away with a write waited for: no timer goes on by itself
        field.inserts = 'throws';
        Typing.text('好');
        Typing.resized();
        ImeEvents.inputStop();
        h.clock.advance(5000);
        h.close();
        expect(asked).assertEqual(1);
        expect(text).assertEqual('甲你');
      }));
    // @Uat("LC-60")
    it('whatAFieldDoesNotTakeIsKeptAndPutInOnce', 0, async () => harnessCase('TypingHarness/whatAFieldDoesNotTakeIsKeptAndPutInOnce',
      async () => {
        const rows: string[] = [];
        for (const way of ['deaf', 'throws'] as ('deaf' | 'throws')[]) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          field.insertTextSync('甲');
          h.settle();
          field.inserts = way;
          Typing.text('你');
          h.clock.advance(200);
          Typing.text('好');
          const early = Typing.shown.kept;
          h.clock.advance(900);
          const kept = Typing.shown.kept;
          Typing.writeKept();
          h.clock.advance(900);
          const again = Typing.shown.kept;
          field.inserts = 'made';
          Typing.writeKept();
          h.settle();
          h.clock.advance(900);
          rows.push([early, kept, again, field.text, Typing.shown.kept].join('/'));
          h.close();
        }
        rows.forEach((r: string) => expect(r)
          .assertEqual('/没写进去：你好，点一下输入框/没写进去：你好，点一下输入框/甲你好/'));
      }));
    // @Uat("LC-60")
    it('aFieldHeldUpThatTakesItLateHasItOnce', 0, async () => harnessCase('TypingHarness/aFieldHeldUpThatTakesItLateHasItOnce',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        field.insertTextSync('甲');
        h.settle();
        field.inserts = 'late';
        Typing.text('你好');
        h.clock.advance(900);
        const kept = Typing.shown.kept;
        field.catchUp();
        h.settle();
        const told = Typing.shown.kept;
        Typing.writeKept();
        h.settle();
        const text = field.text;
        h.close();
        expect(kept).assertEqual('没写进去：你好，点一下输入框');
        expect(told).assertEqual('');
        expect(text).assertEqual('甲你好');
      }));
    // @Uat("LC-60")
    it('whatIsKeptGoesWithItsFieldAndIsNoneInAPassword', 0, async () => harnessCase('TypingHarness/whatIsKeptGoesWithItsFieldAndIsNoneInAPassword',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const kept = (pattern: number, away: () => void): string => {
          const field = new FakeField(pattern);
          h.switchField(field);
          field.insertTextSync('1');
          h.settle();
          field.inserts = 'deaf';
          Typing.text('2');
          h.clock.advance(900);
          const was = Typing.shown.kept.length > 0;
          away();
          return `${was} ${Typing.shown.kept.length > 0}`;
        };
        const text = inputMethodEngine.PATTERN_TEXT;
        const rows = [kept(text, () => h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL))),
          kept(text, () => h.hide()), kept(inputMethodEngine.PATTERN_PASSWORD, () => {})];
        h.close();
        expect(rows.join()).assertEqual('true false,true false,false false');
      }));
    // @Uat("TB-400")
    it('whatIsCopiedIsNotTypedOver', 0, async () => harnessCase('TypingHarness/whatIsCopiedIsNotTypedOver', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      field.insertTextSync('今天开会');
      field.selectByRangeSync({ start: 0, end: 2 });
      h.settle();
      // a slow app: it still copies what is selected
      let answer = (): void => {};
      field.extended = new Promise<void>((done: () => void) => answer = done);
      Typing.copyOut();
      h.clock.advance(1000);
      const slow = `${field.start} ${field.end}`;
      answer();
      await h.until(() => field.start === field.end, 1000);
      h.settle();
      Typing.text('，');
      const text = field.text;
      h.close();
      expect(slow).assertEqual('0 2');
      expect(text).assertEqual('今天，开会');
    }));
    // @Uat("VO-82")
    it('aTalkShowsInTheFieldAgainOnceNothingIsSelected', 0, async () => harnessCase('TypingHarness/aTalkShowsInTheFieldAgainOnceNothingIsSelected',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const told: boolean[] = [];
        field.insertTextSync('明天下午三点开会');
        h.settle();
        h.clock.advance(100);
        Typing.voiceBegan({ field: '', restarted: (_same: boolean, owns: boolean) => {
          told.push(owns);
        }, taken: () => {} });
        field.selectByRangeSync({ start: 2, end: 6 });
        h.settle();
        h.clock.advance(100);
        field.selectByRangeSync({ start: 8, end: 8 });
        h.settle();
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
    // a tap on a syllable not yet picked lists its characters alone; one picked changes only it, ⌫ takes that back
    // @Uat("PY-420")
    it('aTapOnASyllableChangesItAlone', 0, async () =>
      harnessCase('TypingHarness/aTapOnASyllableChangesItAlone', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        h.type('nihaoma');
        const typed = Typing.shown.preedit;
        Typing.tapCode(typed.indexOf('h') + 1);
        h.settle();
        const listed = Typing.shown.syllableListed;
        const single = Typing.shown.candidates.every((c: string) => Array.from(c).length === 1);
        const code = Typing.shown.preedit;
        const hao = Typing.shown.candidates[1];
        Typing.pick(1, hao);
        h.settle();
        const changed = Typing.shown.preedit;
        h.tap('backspace');
        h.settle();
        const undone = Typing.shown.preedit;
        h.close();
        expect(listed).assertEqual(1);
        expect(single).assertTrue();
        expect(code).assertEqual(typed);
        expect(changed.replace(/[ ']/g, '')).assertEqual(`ni${hao}ma`);
        expect(undone).assertEqual(typed);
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
    // @Uat("TBL-126")
    it('aTapOnStrokesPickedGoesBackToThemAndBackspaceTakesThemBack', 0, async () =>
      harnessCase('TypingHarness/aTapOnStrokesPickedGoesBackToThemAndBackspaceTakesThemBack', async () => {
        const h = await KeyboardHarness.typing(new FakeField(),
          new Map<string, preferences.ValueType>([['input_methods', '["engine-stroke"]']]));
        // the words are read off the main thread: strokes typed before them list characters alone, not listed again
        for (let tries = 0; tries < 50 && !Typing.shown.candidates.includes('晚上'); tries++) {
          while (Typing.shown.code !== '') {
            h.tap('backspace');
            h.settle();
          }
          await new Promise<void>((done: () => void) => {
            setTimeout(done, 100);
          });
          for (const c of "sz'sh'sz'nn'sz'pz") {
            Typing.key(c);
            h.settle();
          }
        }
        Typing.codeCursorTo(1);
        h.settle();
        const inside = Typing.shown.code;
        Typing.codeCursorTo(17);
        h.settle();
        Typing.pick(Typing.shown.candidates.indexOf('晚上'), '晚上');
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
        expect(inside).assertEqual("丨|乛'丨一'丨乛'丶丶'丨乛'丿乛");
        expect(picked).assertEqual("晚上丨乛'丶丶'丨乛'丿乛");
        expect(back).assertEqual("晚上|丨乛'丶丶'丨乛'丿乛");
        expect(first).assertEqual('晚上');
        expect(undone).assertEqual("丨乛'丨一|'丨乛'丶丶'丨乛'丿乛");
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
      // seven slots at the least: the right's four (手写, of no use here, keeps its place), the menu key's and two more
      for (const key of ['globe', 'undo']) {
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
