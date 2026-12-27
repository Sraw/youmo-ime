import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';
import { VoiceHooks } from '../../../main/ets/ime/FieldVoice';
import { Typing } from '../../../main/ets/ime/Typing';
import { Piece } from '../../../main/ets/ime/VoiceLost';
import { VoiceHeat } from '../../../main/ets/ime/VoiceHeat';
import { FontGapsMemory } from '../../../main/ets/ime/FontGaps';
import { Ink } from '../../../main/ets/ime/Ink';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { nearestEdge, startThatFits } from '../../../main/ets/ime/CodeEdges';
import { OverApp } from '../../../main/ets/ime/OverApp';
import { PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';
import { choose, MorePanel, toggleToolbar, Toolbar, toolbarBare, TOOLBAR } from '../../../main/ets/ime/Toolbar';
import { ExpandedGrid, GRID } from '../../../main/ets/ime/ExpandedGrid';
import { EMOJI_PANEL } from '../../../main/ets/ime/EmojiPanel';
import { CANDIDATES } from '../../../main/ets/ime/CandidateBar';
import { ENGLISH } from '../../../main/ets/common/InputMethods';
import { storeFree } from '../../../main/ets/common/StoreCalls';
import { AddressOffer, prepareImport } from 'libyoumo_ohos.so';
import { IMPORT_ASKED, ImportAsk, importFile, importsToDo } from '../../../main/ets/common/WordFiles';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { ADDRESSES } from '../../../main/ets/ime/AddressOffers';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { fileIo } from '@kit.CoreFileKit';
import { Want } from '@kit.AbilityKit';
import { ComponentContent, FrameNode, UIContext, window } from '@kit.ArkUI';
import { abilityDelegatorRegistry, Driver } from '@kit.TestKit';
import { BAR_TOGGLES, BAR_WORKS } from '../../../main/ets/common/BarButtons';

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

// what the page asks as it is drawn, whether the toolbar may fill the code row: the id says the answer it was last drawn with
@ComponentV2
struct BareToolbar {
  build() {
    Row()
      .width(10)
      .height(10)
      .id(toolbarBare() ? 'toolbar-bare' : 'toolbar-covered')
  }
}

@Builder
function bareAlone(_of: Object) {
  BareToolbar()
}

@Builder
function noticeAlone(_of: Object) {
  OverApp()
}

// the words' cells drawn on the expanded page, as each asks its font
let cellsMade: number = 0;

@Builder
function gridAlone(_of: Object) {
  Column() {
    ExpandedGrid({
      measure: (t: string) => t.length * 60,
      family: () => {
        cellsMade++;
        return 'sans-serif';
      }
    })
  }
  .width('100%')
  .height(200)
}

class MoreRoom {
  high: number = 0;
}

@Builder
function moreAlone(room: Object) {
  Column() {
    MorePanel()
  }
  .width('100%')
  .height((room as MoreRoom).high)
}

// where a node is in the window, in px: left, top, right, bottom; the part of it in sight or not
function placeOf(ui: UIContext, id: string): number[] {
  const node = present(ui.getFrameNodeById(id), id);
  const at = node.getPositionToWindow();
  const size = node.getMeasuredSize();
  const x = ui.vp2px(at.x);
  const y = ui.vp2px(at.y);
  return [x, y, x + size.width, y + size.height];
}

// the bar itself, drawn over the test's own page: this module's, so with the case's keyboard
async function drawBar(h: KeyboardHarness): Promise<UIContext> {
  return drawOver(h, wrapBuilder<[Object]>(barAlone), 'bar-hide');
}

async function drawOver(h: KeyboardHarness, what: WrappedBuilder<[Object]>, shows: string, given: Object = new Object()): Promise<UIContext> {
  const delegator = abilityDelegatorRegistry.getAbilityDelegator();
  const top = await delegator.getCurrentTopAbility();
  const ui = (await window.getLastWindow(top.context)).getUIContext();
  const content = new ComponentContent<Object>(ui, what, given);
  ui.getOverlayManager().addComponentContent(content);
  afterCase(() => {
    ui.getOverlayManager().removeComponentContent(content);
    content.dispose();
  });
  await h.until(() => widthOf(ui, shows) > 0, 5000);
  return ui;
}

function widthOf(ui: UIContext, id: string): number {
  const node: FrameNode | null = ui.getFrameNodeById(id);
  return node === null ? 0 : node.getMeasuredSize().width;
}

export default function typingHarnessTest() {
  describe('TypingHarness', () => {
    // through the real SystemPacks and its library: what stands in the group's directory goes, the app's own types on
    // @Uat("SET-42")
    it('anImportOfNoUseAndAHalfOneGoAndTypingGoesOn', 0, async () => harnessCase('TypingHarness/anImportOfNoUseAndAHalfOneGoAndTypingGoesOn',
      async () => {
        const left = ['text.youmopack', 'text.youmopack.part'];
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, new Map<string, preferences.ValueType>(),
          new Map<string, string>(left.map((name: string): [string, string] => [name, 'cut short'])));
        const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness`;
        const there = (): number => left.filter((name: string) => fileIo.accessSync(`${dir}/${name}`)).length;
        const before = there();
        h.clock.advance(2900);
        const early = there();
        h.clock.advance(200);
        await h.until(() => there() === 0, 5000);
        'nihao'.split('').forEach((k: string) => h.tap(k));
        h.settle();
        const first = Typing.shown.candidates[0];
        h.close();
        expect(`${before} ${early} ${first}`).assertEqual('2 2 你好');
      }));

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
        Typing.voice.began(talk);
        const shown = Typing.voice.compose('', '今天');
        const next = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        next.text = '今天';
        next.start = next.end = 2;
        next.preview = '今天';
        h.switchField(next);
        h.clock.advance(100);
        const took = Typing.voice.commit('今天');
        const calls = next.calls.filter((c: string) => c.startsWith('insert'));
        const left = next.preview;
        h.close();
        expect(shown).assertTrue();
        expect(same).assertFalse();
        expect(took).assertFalse();
        expect(calls.length).assertEqual(0);
        expect(left).assertEqual('');
      }));
    // a chat box's Return sends once it has text, the talk's own preview's too, and not again once that is sent
    // @Uat("VO-29")
    it('aReturnKeyThatChangesUnderATalkLeavesItInItsField', 0, async () => harnessCase('TypingHarness/aReturnKeyThatChangesUnderATalkLeavesItInItsField',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const told: string[] = [];
        const turns = (key: number, pattern: number = inputMethodEngine.PATTERN_TEXT): void => {
          ImeEvents.attributeChanged(new FakeField(pattern, key).getEditorAttributeSync());
          h.settle();
        };
        Typing.voice.began({
          field: '', restarted: (same: boolean, owns: boolean) => {
            told.push(`${same} ${owns}`);
          }, taken: () => {}
        });
        Typing.voice.compose('', '今天');
        turns(inputMethodEngine.ENTER_KEY_TYPE_SEND);
        const goesOn = Typing.voice.compose('今天', '天气');
        Typing.voice.compose('天气', '');
        turns(inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED);
        const took = Typing.voice.commit('很好');
        turns(inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, inputMethodEngine.PATTERN_EMAIL);
        const elsewhere = Typing.voice.commit('不去');
        const text = field.text;
        h.close();
        expect(goesOn && took && !elsewhere).assertTrue();
        expect(text).assertEqual('今天天气很好');
        expect(told[0]).assertEqual('true true');
        // no preview there: the talk may still compose
        expect(told[1]).assertEqual('true true');
        expect(told[2].startsWith('false')).assertTrue();
      }));
    // two boxes of a form may differ in it alone, told ahead of the second one's start; one changed a while ago is the talk's
    // @Uat("VO-30")
    it('aFieldStartedWithAnotherReturnKeyIsNoneOfATalks', 0, async () => harnessCase('TypingHarness/aFieldStartedWithAnotherReturnKeyIsNoneOfATalks',
      async () => {
        // [why, how long the Return key was told ahead of the start, whether the talk goes on into it]
        const rows: [string, number, boolean][] = [
          ['not told ahead', 0, false], ['told just ahead', 100, false], ['changed a while ago: the talk\'s own', 1000, true]
        ];
        const starts = async (waits: number): Promise<string> => {
          const h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_NEXT));
          let kept = true;
          Typing.voice.began({
            field: '', restarted: (same: boolean) => {
              kept = same;
            }, taken: () => {}
          });
          const next = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_DONE);
          if (waits > 0) {
            ImeEvents.attributeChanged(next.getEditorAttributeSync());
            h.clock.advance(waits);
          }
          h.switchField(next);
          const took = Typing.voice.commit('今天');
          h.close();
          return `${kept} ${took} ${next.text}`;
        };
        const wrong: string[] = [];
        for (const r of rows) {
          const got = await starts(r[1]);
          if (got !== (r[2] ? 'true true 今天' : 'false false ')) {
            wrong.push(`${r[0]}: ${got}`);
          }
        }
        expect(wrong.join('\n')).assertEqual('');
      }));
    // an engine closed before it could say that some of what was learned is not read: the next one says it, once
    // @Uat("WD-47")
    it('learningSetAsideIsSaidThoughItsEngineIsClosedFirst', 0, async () => harnessCase('TypingHarness/learningSetAsideIsSaidThoughItsEngineIsClosedFirst',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        h.type('shijie');
        h.tap('space');
        h.settle();
        Typing.close();
        // past its header, garbled and longer: no torn append, damage
        const log = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness/engine/learn.log`;
        const file = fileIo.openSync(log, fileIo.OpenMode.READ_WRITE);
        const bytes = new Uint8Array(fileIo.statSync(log).size + 1);
        fileIo.readSync(file.fd, bytes.buffer, { offset: 0 });
        bytes[bytes.length - 4] ^= 0xff;
        bytes[bytes.length - 1] = 0x5a;
        fileIo.writeSync(file.fd, bytes.buffer, { offset: 0 });
        fileIo.closeSync(file);
        // opened by a key, not by a field's start, which would say it
        h.type('n');
        const typing = Typing.shown.said;
        Typing.close();
        const said: string[] = [];
        for (let i = 0; i < 2; i++) {
          h.switchField(new FakeField());
          said.push(Typing.shown.said.substring(0, 13));
        }
        h.close();
        expect(typing).assertEqual('');
        expect(said.join('|')).assertEqual('学习记录有读不出来的内容：|');
      }));
    // the preview stayed in the field talked into, and the next one has all of it selected (an address bar)
    // @Uat("VO-96")
    it('whatTheNextFieldHasSelectedStaysThoughATalksPreviewWasJustPut', 0, async () => harnessCase('TypingHarness/whatTheNextFieldHasSelectedStaysThoughATalksPreviewWasJustPut',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
        Typing.voice.compose('', '今天');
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
        Typing.voice.began({ field: '', restarted: () => {}, taken: () => {
          taken++;
        } });
        Typing.voice.compose('', '今天');
        h.clock.advance(100);
        Typing.voice.compose('', '今天天气');
        h.clock.advance(100);
        Typing.voice.commit('今天天气不错');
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
          Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          Typing.voice.compose('', begun);
          const shown = Typing.voice.shows();
          if (goes === 'refuses') {
            field.inserts = 'throws';
          } else {
            field.letGo();
          }
          if (goes === 'hidden') {
            h.hide();
          }
          const took = Typing.voice.commit(whole);
          const rest = Typing.voice.rest(whole, shown);
          Typing.voice.ended();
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
        expect(said.join(' / ')).assertEqual([`hidden||${offer}`, `then hidden||${offer}`, 'has it||', `ends||${offer}`, `held up||${offer}`,
          `refuses|刚才没上屏的：${whole}|刚才没上屏的：${whole}`].join(' / '));
      }));
    // @Uat("VO-121")
    it('aPieceOfATalkGoneInLateIsTakenOffItsOfferAlone', 0, async () => harnessCase('TypingHarness/aPieceOfATalkGoneInLateIsTakenOffItsOfferAlone',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const pieces: Piece[] = [];
        Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
        field.inserts = 'throws';
        for (const text of ['今天', '很好']) {
          Typing.voice.commit(text);
          pieces.push({ text: text, aside: Typing.voiceAside() });
          field.readable = false;
        }
        Typing.voice.ended();
        h.hide();
        Typing.offerPieces(pieces);
        field.readable = true;
        field.text = '很好';
        field.start = field.end = field.text.length;
        Typing.shown.showing = true;
        h.switchField(field);
        const said = Typing.shown.said;
        h.close();
        expect(pieces.map((p: Piece) => p.aside !== undefined).join()).assertEqual('false,true');
        expect(said).assertEqual('刚才没上屏的：今天');
      }));
    // @Uat("VO-121")
    it('aTextAFieldMayStillTakeIsOfferedOnlyAtAStart', 0, async () => harnessCase('TypingHarness/aTextAFieldMayStillTakeIsOfferedOnlyAtAStart',
      async () => {
        const text = '你好';
        const held = async (then: (h: KeyboardHarness, field: FakeField, has: (now: string) => void) => void): Promise<string> => {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          Typing.voice.commit(text);
          Typing.voice.ended();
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
          // started again still held up, and then seen without it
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
        expect(rows.join(' / ')).assertEqual(' /  / 刚才没上屏的：你好 / 刚才没上屏的：再见 /  / 刚才没上屏的：你好');
      }));
    // @Uat("VO-170")
    it('whatWasTypedAfterATextThrownAtNeitherHidesNorLosesIt', 0,
      async () => harnessCase('TypingHarness/whatWasTypedAfterATextThrownAtNeitherHidesNorLosesIt', async () => {
        const said: string[] = [];
        // neither ever, before what was typed, or late, once read without it
        for (const taken of ['no', 'yes', 'late']) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          Typing.voice.commit('你好');
          Typing.voice.ended();
          Typing.offerAtNext('你好');
          h.switchField(field);
          // the app takes calls again, what was typed goes in, and only then can it be read
          field.inserts = 'made';
          if (taken === 'yes') {
            field.insertTextSync('你好');
          }
          Typing.text('很远');
          h.clock.advance(1100);
          field.readable = true;
          // read at 3 s, and again a second later
          h.clock.advance(2000);
          const early = Typing.shown.said;
          if (taken === 'late') {
            field.text = '你好很远';
            field.start = field.end = field.text.length;
          }
          h.clock.advance(1000);
          said.push(`${field.text}|${early}|${Typing.shown.said}`);
          h.close();
        }
        expect(said.join(' / ')).assertEqual('很远||刚才没上屏的：你好 / 你好很远|| / 你好很远||');
      }));
    // @Uat("VO-170")
    it('aTextTakenLateIsNotOfferedAgainWhateverIsDoneAfterIt', 0,
      async () => harnessCase('TypingHarness/aTextTakenLateIsNotOfferedAgainWhateverIsDoneAfterIt', async () => {
        const moves = (at: number): void => ImeEvents.selectionChanged(at, at);
        const puts = (field: FakeField, text: string): void => {
          field.text = text;
          field.start = field.end = text.length;
          moves(text.length);
        };
        // [what is done once the app took it, what is said after]
        const rows: [string, (h: KeyboardHarness, field: FakeField) => void][] = [
          // told to the app, which puts the line in itself
          ['Return', (h: KeyboardHarness, field: FakeField) => {
            h.tap('enter');
            expect(field.calls.some((c: string) => c.startsWith('keyFunction '))).assertTrue();
            field.text = '你好\n';
            field.start = field.end = 3;
          }],
          ['sent', (_h: KeyboardHarness, field: FakeField) => {
            puts(field, '你好');
            puts(field, '');
          }],
          ['the cursor moved', (_h: KeyboardHarness, field: FakeField) => {
            field.start = field.end = 0;
            moves(0);
          }],
          ['the cursor moved by the keyboard', () => Typing.moveCursor(false, -1)],
          ['a space of the app\'s', (_h: KeyboardHarness, field: FakeField) => {
            field.text = '你好 ';
            field.start = field.end = 3;
          }],
          ['a character deleted', (h: KeyboardHarness, field: FakeField) => {
            h.tap('backspace');
            field.text = '你';
            field.start = field.end = 1;
          }],
          ['the next talk\'s preview', (_h: KeyboardHarness, field: FakeField) => {
            Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
            Typing.voice.compose('', '今天');
            field.text = '你好今天';
            field.start = field.end = 4;
          }]
        ];
        const said: string[] = [];
        for (const row of rows) {
          const field = new FakeField(undefined, row[0] === 'Return' ? inputMethodEngine.ENTER_KEY_TYPE_SEND : undefined, '', '', true);
          const h = await KeyboardHarness.typing(field);
          Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          Typing.voice.commit('你好');
          Typing.voice.ended();
          Typing.offerAtNext('你好');
          field.inserts = 'made';
          field.text = '你好';
          field.start = field.end = 2;
          row[1](h, field);
          field.readable = true;
          let shown = '';
          for (let i = 0; i < 8; i++) {
            h.clock.advance(1000);
            shown = shown.length > 0 ? shown : Typing.shown.said;
          }
          said.push(`${row[0]}:${shown}`);
          h.close();
        }
        expect(said.join(' / ')).assertEqual(rows.map((r) => `${r[0]}:`).join(' / '));
      }));
    // @Uat("VO-170")
    it('wordsThatMayBeInAreSaidWithNothingToPutThemInBy', 0,
      async () => harnessCase('TypingHarness/wordsThatMayBeInAreSaidWithNothingToPutThemInBy', async () => {
        const leaves = (h: KeyboardHarness): void => {
          h.hide();
          ImeEvents.inputStop();
          h.switchField(new FakeField());
        };
        const has = (field: FakeField, text: string, at: number = text.length): void => {
          field.readable = true;
          field.text = text;
          field.start = field.end = at;
        };
        const rows: [string[], (h: KeyboardHarness, field: FakeField) => void, string][] = [
          // never read
          [['你好'], (h: KeyboardHarness) => {
            Typing.text('a');
            leaves(h);
          }, '可能没上屏：你好|false'],
          [['你好'], (h: KeyboardHarness) => {
            Typing.moveCursor(false, -1);
            leaves(h);
          }, '可能没上屏：你好|false'],
          // read once without it, then held up again
          [['你好'], (h: KeyboardHarness, field: FakeField) => {
            has(field, '说');
            h.clock.advance(1000);
            field.readable = false;
            Typing.moveCursor(false, -1);
            leaves(h);
          }, '刚才没上屏的：你好|true'],
          // the cursor moved in a long note
          [['你好'], (h: KeyboardHarness, field: FakeField) => {
            has(field, '说'.repeat(1500), 1200);
            ImeEvents.selectionChanged(1200, 1200);
            for (let i = 0; i < 4; i++) {
              h.clock.advance(1000);
            }
          }, '可能没上屏：你好|false'],
          // taken late and sent, then something else there before the next read
          [['你好'], (h: KeyboardHarness, field: FakeField) => {
            for (const now of ['你好', '', '嗯']) {
              has(field, now);
              ImeEvents.selectionChanged(now.length, now.length);
            }
            for (let i = 0; i < 4; i++) {
              h.clock.advance(1000);
            }
          }, '可能没上屏：你好|false'],
          // offered, then taken with the keyboard hidden, and its box come back to
          [['你好'], (h: KeyboardHarness, field: FakeField) => {
            has(field, '说');
            for (let i = 0; i < 4; i++) {
              h.clock.advance(1000);
            }
            expect(Typing.shown.said).assertEqual('刚才没上屏的：你好');
            h.hide();
            has(field, '说你好');
            ImeEvents.inputStop();
            h.switchField(field);
          }, '|false'],
          // two of them, both taken, or the first alone
          [['今天', '很好'], (h: KeyboardHarness, field: FakeField) => {
            has(field, '今天，很好');
            for (let i = 0; i < 4; i++) {
              h.clock.advance(1000);
            }
          }, '|false'],
          [['今天', '很好'], (h: KeyboardHarness, field: FakeField) => {
            has(field, '今天 ');
            for (let i = 0; i < 4; i++) {
              h.clock.advance(1000);
            }
          }, '刚才没上屏的：很好|true']
        ];
        const seen: string[] = [];
        for (const row of rows) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          for (const text of row[0]) {
            Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
            Typing.voice.commit(text);
            Typing.voice.ended();
            Typing.offerAtNext(text);
          }
          field.inserts = 'made';
          row[1](h, field);
          const said = Typing.shown.said;
          seen.push(`${said}|${said.length > 0 && Typing.shown.undoable}`);
          h.close();
        }
        expect(seen.join(' / ')).assertEqual(rows.map((r) => r[2]).join(' / '));
      }));
    // @Uat("VO-170")
    it('anOfferIsTakenBackOnceItsTextIsInAndTappedPutsNoneTwice', 0,
      async () => harnessCase('TypingHarness/anOfferIsTakenBackOnceItsTextIsInAndTappedPutsNoneTwice', async () => {
        const seen: string[] = [];
        for (const told of [true, false]) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field);
          Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
          Typing.shown.showing = true;
          field.inserts = 'throws';
          field.readable = false;
          Typing.voice.commit('你好');
          Typing.voice.ended();
          Typing.offerAtNext('你好');
          field.inserts = 'made';
          field.readable = true;
          h.clock.advance(1000);
          h.clock.advance(1000);
          h.clock.advance(1000);
          const offered = Typing.shown.said;
          field.text = '你好';
          field.start = field.end = 2;
          if (told) {
            ImeEvents.selectionChanged(2, 2);
          }
          const after = Typing.shown.said;
          Typing.undoAct();
          seen.push(`${offered}|${after}|${field.text}`);
          h.close();
        }
        expect(seen.join(' / ')).assertEqual('刚才没上屏的：你好||你好 / 刚才没上屏的：你好|刚才没上屏的：你好|你好');
      }));
    // @Uat("VO-170")
    it('aFieldThatCannotBeReadIsAskedLessAndLess', 0, async () => harnessCase('TypingHarness/aFieldThatCannotBeReadIsAskedLessAndLess',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        Typing.voice.began({ field: '', restarted: () => {}, taken: () => {} });
        Typing.shown.showing = true;
        field.inserts = 'throws';
        field.readable = false;
        Typing.voice.commit('你好');
        Typing.voice.ended();
        Typing.offerAtNext('你好');
        field.reads.splice(0);
        const at: number[] = [];
        for (let s = 1; s <= 95; s++) {
          h.clock.advance(1000);
          if (field.reads.length > 0) {
            at.push(s);
          }
          field.reads.splice(0);
        }
        h.close();
        expect(at.join()).assertEqual('1,3,7,15,31,61,91');
      }));
    // @Uat("VO-62")
    it('thePhonesHeatIsToldAtTheStartAsItChangesAndEveryTenSeconds', 0,
      async () => harnessCase('TypingHarness/thePhonesHeatIsToldAtTheStartAsItChangesAndEveryTenSeconds', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        let level = 1;
        let mode = 600;
        let changed: () => void = () => {};
        let stopped = 0;
        const told: string[] = [];
        const heat = new VoiceHeat({
          heat: () => level,
          powerMode: () => mode,
          listen: (c: () => void) => {
            changed = c;
          },
          stop: () => {
            stopped++;
          }
        });
        heat.watch((l: number, m: number) => {
          told.push(`${l} ${m}`);
        });
        level = 3;
        changed();
        mode = 601;
        h.clock.advance(10000);
        heat.close();
        heat.close();
        changed();
        h.clock.advance(30000);
        h.close();
        expect(told.join()).assertEqual('1 600,3 600,3 601');
        expect(stopped).assertEqual(1);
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
        Typing.voice.began({ field: '', restarted: (_same: boolean, kept: boolean) => {
          owns = kept;
        }, taken: () => {} });
        field.selectByRangeSync({ start: 2, end: 6 });
        h.settle();
        h.clock.advance(100);
        Typing.voice.compose('', '上午');
        const kept = field.text;
        Typing.voice.commit('上午九点');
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
    it('anOfferStaysAsTheInputMethodChanges', 0, async () => harnessCase('TypingHarness/anOfferStaysAsTheInputMethodChanges',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.offerAtNext('你好');
        const next = new FakeField();
        h.switchField(next);
        Typing.chooseMethod(ENGLISH);
        const said = Typing.shown.said;
        Typing.undoAct();
        const text = next.text;
        h.close();
        expect(said).assertEqual('刚才没上屏的：你好');
        expect(text).assertEqual('你好');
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
    it('anOfferGoesAfterEightSecondsAtAKeyATapAndInANumbersField', 0, async () => harnessCase('TypingHarness/anOfferGoesAfterEightSecondsAtAKeyATapAndInANumbersField',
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
        const left = [goes(() => h.clock.advance(8100)), goes(() => Typing.key('a')), goes(() => Typing.noticeTapped()),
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
      Typing.takeOut(false, false);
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
    // @Uat("KB-519")
    it('withNothingSelectedTheWholeFieldIsCopiedOrCut', 0, async () => harnessCase('TypingHarness/withNothingSelectedTheWholeFieldIsCopiedOrCut',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        // the field after a mark typed at once, the pasteboard, and what is said
        const does = async (name: string, field: FakeField, text: string, start: number, end: number = start): Promise<string> => {
          let copied = '';
          let count = 0;
          Typing.board = {
            set: (t: string): void => {
              copied = t;
              count++;
            },
            count: (): number => count
          };
          h.switchField(field);
          field.text = text;
          field.start = start;
          field.end = end;
          ImeEvents.selectionChanged(start, end);
          Typing.shown.said = '';
          Typing.command(name);
          // the app's own of a selection is answered
          if (start !== end) {
            await h.wait(50);
          }
          const said = Typing.shown.said;
          Typing.text('，');
          return `${field.text}|${field.copied}${copied}|${said}`;
        };
        const password = inputMethodEngine.PATTERN_PASSWORD;
        const page = new FakeField();
        page.web = true;
        const untold = new FakeField();
        untold.untold = true;
        const rows = [
          await does('copy', new FakeField(), '今天开会', 1), await does('copy', new FakeField(), '今天开会', 0, 2),
          await does('copy', new FakeField(), '', 0), await does('cut', new FakeField(), '今天开会', 1),
          await does('cut', new FakeField(), '', 0), await does('copy', page, '今天开会', 1), await does('cut', page, '今天开会', 1),
          // neither asked for
          await does('copy', new FakeField(password), 'abcd', 2), await does('cut', new FakeField(password), 'abcd', 2),
          // an app that gives no text is no empty field, and nothing of it goes
          await does('copy', untold, '今天', 2), await does('cut', untold, '今天', 2)];
        h.close();
        expect(rows.join('\n')).assertEqual(['今，天开会|今天开会|已复制', '今天，开会|今天|已复制', '，||没有内容可以复制',
          '，|今天开会|', '，||没有内容可以剪切', '今，天开会|今天开会|已复制', '，|今天开会|', 'ab，cd||', 'ab，cd||',
          '今天，||没有复制上', '今天，||没有剪切，字都还在'].join('\n'));
      }));
    // @Uat("KB-519")
    it('whateverComesAfterACopyOrCutTheTextIsInTheFieldOrOnThePasteboard', 0, async () => harnessCase('TypingHarness/whateverComesAfterACopyOrCutTheTextIsInTheFieldOrOnThePasteboard',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const next: Map<string, (f: FakeField) => void> = new Map([
          ['nothing', (_f: FakeField): void => {}],
          ['key', (_f: FakeField): void => {
            h.tap('q');
          }],
          ['mark', (_f: FakeField): void => {
            Typing.text('，');
          }],
          ['backspace', (_f: FakeField): void => {
            h.tap('backspace');
          }],
          ['paste', (_f: FakeField): void => {
            Typing.command('paste');
          }],
          ['cut', (_f: FakeField): void => {
            Typing.command('cut');
          }],
          ['arrow', (_f: FakeField): void => {
            Typing.command('cursor_left');
          }],
          ['slide', (_f: FakeField): void => {
            h.swipe('space', -1);
          }],
          ['restart', (f: FakeField): void => {
            h.switchField(f);
          }],
          ['another', (_f: FakeField): void => {
            h.switchField(new FakeField());
          }],
          ['hide', (_f: FakeField): void => {
            h.hide();
          }]
        ]);
        const lost: string[] = [];
        let done = 0;
        for (const name of ['copy', 'cut']) {
          for (const app of ['plain', 'web', 'untold', 'deaf', 'never']) {
            for (const refused of [false, true]) {
              for (const then of next.keys()) {
                for (const ms of [0, 50]) {
                  let board = '';
                  let count = 0;
                  // a refusal throws nothing: only the count stays
                  Typing.board = {
                    set: (t: string): void => {
                      if (!refused) {
                        board = t;
                        count++;
                      }
                    },
                    count: (): number => count
                  };
                  const field = new FakeField();
                  field.web = app === 'web';
                  field.untold = app === 'untold';
                  h.switchField(field);
                  Typing.shown.showing = true;
                  Typing.text('今天开会');
                  // deaf: what was typed is told only after; never: not at all
                  if (app !== 'deaf' && app !== 'never') {
                    h.settle();
                  }
                  Typing.command(name);
                  h.clock.advance(ms);
                  (next.get(then) as (f: FakeField) => void)(field);
                  if (app !== 'never') {
                    h.settle();
                  }
                  h.clock.advance(1000);
                  Typing.text('。');
                  h.settle();
                  done++;
                  // ⌫ takes its own character
                  const kept = (s: string): boolean => (then === 'backspace' ? '今天开' : '今天开会').split('').every((c: string) => s.includes(c));
                  if (!kept(field.text) && !kept(board)) {
                    lost.push(`${name} ${app} ${refused} ${then} ${ms}: ${field.text}|${board}`);
                  }
                }
                // 440 in one go hold the main thread past the 6 s the system calls a freeze
                await new Promise<void>((done: () => void) => {
                  setTimeout(done, 20);
                });
              }
            }
          }
        }
        h.close();
        expect(lost.join('\n')).assertEqual('');
        expect(done).assertEqual(440);
      }));
    // @Uat("KB-519")
    it('aCopyAskedForBeforeTheFieldTellsWhatWasTypedTakesItAll', 0, async () => harnessCase('TypingHarness/aCopyAskedForBeforeTheFieldTellsWhatWasTypedTakesItAll',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        let board = '';
        let count = 0;
        Typing.board = {
          set: (t: string): void => {
            board = t;
            count++;
          },
          count: (): number => count
        };
        const seen = (): string => `${field.text}|${board}`;
        // letters half typed go in first, all in the command's own turn
        h.type('ni');
        const typed = h.preedit().length > 0;
        Typing.command('copy');
        const copied = seen();
        h.type('hao');
        Typing.command('cut');
        const cut = seen();
        h.settle();
        // held up, it answers from before what was typed: asked again, its end alone read till then
        field.stale = '';
        Typing.text('今天');
        field.reads.splice(0, field.reads.length);
        Typing.command('cut');
        h.clock.advance(120);
        const waits = `${seen()} ${Math.max(...field.reads) < 1000}`;
        field.stale = undefined;
        h.settle();
        h.clock.advance(60);
        const told = seen();
        h.settle();
        // a selection is the app's own to copy
        Typing.text('明天');
        h.settle();
        field.selectByRangeSync({ start: 0, end: 1 });
        h.settle();
        field.reads.splice(0, field.reads.length);
        Typing.command('copy');
        const selected = field.reads.every((n: number) => n < 1000);
        await h.wait(50);
        h.close();
        expect(typed).assertTrue();
        expect(copied).assertEqual('你|你');
        expect(cut).assertEqual('|你好');
        expect(waits).assertEqual('今天|你好 true');
        expect(told).assertEqual('|今天');
        expect(selected).assertTrue();
      }));
    // @Uat("KB-470")
    it('returnSendsInAKnownChatAndHeldBreaksTheLine', 0, async () => harnessCase('TypingHarness/returnSendsInAKnownChatAndHeldBreaksTheLine',
      async () => {
        const box = (app: string, pattern: number = inputMethodEngine.PATTERN_TEXT, placeholder: string = '',
          enter: number = inputMethodEngine.ENTER_KEY_TYPE_NEWLINE): FakeField => new FakeField(pattern, enter, '', app, false, placeholder);
        const chat = box('com.tencent.wechat');
        const h = await KeyboardHarness.typing(chat, new Map([['enter_sends', true]]));
        // what Return shows, and does: tapped, then as 换行
        const does = (field: FakeField): string => {
          h.switchField(field);
          field.calls.splice(0, field.calls.length);
          h.tap('enter');
          const tapped = field.calls.splice(0, field.calls.length).join();
          Typing.newline();
          h.settle();
          return `${Typing.shown.action}: ${tapped}: ${field.calls.join()}`;
        };
        const send = inputMethodEngine.ENTER_KEY_TYPE_SEND;
        const line = inputMethodEngine.ENTER_KEY_TYPE_NEWLINE;
        const rows = [does(chat), does(box('com.tencent.mqq')), does(box('com.tencent.wechat', inputMethodEngine.PATTERN_TEXT, '这一刻的想法')),
          does(box('com.example.notes')), does(box('com.tencent.wechat', inputMethodEngine.PATTERN_PASSWORD))];
        // what is typed goes in first, and is not sent
        h.switchField(chat);
        chat.calls.splice(0, chat.calls.length);
        h.type('ni');
        h.tap('enter');
        h.settle();
        const typed = chat.calls.filter((c: string) => c.startsWith('insert') || c.startsWith('keyFunction')).join();
        await h.put('enter_sends', false);
        const off = does(box('com.tencent.wechat'));
        h.close();
        const sends = `send: keyFunction ${send}: keyFunction ${line}`;
        const breaks = `enter: keyFunction ${line}: keyFunction ${line}`;
        expect(rows.join('\n')).assertEqual([sends, sends, breaks, breaks, breaks].join('\n'));
        expect(typed).assertEqual('insert ni');
        expect(off).assertEqual(breaks);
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
        Typing.voice.began({ field: '', restarted: (_same: boolean, owns: boolean) => {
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
    // @Uat("LS-73", "LS-61")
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
    // @Uat("KB-371")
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
    // @Uat("KB-371")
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
    // @Uat("KB-371")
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
          for (let left = 40; Typing.shown.code !== ''; left--) {
            if (left === 0) {
              throw new Error(`40 backspaces leave ${Typing.shown.code}`);
            }
            h.tap('backspace');
            // lets the main thread go too, as below
            await h.wait(1);
          }
          await new Promise<void>((done: () => void) => {
            setTimeout(done, 100);
          });
          for (const c of "sz'sh'sz'nn'sz'pz") {
            Typing.key(c);
            await h.wait(1);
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
      expect(said).assertEqual('两边满了，先拿一个下来');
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
    it('theExpandedPageMakesOnlyTheRowsInView', 0, async () => harnessCase('TypingHarness/theExpandedPageMakesOnlyTheRowsInView', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const density = PANEL_ROOM.density;
      afterCase(() => {
        PANEL_ROOM.density = density;
      });
      PANEL_ROOM.density = h.acts.density;
      h.type('yi');
      const measure = (t: string): number => t.length * 60;
      CANDIDATES.scened(present(h.acts.theme, 'theme'), false);
      CANDIDATES.layOut(Typing.shown, false, h.acts.pxWidth, measure);
      GRID.open(0, h.acts.pxWidth, false, measure);
      while (GRID.rows.length < 60) {
        const had = GRID.rows.length;
        GRID.more(measure);
        if (GRID.rows.length === had) {
          break;
        }
      }
      const rows = GRID.rows.length;
      cellsMade = 0;
      await drawOver(h, wrapBuilder<[Object]>(gridAlone), 'page-grid');
      let looks = 0;
      await h.until(() => ++looks > 10, 5000);
      const words = GRID.rows.reduce((n: number, r) => n + r.places.length, 0);
      const opened = cellsMade;
      GRID.list.scrollToIndex(30);
      looks = 0;
      await h.until(() => ++looks > 10, 5000);
      const scrolled = cellsMade - opened;
      h.close();
      const few = rows >= 60 && opened > 0 && opened < words / 2 && scrolled > 0 && scrolled < words / 2;
      // how many, in the failure
      expect(few ? '' : `${rows} rows, ${words} words: ${opened} made, ${scrolled} more scrolled`).assertEqual('');
    }));
    // @Uat("MN-100")
    it('aNoticesButtonIsWholeOnTheScreenAtTheLargestText', 0, async () => harnessCase('TypingHarness/aNoticesButtonIsWholeOnTheScreenAtTheLargestText',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const app = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext();
        const room = [PANEL_ROOM.density, PANEL_ROOM.above, PANEL_ROOM.code];
        afterCase(() => {
          app.setFontSizeScale(1);
          PANEL_ROOM.density = room[0];
          PANEL_ROOM.above = room[1];
          PANEL_ROOM.code = room[2];
        });
        Typing.tell('已删除', () => {
        }, undefined, 60_000);
        const ui = await drawOver(h, wrapBuilder<[Object]>(noticeAlone), 'undo-act');
        PANEL_ROOM.density = ui.vp2px(1);
        PANEL_ROOM.above = ui.vp2px(120);
        PANEL_ROOM.code = 0;
        const wide = ui.px2vp((await window.getLastWindow(ui.getHostContext() as Context)).getWindowProperties().windowRect.width);
        const seen: string[] = [];
        const whole: boolean[] = [];
        for (const scale of [1, 1.75, 3.2]) {
          app.setFontSizeScale(scale);
          for (const said of ['已删除', '导入语音包后才能使用语音输入', '刚才没上屏的：今天下午三点在公司楼下的咖啡馆见面，记得带上电脑和充电器']) {
            Typing.tell(said, () => {
            }, '去导入', 60_000);
            let looks = 0;
            await h.until(() => ++looks > 10, 5000);
            const act = ui.getFrameNodeById('undo-act');
            const words = ui.getFrameNodeById('said');
            const left = act?.getPositionToWindow().x ?? -1;
            const right = left + ui.px2vp(act?.getMeasuredSize().width ?? 0);
            const from = words?.getPositionToWindow().x ?? -1;
            const to = from + ui.px2vp(words?.getMeasuredSize().width ?? 0);
            seen.push(`${scale} ${said.length}: ${Math.round(from)}-${Math.round(to)} ${Math.round(left)}-${Math.round(right)} of ${Math.round(wide)}`);
            whole.push(from >= 15 && to <= left + 1 && right <= wide - 15 && right - left >= 3 * 14 * Math.min(scale, 1.75));
          }
        }
        h.close();
        // where they stood, in the failure
        expect(whole.every((w: boolean) => w) ? '' : seen.join('; ')).assertEqual('');
      }));
    // put away by the arrow, the addresses stay so while their field only changes its Return key; another field's cover the bar
    // @Uat("TB-396")
    it('addressesPutAwayStaySoInTheirField', 0, async () => harnessCase('TypingHarness/addressesPutAwayStaySoInTheirField', async () => {
      const email = (enter: number, app: string): FakeField => new FakeField(inputMethodEngine.PATTERN_EMAIL, enter, '', app);
      const h = await KeyboardHarness.typing(email(inputMethodEngine.ENTER_KEY_TYPE_DONE, 'one.app'), new Map<string, preferences.ValueType>([
        ['toolbar_buttons', 'cursor_move,|,emoji,hide,|,clipboard,+'], ['toolbar_expand_button', false], ['toolbar_even_spacing', true],
        ['pinyin_keyboard', 'QwertyKeys']]));
      ADDRESSES.offer([]);
      const ui = await drawBar(h);
      h.switchField(email(inputMethodEngine.ENTER_KEY_TYPE_DONE, 'two.app'));
      await h.until(() => widthOf(ui, 'address-0') > 0, 5000);
      toggleToolbar();
      await h.until(() => widthOf(ui, 'bar-cursor_move') > 0, 5000);
      toggleToolbar();
      await h.until(() => ui.getFrameNodeById('bar-cursor_move') === null, 5000);
      ImeEvents.attributeChanged(email(inputMethodEngine.ENTER_KEY_TYPE_GO, 'two.app').getEditorAttributeSync());
      // time for the bar to be drawn again
      let looks = 0;
      await h.until(() => ++looks > 6, 5000);
      const same = widthOf(ui, 'address-0');
      h.switchField(email(inputMethodEngine.ENTER_KEY_TYPE_DONE, 'three.app'));
      await h.until(() => widthOf(ui, 'address-0') > 0, 5000);
      ADDRESSES.offer([]);
      h.close();
      expect(same).assertEqual(0);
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
      // asked before the bar is drawn, as the page does
      const bare = [toolbarBare()];
      const sum = fold.sumShown();
      // the menu key's tap, there or taken off
      toggleToolbar();
      const open = fold.open(false);
      const after = fold.sumShown();
      bare.push(toolbarBare());
      toggleToolbar();
      const folded = !fold.open(false) && fold.sumShown() === null;
      bare.push(toolbarBare());
      h.close();
      expect(sum).assertEqual('6');
      expect(open).assertTrue();
      expect(after).assertNull();
      expect(folded).assertTrue();
      expect(`under the sum ${bare[0]}, opened ${bare[1]}, folded ${bare[2]}`).assertEqual('under the sum false, opened true, folded true');
    }));
    // they come and go as the user types, with nothing else told: a toolbar filling the code row makes way for them
    // @Uat("ST-575")
    it('aToolbarThatFillsTheRowFollowsTheAddresses', 0, async () => harnessCase('TypingHarness/aToolbarThatFillsTheRowFollowsTheAddresses', async () => {
      const h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_EMAIL), new Map<string, preferences.ValueType>([
        ['toolbar_expand_button', false], ['toolbar_even_spacing', true], ['pinyin_keyboard', 'QwertyKeys']]));
      ADDRESSES.offer([]);
      const ui = await drawOver(h, wrapBuilder<[Object]>(bareAlone), 'toolbar-bare');
      const offer: AddressOffer = { shown: '@qq.com', text: '@qq.com', deleteBefore: 0, deleteAfter: 0, cursor: 7 };
      ADDRESSES.offer([offer]);
      await h.until(() => widthOf(ui, 'toolbar-covered') > 0, 5000);
      ADDRESSES.offer([]);
      await h.until(() => widthOf(ui, 'toolbar-bare') > 0, 5000);
      h.close();
    }));
    // nothing to open but ⋯'s panel: over what is typed too, not left to come up once that is in
    // @Uat("TB-375")
    it('withNothingToOpenTheToolbarCommandOpensThePanel', 0, async () => harnessCase('TypingHarness/withNothingToOpenTheToolbarCommandOpensThePanel', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const more = TOOLBAR.moreOnly;
      afterCase(() => {
        TOOLBAR.moreOnly = more;
        TOOLBAR.more = false;
        TOOLBAR.moreTitled = false;
      });
      h.type('ni');
      TOOLBAR.moreOnly = true;
      toggleToolbar();
      const open = `${TOOLBAR.more} ${TOOLBAR.moreTitled}`;
      toggleToolbar();
      const shut = TOOLBAR.more;
      h.close();
      expect(open).assertEqual('true true');
      expect(shut).assertFalse();
    }));
    // @Uat("TB-43")
    it('oneHandedIsNotOnTheBarWhileTheKeyboardFloats', 0, async () => harnessCase('TypingHarness/oneHandedIsNotOnTheBarWhileTheKeyboardFloats', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([
        ['toolbar_buttons', 'undo,|,one_handed,hide,|,clipboard,+']]));
      afterCase(() => {
        STYLE.floating = false;
      });
      const docked = await drawBar(h);
      const there = widthOf(docked, 'bar-one_handed') > 0;
      STYLE.floating = true;
      await h.until(() => docked.getFrameNodeById('bar-one_handed') === null, 5000);
      const floats = `${docked.getFrameNodeById('bar-one_handed') === null} ${widthOf(docked, 'bar-hide') > 0}`;
      h.close();
      expect(there).assertTrue();
      expect(floats).assertEqual('true true');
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
    // by real fingers: a cell the panel cuts off can be neither tapped nor held
    // @Uat("TB-487")
    it('everyCellOfMoreIsReachedHoweverLowTheKeys', 0, async () => harnessCase('TypingHarness/everyCellOfMoreIsReachedHoweverLowTheKeys', async () => {
      const keys = BAR_WORKS.filter((k: string) => k !== 'hide' && !BAR_TOGGLES.includes(k));
      const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([
        ['toolbar_buttons', `|,hide,+,${keys.map((k: string) => `+${k}`).join()}`]]));
      const was: [string[], number, boolean, number] = [TOOLBAR.works, TOOLBAR.room, TOOLBAR.menu, TOOLBAR.reserved];
      afterCase(() => {
        TOOLBAR.works = was[0];
        TOOLBAR.room = was[1];
        TOOLBAR.menu = was[2];
        TOOLBAR.reserved = was[3];
        TOOLBAR.pressing = '';
        TOOLBAR.pressingInPanel = false;
      });
      TOOLBAR.room = 360;
      TOOLBAR.menu = true;
      TOOLBAR.reserved = 0;
      const driver = Driver.create();
      const wrong: string[] = [];
      const rows: string[] = [];
      // the keys as high as they come, at their lowest, and on a screen on its side
      for (const high of [244, 160, 189]) {
        for (const cells of [13, 17]) {
          const shown = keys.slice(0, cells - 1).concat('settings');
          TOOLBAR.works = shown.concat('hide');
          const room = new MoreRoom();
          room.high = high;
          await harnessCase(`TypingHarness/more-${high}-${cells}`, async () => {
            const on = await drawOver(h, wrapBuilder<[Object]>(moreAlone), 'more-settings', room);
            let looks = 0;
            await h.until(() => ++looks > 10, 5000);
            const panel = placeOf(on, 'more-panel');
            const middle = (key: string): [number, number] => {
              const b = placeOf(on, `more-${key}`);
              return [Math.round((b[0] + b[2]) / 2), Math.round((b[1] + b[3]) / 2)];
            };
            const inside = (key: string): boolean => middle(key)[1] > panel[1] && middle(key)[1] < panel[3];
            // from the top down, as the panel orders them
            shown.sort((a: string, b: string) => middle(a)[1] - middle(b)[1]);
            const first = placeOf(on, `more-${shown[0]}`);
            rows.push(`${Math.round(on.px2vp(first[3] - first[1]))}`);
            const x = Math.round((panel[0] + panel[2]) / 2);
            let swipes = 0;
            for (const key of shown) {
              while (!inside(key) && swipes < 6) {
                swipes++;
                await driver.swipe(x, Math.round(panel[3] - 20), x, Math.round(panel[1] + 20), 600);
                await driver.delayMs(700);
              }
              if (!inside(key) || TOOLBAR.pressing.length > 0) {
                wrong.push(`${high} ${cells} ${key} ${middle(key)} of ${panel} ${TOOLBAR.pressing}`);
              }
            }
            // held where it came to rest, the last row
            const held = shown.filter((k: string) => k !== 'settings' && inside(k)).pop() ?? '';
            const at = middle(held);
            await driver.longClick(at[0], at[1]);
            await h.until(() => TOOLBAR.pressing.length > 0, 3000);
            if (TOOLBAR.pressing !== held || !TOOLBAR.pressingInPanel) {
              wrong.push(`${high} ${cells} held ${held}: ${TOOLBAR.pressing}`);
            }
            TOOLBAR.pressing = '';
          });
        }
      }
      h.close();
      expect(wrong.join('; ')).assertEqual('');
      // thirteen in four lower rows; else as ever and scrolled
      expect(rows.join(' ')).assertEqual('61 72 72 72 72 72');
    }));
    // @Uat("TB-482")
    it('whatNoFontDrawsIsNoCandidate', 0, async () => harnessCase('TypingHarness/whatNoFontDrawsIsNoCandidate', async () => {
      const kept = FontGapsMemory.it;
      const offered = async (lacking: string | undefined): Promise<boolean> => {
        if (lacking !== undefined) {
          kept.save([['emoji', lacking]]);
        }
        const h = await KeyboardHarness.typing(new FakeField());
        await h.until(() => kept.get('of').length > 0, 30000);
        'xiao'.split('').forEach((k: string) => h.tap(k));
        h.settle();
        const all = Typing.shown.candidates.includes('😄');
        h.close();
        return all;
      };
      const drawn = await offered(undefined);
      const found = kept.get('emoji');
      afterCase(() => kept.save([['emoji', found]]));
      const lacking = await offered('😄');
      expect(`${drawn} ${lacking}`).assertEqual('true false');
    }));
    // as after a restore, for which the app has the keyboard let go of the learning: opening the engine at the field's
    // start holds the main thread, and the first keys may come before the field's cursor, or what it has selected
    // @Uat("PR-149")
    it('keysTypedBeforeTheFieldTellsItsCursorAreKept', 0, async () => harnessCase('TypingHarness/keysTypedBeforeTheFieldTellsItsCursorAreKept', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const rows: string[] = [];
      for (const at of [['', '0', '0'], ['你好', '2', '2'], ['你好', '0', '2']]) {
        ImeEvents.inputStop();
        expect(await storeFree(h.engineDir())).assertTrue();
        const field = new FakeField();
        field.text = at[0];
        field.start = Number(at[1]);
        field.end = Number(at[2]);
        h.field = field;
        ImeEvents.attributeChanged(field.getEditorAttributeSync());
        ImeEvents.inputStart(field);
        ImeEvents.keyboardShow();
        h.settle();
        h.tap('d');
        ImeEvents.selectionChanged(field.start, field.end);
        ImeEvents.selectionChanged(field.start, field.end);
        h.settle();
        h.tap('z');
        h.settle();
        rows.push(h.preedit().replace(/[ |']/g, ''));
        // the user's own move still ends it
        ImeEvents.selectionChanged(1, 1);
        rows.push(h.preedit());
      }
      expect(rows.join()).assertEqual('dz,,dz,,dz,');
    }));
    // 编码行「输入框里」: on the strip over a selection, the text selected still there; else in the field
    // @Uat("PR-149")
    it('theFirstKeyBeforeAFieldTellsItsSelectionIsKeptWithTheCodeInTheField', 0, async () => harnessCase('TypingHarness/theFirstKeyBeforeAFieldTellsItsSelectionIsKeptWithTheCodeInTheField', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map([['code_row_style', 'InField']]));
      const field = new FakeField(undefined, undefined, '', '', true);
      field.text = '你好';
      field.start = 2;
      field.end = 2;
      h.field = field;
      ImeEvents.attributeChanged(field.getEditorAttributeSync());
      ImeEvents.inputStart(field);
      ImeEvents.keyboardShow();
      h.settle();
      h.tap('d');
      // an app that selects as its field is focused has the cursor told before
      ImeEvents.selectionChanged(2, 2);
      field.start = 0;
      ImeEvents.selectionChanged(0, 2);
      h.settle();
      h.tap('z');
      h.settle();
      const rows: string[] = [h.preedit().replace(/[ |']/g, ''), `${field.text}${field.preview}`];
      h.tap('space');
      h.settle();
      rows.push(`${field.text.length > 0 && !field.text.includes('你好')}`);
      h.tap('d');
      h.settle();
      rows.push(field.preview);
      expect(rows.join()).assertEqual('dz,你好,true,d');
    }));
    // a restore asks for the learning each second till it has it
    // @Uat("PR-149")
    it('keysTypedAsTheEngineIsLetGoAreKeptInOrder', 0, async () => harnessCase('TypingHarness/keysTypedAsTheEngineIsLetGoAreKeptInOrder', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const rows: string[] = [];
      const code = (): string => h.preedit().replace(/[ |']/g, '');
      // mid-word it is not let go
      h.tap('n');
      const asked = storeFree(h.engineDir());
      await h.wait(300);
      h.type('i');
      rows.push(code());
      // nor under a finger, whose key is typed at the lift
      h.tap('space');
      h.settle();
      const down = h.press('h');
      await h.wait(900);
      h.lift(down, 'h');
      rows.push(code());
      h.tap('space');
      h.settle();
      // idle: gone, and the next keys have another
      rows.push(`${await asked}`);
      h.type('dz');
      rows.push(code());
      expect(rows.join()).assertEqual('ni,h,true,dz');
    }));
    // the data directory found late: each letter typed itself, and the engine had only those after it
    it('keysTypedBeforeTheEngineFirstOpensAreItsInOrder', 0, async () => harnessCase('TypingHarness/keysTypedBeforeTheEngineFirstOpensAreItsInOrder', async () => {
      const field = new FakeField();
      let before = '';
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('n');
        k.tap('i');
        before = `${Typing.shown.opens}${field.text}`;
      });
      h.type('hao');
      const code = h.preedit().replace(/[ |']/g, '');
      h.tap('space');
      h.settle();
      expect(`${before} ${code} ${field.text}`).assertEqual('0 nihao 你好');
    }));
    it('keysHeldForTheEngineAreNotTypedIntoAPassword', 0, async () => harnessCase('TypingHarness/keysHeldForTheEngineAreNotTypedIntoAPassword', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('n');
        k.tap('i');
        ImeEvents.attributeChanged(new FakeField(inputMethodEngine.PATTERN_PASSWORD).getEditorAttributeSync());
        k.settle();
        k.tap('a');
        ImeEvents.attributeChanged(field.getEditorAttributeSync());
      });
      expect(`${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual('a ');
    }));
    it('keysHeldForTheEngineOutliveTheSameFieldStartedAgainButNotAnotherWindows', 0, async () => harnessCase('TypingHarness/keysHeldForTheEngineOutliveTheSameFieldStartedAgainButNotAnotherWindows', async () => {
      const field = new FakeField();
      const first = new FakeField(undefined, undefined, undefined, undefined, undefined, undefined, 2);
      const h = await KeyboardHarness.typing(first, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('x');
        k.switchField(field);
        k.tap('n');
        k.tap('i');
        k.switchField(field);
      });
      expect(`${first.text}${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual(' ni');
    }));
    it('aBoardAndBackspaceActAtOnceWithNothingHeldElseInTurn', 0, async () => harnessCase('TypingHarness/aBoardAndBackspaceActAtOnceWithNothingHeldElseInTurn', async () => {
      const field = new FakeField();
      field.insertTextSync('ab');
      let before = '';
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('numbers');
        k.settle();
        before = k.acts.board;
        k.tap('back');
        k.tap('backspace');
        k.settle();
        k.type('nix');
        k.tap('backspace');
        k.tap('numbers');
        k.settle();
        before += ` ${k.acts.board} ${field.text} ${Typing.shown.opens}`;
      });
      expect(`${before} ${h.acts.board} ${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual('Number Text a 0 Number a ni');
    }));
    it('aPanelsPickComesBehindTheKeysHeld', 0, async () => harnessCase('TypingHarness/aPanelsPickComesBehindTheKeysHeld', async () => {
      const field = new FakeField();
      let before = '';
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.type('ni');
        EMOJI_PANEL.pick('😀');
        before = field.text;
      });
      expect(`${before} ${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual(' 你😀 ');
    }));
    it('aKeyboardHiddenDropsTheKeysHeld', 0, async () => harnessCase('TypingHarness/aKeyboardHiddenDropsTheKeysHeld', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.type('ni');
        k.acts.commandInTurn('hide_keyboard');
      });
      expect(`${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual(' ');
    }));
    it('aShiftHeldOverAKeyHeldIsWhatItWouldBeAfterIt', 0, async () => harnessCase('TypingHarness/aShiftHeldOverAKeyHeldIsWhatItWouldBeAfterIt', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('n');
        // long enough for a long press, within HOLD_MS
        k.hold('shift', 400);
      });
      // 分词 stands in ⇧'s place in a word
      expect(`${h.preedit().replace(/[ |]/g, '')} ${h.acts.shift}`).assertEqual("n' none");
    }));
    it('theFieldStartedAgainIsToldFromAnother', 0, async () => harnessCase('TypingHarness/theFieldStartedAgainIsToldFromAnother', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const rows: boolean[] = [Typing.sameField()];
      h.hide();
      h.switchField(field);
      rows.push(Typing.sameField());
      h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL));
      rows.push(Typing.sameField());
      h.switchField(field);
      rows.push(Typing.sameField());
      expect(rows.join()).assertEqual('false,true,false,false');
    }));
    // @Uat("WD-138")
    it('keysTypedAsAWordListIsToBeImportedAreKeptAndItComesAfter', 0, async () => harnessCase('TypingHarness/keysTypedAsAWordListIsToBeImportedAreKeptAndItComesAfter', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map(), new Map([['picked.txt', '你浩萌\tni hao meng\n']]));
      const files = h.store().mailFiles;
      const picked = fileIo.openSync(files.path('picked.txt'));
      const found = await prepareImport(picked.fd, 'picked.txt', files.path(importFile(5)));
      fileIo.closeSync(picked);
      const ask: ImportAsk = { id: 5, name: 'picked.txt', words: found.words };
      await h.put(IMPORT_ASKED, JSON.stringify(ask));
      const first = new FakeField();
      h.switchField(first);
      // its mark is on the way to the disk
      h.tap('n');
      await h.wait(50);
      h.type('ihao');
      const typed = h.preedit().replace(/[ |']/g, '');
      const waits = importsToDo(h.store().read()).length;
      h.tap('space');
      h.settle();
      await h.until(() => importsToDo(h.store().read()).length === 0, 10000);
      h.type('nihaomeng');
      expect(`${typed} ${waits} ${first.text} ${Typing.shown.candidates.includes('你浩萌')}`).assertEqual('nihao 1 你好 true');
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
      // "…" is one of the characters measured
      expect([99, 40, 39, 30, 20, 10, 5].map((room: number) => startThatFits('a𠮷b', room, width)).join()).assertEqual('0,0,1,1,3,4,4');
      measures = 0;
      expect(startThatFits('a'.repeat(200), 333, width)).assertEqual(168);
      expect(measures <= 8).assertTrue();
    }));
  });
}
