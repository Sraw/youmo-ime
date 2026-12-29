// 悬浮语音键盘 on the keys, the engine and the field as they run: its key's finger, the keys beside a talk, 撤销, its slots,
// where it does not come and where it is kept. The microphone and the recognizer are stood in for.
import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { SceneLayout, voiceBoardWith } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { VOICE_BOARD_SLOTS, VOICE_BOARD_UNDO } from '../../../main/ets/common/Settings';
import { styleKey, VOICE_BOARD_ON, voiceSpotKeys } from '../../../main/ets/common/StyleSettings';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { Typing } from '../../../main/ets/ime/Typing';
import { BoardTalk, BoardVoice, VOICE } from '../../../main/ets/ime/Voice';
import { Env } from '../../../main/ets/ime/KeyboardActs';
import { ENTER, KEYBOARD, VOICE_BOARD } from '../../../main/ets/ime/VoiceBoard';
import { ROW_KEYS, talkKey } from '../../../main/ets/ime/VoiceBoardView';

const GOES_ON = 2;
const FINISH = 5;
const TYPE_SHOWN = 6;
const STOP = 7;
const DROP = 9;

class FakeVoice implements BoardVoice {
  ready: boolean = true;
  opens: boolean = true;
  talk: BoardTalk | undefined = undefined;
  readonly acts: number[] = [];

  boardOpens(): boolean {
    return this.opens;
  }

  beginPressed(board: BoardTalk): boolean {
    this.talk = board;
    return true;
  }

  boardDoes(act: number): void {
    this.acts.push(act);
  }

  // a talk's text in the field, and the talk over
  says(text: string): void {
    this.talk?.lands();
    Typing.text(text);
    this.talk?.wrote(text);
    this.talk?.over('');
  }
}

async function board(field: FakeField, voice: FakeVoice, settings: Map<string, string | boolean> = new Map()): Promise<KeyboardHarness> {
  afterCase(() => {
    Typing.shown.showing = false;
    Typing.putStyle(VOICE_BOARD_ON, false);
    VOICE_BOARD.inputStarted();
    VOICE_BOARD.page = undefined;
    // a talk a case left going
    VOICE_BOARD.over('-');
    VOICE_BOARD.voice = VOICE;
  });
  VOICE_BOARD.voice = voice;
  const h = await KeyboardHarness.typing(field, settings);
  // a hidden keyboard says nothing
  Typing.shown.showing = true;
  VOICE_BOARD.page = {
    command: (name: string) => h.acts.command(name),
    types: (text: string) => {
      Typing.text(text);
    },
    row: (key: number) => {
      const k = h.key(key === ENTER ? 'enter' : 'space');
      h.acts.act(k, k.actions.get('send') ?? '');
    }
  };
  h.acts.command('voice_board');
  h.settle();
  return h;
}

function held(h: KeyboardHarness, ms: number): void {
  VOICE_BOARD.told('down');
  h.clock.advance(ms);
}

export default function voiceBoardHarnessTest() {
  describe('VoiceBoardHarness', () => {
    // @Uat("VO-122")
    it('heldItTalksAndLiftedItsTextIsTyped', 0, async () => harnessCase('VoiceBoardHarness/heldItTalksAndLiftedItsTextIsTyped', async () => {
      const field = new FakeField();
      const voice = new FakeVoice();
      const h = await board(field, voice);
      expect(`${VOICE_BOARD.shown} ${STYLE.small !== undefined}`).assertEqual('true true');
      held(h, 400);
      expect(VOICE_BOARD.state).assertEqual('held');
      VOICE_BOARD.told('up');
      expect(`${voice.acts.join()} ${VOICE_BOARD.state}`).assertEqual(`${FINISH} ending`);
      voice.says('你好');
      expect(`${field.text} ${VOICE_BOARD.state}`).assertEqual('你好 idle');
    }));
    // @Uat("VO-123")
    it('aPasswordAndANumberKeepTheOrdinaryKeyboard', 0, async () => harnessCase('VoiceBoardHarness/aPasswordAndANumberKeepTheOrdinaryKeyboard', async () => {
      const h = await board(new FakeField(), new FakeVoice());
      for (const pattern of [inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_NUMBER]) {
        h.switchField(new FakeField(pattern));
        expect(`${VOICE_BOARD.shown} ${STYLE.small !== undefined}`).assertEqual('false false');
        Typing.shown.said = '';
        VOICE_BOARD.open();
        expect(VOICE_BOARD.shown).assertFalse();
        expect(Typing.shown.said).assertEqual('密码框和数字框里不用悬浮语音键盘');
        h.switchField(new FakeField());
        expect(VOICE_BOARD.shown).assertTrue();
      }
    }));
    // @Uat("VO-126")
    it('slidUpItIsDroppedAndSlidBackItIsNot', 0, async () => harnessCase('VoiceBoardHarness/slidUpItIsDroppedAndSlidBackItIsNot', async () => {
      const voice = new FakeVoice();
      const h = await board(new FakeField(), voice);
      held(h, 400);
      VOICE_BOARD.told('moved', -100);
      expect(`${VOICE_BOARD.state} ${VOICE_BOARD.lines().join()}`).assertEqual('cancel 松开手指，取消');
      VOICE_BOARD.told('moved', 0);
      expect(VOICE_BOARD.state).assertEqual('held');
      VOICE_BOARD.told('moved', -100);
      VOICE_BOARD.told('up');
      expect(voice.acts[voice.acts.length - 1]).assertEqual(DROP);
    }));
    // @Uat("VO-127")
    it('tappedItTalksOnTillTappedAgain', 0, async () => harnessCase('VoiceBoardHarness/tappedItTalksOnTillTappedAgain', async () => {
      const voice = new FakeVoice();
      const h = await board(new FakeField(), voice);
      held(h, 80);
      VOICE_BOARD.told('up');
      h.clock.advance(3000);
      expect(`${voice.acts.join()} ${VOICE_BOARD.state}`).assertEqual(`${GOES_ON} tapped`);
      held(h, 80);
      VOICE_BOARD.told('up');
      expect(voice.acts.join()).assertEqual(`${GOES_ON},${TYPE_SHOWN}`);
    }));
    // @Uat("VO-128")
    it('aMarkAfterATalkTakesItsOwnMarksPlace', 0, async () => harnessCase('VoiceBoardHarness/aMarkAfterATalkTakesItsOwnMarksPlace', async () => {
      const field = new FakeField();
      const voice = new FakeVoice();
      const h = await board(field, voice);
      held(h, 400);
      VOICE_BOARD.told('up');
      // pressed while the last words are recognized, it waits for them
      VOICE_BOARD.key(VOICE_BOARD.slots.indexOf('t？'));
      expect(field.text).assertEqual('');
      voice.says('明天见。');
      h.settle();
      expect(field.text).assertEqual('明天见？');
      VOICE_BOARD.key(VOICE_BOARD.slots.indexOf('t？'));
      expect(field.text).assertEqual('明天见？？');
    }));
    // @Uat("VO-129")
    it('undoTakesBackWhatWasSaidAlone', 0, async () => harnessCase('VoiceBoardHarness/undoTakesBackWhatWasSaidAlone', async () => {
      const field = new FakeField();
      const voice = new FakeVoice();
      const h = await board(field, voice);
      Typing.text('前面');
      h.settle();
      held(h, 400);
      VOICE_BOARD.told('up');
      voice.says('说错了');
      h.settle();
      expect(`${field.text} ${Typing.shown.said}`).assertEqual('前面说错了 打出了 3 个字');
      Typing.undoAct();
      expect(field.text).assertEqual('前面');
    }));
    // @Uat("VO-129")
    it('undoIsNotOfferedWithItsSwitchOff', 0, async () => harnessCase('VoiceBoardHarness/undoIsNotOfferedWithItsSwitchOff', async () => {
      const voice = new FakeVoice();
      const h = await board(new FakeField(), voice, new Map<string, string | boolean>([[VOICE_BOARD_UNDO, false]]));
      held(h, 400);
      VOICE_BOARD.told('up');
      voice.says('说完了');
      expect(Typing.shown.said).assertEqual('');
    }));
    // @Uat("VO-130")
    it('aSlotTypesItsTextAndRunsItsCommand', 0, async () => harnessCase('VoiceBoardHarness/aSlotTypesItsTextAndRunsItsCommand', async () => {
      const field = new FakeField();
      const slots = voiceBoardWith(voiceBoardWith('', 0, 't收到'), 1, 'cnewline');
      await board(field, new FakeVoice(), new Map<string, string | boolean>([[VOICE_BOARD_SLOTS, slots]]));
      VOICE_BOARD.key(0);
      VOICE_BOARD.key(1);
      expect(field.text).assertEqual('收到\n');
    }));
    // @Uat("VO-131")
    it('aPanelIsTheOrdinaryKeyboardsAndTheBoardComesBack', 0, async () => harnessCase('VoiceBoardHarness/aPanelIsTheOrdinaryKeyboardsAndTheBoardComesBack', async () => {
      await board(new FakeField(), new FakeVoice());
      VOICE_BOARD.panelChanged(true);
      expect(`${VOICE_BOARD.shown} ${VOICE_BOARD.waits()}`).assertEqual('false true');
      VOICE_BOARD.panelChanged(false);
      expect(`${VOICE_BOARD.shown} ${VOICE_BOARD.waits()}`).assertEqual('true false');
    }));
    // @Uat("VO-133")
    it('itsKeyboardKeyGoesBackForGood', 0, async () => harnessCase('VoiceBoardHarness/itsKeyboardKeyGoesBackForGood', async () => {
      const h = await board(new FakeField(), new FakeVoice());
      VOICE_BOARD.key(KEYBOARD);
      expect(VOICE_BOARD.shown).assertFalse();
      h.switchField(new FakeField());
      expect(VOICE_BOARD.shown).assertFalse();
    }));
    // @Uat("VO-135")
    it('leftWhereALiftCancelsItIsDroppedElseNot', 0, async () => harnessCase('VoiceBoardHarness/leftWhereALiftCancelsItIsDroppedElseNot', async () => {
      const voice = new FakeVoice();
      const h = await board(new FakeField(), voice);
      held(h, 400);
      expect(voice.talk?.drops()).assertEqual(false);
      voice.talk?.over('');
      held(h, 400);
      VOICE_BOARD.told('moved', -100);
      expect(voice.talk?.drops()).assertEqual(true);
      voice.talk?.over('');
      held(h, 400);
      voice.talk?.interrupted();
      expect(voice.acts[voice.acts.length - 1]).assertEqual(STOP);
    }));
    // @Uat("VO-124")
    it('itsPlaceIsItsOwnSizeAlone', 0, async () => harnessCase('VoiceBoardHarness/itsPlaceIsItsOwnSizeAlone', async () => {
      await board(new FakeField(), new FakeVoice());
      const size = STYLE.small?.sizeVp(393) ?? [];
      expect(size[0] < 393 && size[1] < 120).assertTrue();
      expect(STYLE.stripAt(true) || STYLE.stripAt(false)).assertFalse();
    }));
    // 分体 of the ordinary keyboard would pad it to the screen's halves
    // @Uat("VO-133")
    it('itDoesNotSplitWithTheKeyboardUnderIt', 0, async () => harnessCase('VoiceBoardHarness/itDoesNotSplitWithTheKeyboardUnderIt', async () => {
      const wide = STYLE.wide;
      const h = await board(new FakeField(), new FakeVoice());
      const placed = (): boolean => {
        const window = h.acts.splitWindow(false, false, false);
        STYLE.placeSplit(window, h.acts.lettersShown(), h.acts.narrowShown(window), h.acts.styleBoard());
        return STYLE.splits;
      };
      const said: boolean[] = [];
      try {
        STYLE.wide = 851;
        [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), 'SPLIT'));
        said.push(placed());
        VOICE_BOARD.told('key', 0, KEYBOARD);
        said.push(placed());
      } finally {
        [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), 'NORMAL'));
        STYLE.wide = wide;
        placed();
      }
      expect(said.join(' ')).assertEqual('false true');
    }));
    // @Uat("VO-125")
    it('withNothingToTalkWithItIsNotOpened', 0, async () => harnessCase('VoiceBoardHarness/withNothingToTalkWithItIsNotOpened', async () => {
      const voice = new FakeVoice();
      voice.opens = false;
      await board(new FakeField(), voice);
      expect(`${VOICE_BOARD.shown} ${Typing.styleSettings().flag(VOICE_BOARD_ON)}`).assertEqual('false false');
    }));
    // @Uat("VO-134")
    it('putAwayItComesBackInTheNextField', 0, async () => harnessCase('VoiceBoardHarness/putAwayItComesBackInTheNextField', async () => {
      const h = await board(new FakeField(), new FakeVoice());
      h.hide();
      h.switchField(new FakeField());
      expect(VOICE_BOARD.shown).assertTrue();
    }));
    // @Uat("VO-137")
    it('returnGoesInAfterTheTalkInASearchBoxAndATerminal', 0, async () => harnessCase('VoiceBoardHarness/returnGoesInAfterTheTalkInASearchBoxAndATerminal', async () => {
      const search = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH);
      const terminal = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_NEWLINE, '', 'je.jia.termony');
      const voice = new FakeVoice();
      const h = await board(new FakeField(), voice);
      for (const field of [search, terminal]) {
        h.switchField(field);
        expect(VOICE_BOARD.shown).assertTrue();
        held(h, 400);
        VOICE_BOARD.told('up');
        VOICE_BOARD.key(ENTER);
        expect(field.calls.join()).assertEqual('');
        voice.says('你好');
        h.settle();
      }
      expect(`${search.text} ${search.calls.join()}`).assertEqual(`你好 insert 你好,keyFunction ${inputMethodEngine.ENTER_KEY_TYPE_SEARCH}`);
      expect(`${terminal.text} ${terminal.calls.join()}`).assertEqual(`你好 insert 你好,keyFunction ${inputMethodEngine.ENTER_KEY_TYPE_NEWLINE}`);
    }));
    // @Uat("VO-138")
    it('overASelectionUndoPutsTheSelectedTextBack', 0, async () => harnessCase('VoiceBoardHarness/overASelectionUndoPutsTheSelectedTextBack', async () => {
      const field = new FakeField();
      const voice = new FakeVoice();
      const h = await board(field, voice);
      Typing.text('明天开会');
      field.selectByRangeSync({ start: 0, end: 2 });
      h.settle();
      held(h, 400);
      VOICE_BOARD.told('up');
      voice.says('后天');
      h.settle();
      expect(field.text).assertEqual('后天开会');
      Typing.undoAct();
      expect(field.text).assertEqual('明天开会');
    }));
    // @Uat("VO-138")
    it('aSelectionGoneBeforeItsWordsLandIsNotPutBack', 0, async () => harnessCase('VoiceBoardHarness/aSelectionGoneBeforeItsWordsLandIsNotPutBack', async () => {
      const field = new FakeField();
      const voice = new FakeVoice();
      const h = await board(field, voice);
      Typing.text('明天开会');
      field.selectByRangeSync({ start: 0, end: 2 });
      h.settle();
      held(h, 400);
      field.selectByRangeSync({ start: 4, end: 4 });
      h.settle();
      VOICE_BOARD.told('up');
      voice.says('好');
      h.settle();
      expect(field.text).assertEqual('明天开会好');
      Typing.undoAct();
      expect(field.text).assertEqual('明天开会');
    }));
    // @Uat("VO-139")
    it('aScreenReaderStartsEndsAndMovesIt', 0, async () => harnessCase('VoiceBoardHarness/aScreenReaderStartsEndsAndMovesIt', async () => {
      const voice = new FakeVoice();
      await board(new FakeField(), voice);
      VOICE_BOARD.told('tapped');
      expect(VOICE_BOARD.state).assertEqual('tapped');
      VOICE_BOARD.told('tapped');
      expect(`${voice.acts.join()} ${VOICE_BOARD.state}`).assertEqual(`${GOES_ON},${TYPE_SHOWN} ending`);
      voice.talk?.over('');
      VOICE_BOARD.keep(STYLE.landscape(), { x: 0.5, y: 0.5 });
      VOICE_BOARD.step(0, 0);
      expect(Typing.styleSettings().number(voiceSpotKeys(STYLE.landscape())[1])).assertEqual(-1);
    }));
    // @Uat("VO-132")
    it('itsKeysAreDrawn', 0, async () => harnessCase('VoiceBoardHarness/itsKeysAreDrawn', async () => {
      const h = await board(new FakeField(), new FakeVoice());
      const ids = [ROW_KEYS, talkKey('letter'), talkKey('enter')].map((xml: string) => {
        const scene = h.acts.areaScene('voice-board-row', new SceneLayout(xml, {}), () => new Env(900, 150, 3, false, 'none', '', false, undefined));
        return (scene?.keys ?? []).map((k) => k.id).join();
      });
      expect(ids.join(' ')).assertEqual('space,backspace,enter talk talk');
    }));
    it('itsPlaceIsKeptApartFromTheFloatingKeyboards', 0, async () => harnessCase('VoiceBoardHarness/itsPlaceIsKeptApartFromTheFloatingKeyboards', async () => {
      await board(new FakeField(), new FakeVoice());
      VOICE_BOARD.keep(false, { x: 0.2, y: 0.3 });
      const at = voiceSpotKeys(false).map((k: string) => Typing.styleSettings().number(k));
      expect(at.join()).assertEqual('0.2,0.3');
      expect(VOICE_BOARD.spot(false, [100, 50], [1000, 2000], 0, 1).y).assertEqual(0.3);
      expect(Typing.styleSettings().number('floating_portrait_x')).assertEqual(-1);
    }));
  });
}
