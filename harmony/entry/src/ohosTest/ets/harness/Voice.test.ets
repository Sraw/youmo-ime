// A talk's end as Voice.ets does it where the talk itself does not answer: on the engine, the field and 悬浮语音键盘 as they
// run, the talk's thread and the microphone stood in for.
import { describe, expect, it } from '@ohos/hypium';
import { FakeField } from './FakeField';
import { FakeTalk, turn } from './FakeTalk';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';
import { inputMethodEngine } from '@kit.IMEKit';
import { VoiceTurn } from 'libyoumo_ohos.so';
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

// tapped, [heard] in the layer, [shows] of it in the preview
function talking(heard: string, shows: string): FakeTalk {
  const talk = new FakeTalk();
  VOICE.began(talk, 0);
  talk.says(shows.length > 0 ? [turn('show', heard), turn('compose', '', shows)] : [turn('show', heard)]);
  return talk;
}

// 悬浮语音键盘 up, its next talk [talk]
function onBoard(h: KeyboardHarness, talk: FakeTalk): void {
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
    // @Uat("VO-31", "VO-161")
    it('aTalkHungWhileItListensIsStoppedByTheQuietAndGivenUp', 0, async () => harnessCase('VoiceHarness/aTalkHungWhileItListensIsStoppedByTheQuietAndGivenUp', async () => {
      const h = await field();
      const talk = new FakeTalk();
      VOICE.began(talk, 0);
      h.clock.advance(30000);
      talk.says([turn('show', '今天天气'), turn('compose', '', '今天天气')]);
      h.clock.advance(59900);
      expect(`${talk.on} ${talk.told.join()}`).assertEqual('true ');
      h.clock.advance(200);
      expect(`${talk.on} ${talk.told.join()} ${Typing.shown.said}`).assertEqual('true quiet ');
      h.clock.advance(GIVEN_UP_MS);
      h.settle();
      expect(`${talk.on} ${VOICE_SHOWN.on} ${h.field?.text} ${Typing.shown.said}`).assertEqual('false false 今天天气 最后几个字可能没识别完');
      expect(talk.told.join()).assertEqual('quiet');
    }));
    // @Uat("VO-31")
    it('theQuietEndsATappedTalkAloneAndOnce', 0, async () => harnessCase('VoiceHarness/theQuietEndsATappedTalkAloneAndOnce', async () => {
      const h = await field();
      // it answers: ended by its own words, no second stop
      const tapped = new FakeTalk();
      tapped.runs = true;
      VOICE.began(tapped, 0);
      h.clock.advance(60100);
      tapped.says([turn('stopMic', '')]);
      tapped.says([turn('commit', '你好'), turn('end', '')]);
      h.clock.advance(2 * LONG_MS);
      h.settle();
      const seen = [`${tapped.told.join()} ${h.field?.text} ${Typing.shown.said}`];
      // held: the finger's; stopped before the minute is over: no more to stop
      const held = new FakeTalk();
      held.runs = true;
      VOICE.began(held, 1);
      h.clock.advance(4 * LONG_MS);
      seen.push(held.told.join());
      VOICE.lift(true);
      held.says([turn('end', '')]);
      const stopped = new FakeTalk();
      stopped.runs = true;
      VOICE.began(stopped, 0);
      h.clock.advance(59000);
      VOICE.tap();
      h.clock.advance(LONG_MS);
      seen.push(stopped.told.join());
      stopped.says([turn('end', '')]);
      expect(seen.join('|')).assertEqual('quiet 你好 ||mic');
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
      onBoard(h, talk);
      VOICE_BOARD.told('down');
      h.clock.advance(400);
      talk.says([turn('show', '今天天气'), turn('compose', '', '今天天气')]);
      VOICE_BOARD.told('up');
      VOICE_BOARD.key(VOICE_BOARD.slots.indexOf('t？'));
      h.clock.advance(LONG_MS);
      h.settle();
      expect(`${talk.on} ${VOICE_BOARD.state} ${h.field?.text}`).assertEqual('false idle 今天天气？');
    }));
    // @Uat("VO-31", "VO-127")
    it('theBoardsTappedTalkIsStoppedByTheQuietToo', 0, async () => harnessCase('VoiceHarness/theBoardsTappedTalkIsStoppedByTheQuietToo', async () => {
      const h = await field();
      const held = new FakeTalk();
      onBoard(h, held);
      VOICE_BOARD.told('down');
      h.clock.advance(4 * LONG_MS);
      const seen = [`${held.told.join()} ${VOICE_BOARD.state}`];
      VOICE_BOARD.told('up');
      held.says([turn('end', '')]);
      const talk = new FakeTalk();
      VOICE_BOARD.voice = new StoodIn(talk);
      VOICE_BOARD.told('down');
      h.clock.advance(50);
      VOICE_BOARD.told('up');
      h.clock.advance(59000);
      seen.push(`${talk.told.join()} ${VOICE_BOARD.state}`);
      h.clock.advance(1100);
      seen.push(`${talk.told.join()} ${VOICE_BOARD.state}`);
      h.clock.advance(GIVEN_UP_MS);
      seen.push(`${talk.told.join()} ${VOICE_BOARD.state} ${talk.on}`);
      expect(seen.join('|')).assertEqual(' held| tapped|quiet ending|quiet idle false');
    }));
    // each row: the talk's turns, the preview it had in the field, what is in the first field and what is said at the next
    // @Uat("VO-12")
    it('aTalkWhoseFieldEndedIsKeptThereOrOfferedAtTheNext', 0, async () => harnessCase('VoiceHarness/aTalkWhoseFieldEndedIsKeptThereOrOfferedAtTheNext', async () => {
      const left = async (shows: string, leaves: VoiceTurn[], gone: boolean = false, heard: string = '你好'): Promise<string> => {
        const h = await field();
        const first = present(h.field, 'the field');
        const talk = talking(heard, shows);
        talk.leaves = leaves;
        if (gone) {
          first.letGo();
        }
        ImeEvents.inputStop();
        const early = Typing.shown.said;
        const other = new FakeField();
        h.switchField(other);
        const row = `${first.text}|${other.text}${early}|${Typing.shown.said}|${talk.told.join()}|${talk.on || VOICE_SHOWN.on}`;
        // for the next talk
        talk.on = false;
        h.close();
        return row;
      };
      const all = [turn('commit', '你好吗'), turn('end', '')];
      const rows = [
        await left('你好', all),
        // its thread too busy to answer: the preview stands for it
        await left('你好', []),
        // the field gone first, the preview left in it as text, or none in it
        await left('你好', all, true),
        // the talk took it off just before: it is the field's text all the same
        await left('你好', [turn('compose', '', '')].concat(all), true),
        await left('', all, true),
        // heard in the layer alone, the end with nothing typed
        await left('', [turn('end', '')]),
        // let go of where a lift would cancel
        await left('你好', [turn('dropped', '')]),
        // why it ended is not told over a field that goes
        await left('', [turn('end', '无法使用麦克风')], false, '')
      ];
      expect(rows.join(' / ')).assertEqual(['你好吗|||leave|false', '你好|||leave|true', '你好||刚才没上屏的：吗|leave|false',
        '你好||刚才没上屏的：吗|leave|false',
        '||刚才没上屏的：你好吗|leave|false', '||刚才没上屏的：你好|leave|false', '|||leave|false', '|||leave|false'].join(' / '));
    }));
    // within a window no inputStop comes between two fields
    // @Uat("VO-12")
    it('aTalkLeftForAnotherFieldOfItsWindowIsOfferedThereNotTyped', 0, async () => harnessCase('VoiceHarness/aTalkLeftForAnotherFieldOfItsWindowIsOfferedThereNotTyped', async () => {
      const left = async (shows: string, pattern: number): Promise<string> => {
        const h = await field();
        const talk = talking('你好', shows);
        // the preview taken off by then stays in the first as text
        talk.leaves = [turn('compose', '', ''), turn('untyped', '你好吗'), turn('end', '')];
        h.switchField(new FakeField(pattern));
        const row = `${h.field?.text}|${Typing.shown.said}|${talk.told.join()}|${talk.on}`;
        h.close();
        return row;
      };
      const rows = [
        await left('', inputMethodEngine.PATTERN_EMAIL),
        await left('你好', inputMethodEngine.PATTERN_EMAIL),
        await left('', inputMethodEngine.PATTERN_PASSWORD)
      ];
      expect(rows.join(' / ')).assertEqual(['|刚才没上屏的：你好吗|another,another,leave|false',
        '|刚才没上屏的：吗|another,another,leave|false', '||another,another,leave|false'].join(' / '));
    }));
    // the attributes told and no field started: the field stays, and what it is not to have is said over it at once
    // @Uat("VO-12")
    it('aTalkWhoseFieldBecameAnotherIsOfferedOverIt', 0, async () => harnessCase('VoiceHarness/aTalkWhoseFieldBecameAnotherIsOfferedOverIt', async () => {
      const became = async (after: (h: KeyboardHarness, talk: FakeTalk, first: FakeField) => void): Promise<string> => {
        const h = await field();
        const first = present(h.field, 'the field');
        const talk = talking('你好', '你好');
        talk.leaves = [turn('untyped', '你好吗'), turn('end', '')];
        ImeEvents.attributeChanged(new FakeField(inputMethodEngine.PATTERN_EMAIL).getEditorAttributeSync());
        h.settle();
        const early = Typing.shown.said;
        after(h, talk, first);
        // before the field tells anything, which would have it said too
        const row = `${first.text}|${first.preview}|${early}|${Typing.shown.said}|${talk.told.join()}`;
        talk.on = false;
        h.close();
        return row;
      };
      const rows = [
        await became((h: KeyboardHarness) => h.clock.advance(400)),
        // its own again in time
        await became((h: KeyboardHarness, talk: FakeTalk, first: FakeField) => {
          ImeEvents.attributeChanged(first.getEditorAttributeSync());
          h.clock.advance(400);
          talk.says([turn('commit', '你好吗'), turn('end', '')]);
        }),
        // the talk over, or the keyboard told the field ended, before that is known
        await became((_h: KeyboardHarness, talk: FakeTalk) => talk.says([turn('untyped', '你好吗'), turn('end', '')])),
        await became((h: KeyboardHarness) => {
          ImeEvents.inputStop();
          h.switchField(new FakeField());
        })
      ];
      const offer = '刚才没上屏的：你好吗';
      expect(rows.join(' / ')).assertEqual([`|||${offer}|another,leave`, '你好吗||||another,its field', `|||${offer}|another`,
        `|||${offer}|another,leave`].join(' / '));
    }));
    // the field stays: what the talk had is typed there as its thread ends it, none of it offered besides
    // @Uat("VO-135")
    it('aTalkEndedByTheKeyboardHiddenOrTheMicrophoneLostIsTyped', 0, async () => harnessCase('VoiceHarness/aTalkEndedByTheKeyboardHiddenOrTheMicrophoneLostIsTyped', async () => {
      const ends = async (how: (h: KeyboardHarness) => void, said: string): Promise<string> => {
        const h = await field();
        const first = present(h.field, 'the field');
        const talk = talking('你好', '你好');
        how(h);
        h.settle();
        talk.says([turn('stopMic', ''), turn('commit', '你好吗'), turn('end', said)]);
        h.settle();
        const here = `${first.text}|${Typing.shown.said}`;
        Typing.shown.showing = true;
        h.switchField(first);
        const row = `${here}|${Typing.shown.said}|${talk.told.join()}|${VOICE_SHOWN.on}`;
        h.close();
        return row;
      };
      const rows = [
        await ends((h: KeyboardHarness) => {
          VOICE.hidden();
          h.hide();
        }, ''),
        await ends(() => VOICE.interrupted(), ''),
        await ends(() => {}, '无法使用麦克风')
      ];
      expect(rows.join(' / ')).assertEqual('你好吗|||hidden|false / 你好吗|||interrupted|false / 你好吗|无法使用麦克风|||false');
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
