// A talk's end as Voice.ets does it where the talk itself does not answer: on the engine, the field and 悬浮语音键盘 as they
// run, the talk's thread and the microphone stood in for.
import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { FakeTalk, turn } from './FakeTalk';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { VOICE_BOARD_ON } from '../../../main/ets/common/StyleSettings';
import { Typing } from '../../../main/ets/ime/Typing';
import { BoardTalk, BoardVoice, VOICE, VOICE_SHOWN } from '../../../main/ets/ime/Voice';
import { VOICE_BOARD } from '../../../main/ets/ime/VoiceBoard';

// just past the 15 s of looks: what is said then stays a second
const GIVEN_UP_MS = 15100;
const LONG_MS = 20000;

// 悬浮语音键盘's voice, its talk the case's
class StoodIn implements BoardVoice {
  ready: boolean = true;
  private readonly talk: FakeTalk;

  constructor(talk: FakeTalk) {
    this.talk = talk;
  }

  boardOpens(): boolean {
    return true;
  }

  beginPressed(board: BoardTalk): boolean {
    VOICE.began(this.talk, 0, board);
    return true;
  }

  boardDoes(act: number): void {
    VOICE.boardDoes(act);
  }
}

async function field(): Promise<KeyboardHarness> {
  const h = await KeyboardHarness.typing(new FakeField());
  // a hidden keyboard says nothing
  Typing.shown.showing = true;
  afterCase(() => {
    Typing.shown.showing = false;
  });
  return h;
}

// tapped, [heard] in the preview, tapped to end: its thread hangs from there
function stoppedTalk(heard: string): FakeTalk {
  const talk = new FakeTalk();
  VOICE.began(talk, 0);
  if (heard.length > 0) {
    talk.says([turn('show', heard), turn('compose', '', heard)]);
  }
  VOICE.tap();
  return talk;
}

export default function voiceHarnessTest() {
  describe('VoiceHarness', () => {
    // @Uat("VO-161")
    it('aHungTalkIsGivenUpWithWhatShowsTypedAndSaidSo', 0, async () => harnessCase('VoiceHarness/aHungTalkIsGivenUpWithWhatShowsTypedAndSaidSo', async () => {
      const h = await field();
      const talk = stoppedTalk('今天天气');
      h.clock.advance(10000);
      expect(`${talk.on} ${Typing.shown.said}`).assertEqual('true ');
      h.clock.advance(GIVEN_UP_MS - 10000);
      h.settle();
      expect(`${talk.on} ${VOICE_SHOWN.on} ${h.field?.text} ${Typing.shown.said}`).assertEqual('false false 今天天气 最后几个字可能没识别完');
    }));
    // @Uat("VO-161")
    it('aTalkHungWithNothingHeardSaysRecognizingFailed', 0, async () => harnessCase('VoiceHarness/aTalkHungWithNothingHeardSaysRecognizingFailed', async () => {
      const h = await field();
      const talk = stoppedTalk('');
      h.clock.advance(GIVEN_UP_MS);
      expect(`${talk.on} ${h.field?.text} ${Typing.shown.said}`).assertEqual('false  语音识别出错');
    }));
    // @Uat("VO-12")
    it('whatWasHeardBeforeAnotherFieldGoesIntoTheFirst', 0, async () => harnessCase('VoiceHarness/whatWasHeardBeforeAnotherFieldGoesIntoTheFirst', async () => {
      const h = await field();
      const first = h.field;
      const talk = new FakeTalk();
      VOICE.began(talk, 1);
      talk.says([turn('show', '你好'), turn('compose', '', '你好')]);
      ImeEvents.inputStop();
      const other = new FakeField();
      h.switchField(other);
      talk.says([turn('commit', '你好吗'), turn('end', '')]);
      h.settle();
      expect(`${first?.text}|${other.text}|${other.preview}`).assertEqual('你好||');
    }));
    // @Uat("VO-16")
    it('heldAgainWithNothingHeardStillSaidItListensAsEver', 0, async () => harnessCase('VoiceHarness/heldAgainWithNothingHeardStillSaidItListensAsEver', async () => {
      const h = await field();
      const nothing = new FakeTalk();
      VOICE.began(nothing, 1);
      nothing.says([turn('end', '没有听清')]);
      expect(`${VOICE_SHOWN.on} ${Typing.shown.said}`).assertEqual('false 没有听清');
      const talk = new FakeTalk();
      VOICE.began(talk, 1);
      expect(`${VOICE_SHOWN.on} ${VOICE_SHOWN.status}`).assertEqual('true 松开 上屏 · 上滑 取消');
      // the notice's own end is none of the talk's
      h.clock.advance(4000);
      expect(`${VOICE_SHOWN.on} ${Typing.shown.said}`).assertEqual('true ');
      talk.says([turn('commit', '你好'), turn('end', '')]);
      h.settle();
      expect(`${VOICE_SHOWN.on} ${h.field?.text}`).assertEqual('false 你好');
    }));
    // @Uat("VO-161")
    it('aTalkFarBehindIsNotGivenUp', 0, async () => harnessCase('VoiceHarness/aTalkFarBehindIsNotGivenUp', async () => {
      const h = await field();
      const talk = stoppedTalk('今天天气');
      talk.runs = true;
      h.clock.advance(3 * LONG_MS);
      expect(talk.on).assertTrue();
      talk.says([turn('commit', '今天天气很好'), turn('end', '')]);
      h.settle();
      expect(`${h.field?.text} ${Typing.shown.said}`).assertEqual('今天天气很好 ');
    }));
    // @Uat("VO-161")
    it('theBoardsKeyWaitingForAHungTalkIsStillDone', 0, async () => harnessCase('VoiceHarness/theBoardsKeyWaitingForAHungTalkIsStillDone', async () => {
      const h = await field();
      const talk = new FakeTalk();
      afterCase(() => {
        Typing.putStyle(VOICE_BOARD_ON, false);
        VOICE_BOARD.inputStarted();
        VOICE_BOARD.page = undefined;
        VOICE_BOARD.voice = VOICE;
      });
      VOICE_BOARD.voice = new StoodIn(talk);
      VOICE_BOARD.page = {
        command: () => {},
        types: (text: string) => {
          Typing.text(text);
        },
        row: () => {}
      };
      h.acts.command('voice_board');
      h.settle();
      VOICE_BOARD.told('down');
      h.clock.advance(400);
      talk.says([turn('show', '今天天气'), turn('compose', '', '今天天气')]);
      VOICE_BOARD.told('up');
      VOICE_BOARD.key(VOICE_BOARD.slots.indexOf('t？'));
      h.clock.advance(LONG_MS);
      h.settle();
      expect(`${talk.on} ${VOICE_BOARD.state} ${h.field?.text}`).assertEqual('false idle 今天天气？');
    }));
    it('aTalkThatFailedByItselfEndsNothingOfTheNext', 0, async () => harnessCase('VoiceHarness/aTalkThatFailedByItselfEndsNothingOfTheNext', async () => {
      const h = await field();
      const failed = new FakeTalk();
      VOICE.began(failed, 0);
      failed.says([turn('end', '语音识别出错')]);
      const next = new FakeTalk();
      VOICE.began(next, 0);
      h.clock.advance(LONG_MS);
      expect(next.on).assertTrue();
      next.says([turn('end', '')]);
    }));
  });
}
