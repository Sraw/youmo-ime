// 改错后问要不要记住: a word voice typed deleted and typed again on the keys, over the real engine and text pack; the talk's
// thread alone stood in for.
import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { UserWord } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { FakeTalk, turn } from './FakeTalk';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { USE_HABITS, VOICE_ASK } from '../../../main/ets/common/Settings';
import { Typing } from '../../../main/ets/ime/Typing';
import { BoardTalk, VOICE } from '../../../main/ets/ime/Voice';

const SAID = '麻烦你去找一下徐静';
const ASKS = '让语音记住『徐婧』？ 记住';
// the read for it once the key is done
const READ_MS = 200;
const LISTED = 600;

// 悬浮语音键盘's side of a talk
class Board implements BoardTalk {
  said: string = '';

  lands(): void {}

  wrote(text: string): void {
    this.said += text;
  }

  interrupted(): void {}

  stopped(): void {}

  drops(): boolean {
    return false;
  }

  over(): void {}
}

async function typing(field: FakeField = new FakeField()): Promise<KeyboardHarness> {
  const h = await KeyboardHarness.typing(field);
  // a hidden keyboard says nothing
  Typing.shown.showing = true;
  afterCase(() => {
    Typing.shown.showing = false;
  });
  return h;
}

// tapped, said and ended
function says(h: KeyboardHarness, text: string): void {
  const talk = new FakeTalk();
  VOICE.began(talk, 0);
  talk.says([turn('compose', '', text)]);
  h.settle();
  talk.says([turn('commit', text), turn('end', '')]);
  h.settle();
}

function taken(h: KeyboardHarness, count: number): void {
  for (let i = 0; i < count; i++) {
    h.tap('backspace');
    h.settle();
  }
}

// [word] picked whole, or a character at a time where it is no word yet
function picks(h: KeyboardHarness, letters: string, word: string): void {
  h.type(letters);
  const listed = Typing.candidatesFrom(0, LISTED).words;
  for (const part of listed.includes(word) ? [word] : Array.from(word)) {
    const at = Typing.candidatesFrom(0, LISTED).words.indexOf(part);
    if (at < 0) {
      throw new Error(`${part} not in ${listed.slice(0, 20).join(' ')}`);
    }
    Typing.pick(at, part);
    h.settle();
  }
}

// ⋯'s 不用我的输入习惯, or back
async function flipped(h: KeyboardHarness): Promise<void> {
  await new Promise<void>((done: () => void) => Typing.flipHabits(done));
  h.settle();
}

// the notice, with its button
function notice(): string {
  return Typing.shown.said.length === 0 ? '' : `${Typing.shown.said} ${Typing.shown.undoable ? Typing.shown.act : ''}`.trimEnd();
}

// [text] said, its last characters typed again as [word]: what is asked
function retyped(h: KeyboardHarness, text: string, letters: string, word: string): string {
  says(h, text);
  taken(h, word.length);
  picks(h, letters, word);
  h.clock.advance(READ_MS);
  return notice();
}

function added(): string {
  return (Typing.engineNow()?.userWords('added') ?? []).map((w: UserWord) => w.text).join(' ');
}

function counts(): string {
  const s = Typing.settingsNow();
  return `${s.voiceAskShown} ${s.voiceAskTaken}`;
}

export default function voiceAskHarnessTest() {
  describe('VoiceAskHarness', () => {
    // @Uat("VO-41", "WD-59", "ST-119")
    it('aWordTypedAgainIsAskedAboutAndRememberedOnATap', 0, async () => harnessCase('VoiceAskHarness/aWordTypedAgainIsAskedAboutAndRememberedOnATap', async () => {
      const h = await typing();
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
      expect(`${h.field?.text}|${added()}|${counts()}`).assertEqual('麻烦你去找一下徐婧||1 0');
      Typing.undoAct();
      h.settle();
      expect(notice()).assertEqual('语音记住了『徐婧』 撤销');
      expect(`${Typing.shown.candidates.length} ${added()} ${counts()}`).assertEqual('0 徐婧 1 1');
      Typing.undoAct();
      h.settle();
      expect(`${notice()}|${added()}|${counts()}`).assertEqual('||1 0');
      expect(h.field?.text).assertEqual('麻烦你去找一下徐婧');
    }));
    // @Uat("VO-42", "VO-52")
    it('notTappedNothingIsAddedAndTheNextTalkAsksAgain', 0, async () => harnessCase('VoiceAskHarness/notTappedNothingIsAddedAndTheNextTalkAsksAgain', async () => {
      const h = await typing();
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
      h.type('w');
      expect(notice()).assertEqual('');
      taken(h, 1);
      // the same window: once
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
      h.switchField(new FakeField());
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
      h.clock.advance(4000);
      expect(`${notice()}|${added()}|${counts()}`).assertEqual('||2 0');
    }));
    // @Uat("VO-43")
    it('otherSyllablesOrAMarkTypedAskNothing', 0, async () => harnessCase('VoiceAskHarness/otherSyllablesOrAMarkTypedAskNothing', async () => {
      const h = await typing();
      expect(retyped(h, SAID, 'xiaoming', '小明')).assertEqual('');
      says(h, SAID);
      taken(h, 2);
      Typing.text('！');
      h.settle();
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
    }));
    // @Uat("VO-44")
    it('changedAgainAtTheSamePlaceTheFirstWordGivesWay', 0, async () => harnessCase('VoiceAskHarness/changedAgainAtTheSamePlaceTheFirstWordGivesWay', async () => {
      const h = await typing();
      retyped(h, SAID, 'xujing', '徐婧');
      Typing.undoAct();
      h.settle();
      taken(h, 2);
      picks(h, 'xujing', '徐靖');
      h.clock.advance(READ_MS);
      expect(`${notice()}|${added()}`).assertEqual('让语音记住『徐靖』？ 记住|徐婧');
      Typing.undoAct();
      h.settle();
      expect(added()).assertEqual('徐靖');
      Typing.undoAct();
      h.settle();
      expect(added()).assertEqual('徐婧');
    }));
    // @Uat("VO-46", "WD-58")
    it('theSwitchOrTheHabitsOffAsksNothing', 0, async () => harnessCase('VoiceAskHarness/theSwitchOrTheHabitsOffAsksNothing', async () => {
      const h = await typing();
      for (const key of [VOICE_ASK, USE_HABITS]) {
        await h.put(key, false);
        h.switchField(new FakeField());
        expect(`${key} ${retyped(h, SAID, 'xujing', '徐婧')}`).assertEqual(`${key} `);
        await h.put(key, true);
      }
      expect(`${added()}|${counts()}`).assertEqual('|0 0');
      h.switchField(new FakeField());
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
    }));
    // @Uat("VO-46")
    it('theHabitsTurnedOffHalfWayEndIt', 0, async () => harnessCase('VoiceAskHarness/theHabitsTurnedOffHalfWayEndIt', async () => {
      const h = await typing();
      says(h, SAID);
      taken(h, 2);
      await flipped(h);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice().startsWith('让语音记住')).assertFalse();
      await flipped(h);
      // off and on again before the word is typed: what was said is gone all the same
      h.switchField(new FakeField());
      says(h, SAID);
      taken(h, 2);
      await flipped(h);
      await flipped(h);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice().startsWith('让语音记住')).assertFalse();
      expect(counts()).assertEqual('0 0');
    }));
    // @Uat("VO-41")
    it('aLetterTypedBeforeItAsksIsKept', 0, async () => harnessCase('VoiceAskHarness/aLetterTypedBeforeItAsksIsKept', async () => {
      const h = await typing();
      says(h, SAID);
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.type('h');
      h.clock.advance(READ_MS);
      expect(`${notice()}|${Typing.shown.preedit}|${counts()}`).assertEqual('|h|0 0');
    }));
    // @Uat("VO-46")
    it('aFieldLeftOrTurnedAPasswordsIsAskedAboutNoMore', 0, async () => harnessCase('VoiceAskHarness/aFieldLeftOrTurnedAPasswordsIsAskedAboutNoMore', async () => {
      const h = await typing();
      const other = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, '', '', false, 'other');
      // left with the word half corrected, another with the same text
      says(h, SAID);
      taken(h, 2);
      other.text = '麻烦你去找一下';
      other.start = other.end = other.text.length;
      h.switchField(other);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
      // left before the field is read for it
      says(h, SAID);
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.switchField(new FakeField());
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
      // a password's now, the question on show
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
      const text = h.field?.text;
      Typing.attributesChanged(new FakeField(inputMethodEngine.PATTERN_PASSWORD).getEditorAttributeSync());
      expect(notice()).assertEqual('');
      h.settle();
      expect(`${h.field?.text === text} ${added()}`).assertEqual('true ');
      // typed there, then an ordinary one again: nothing of before
      h.switchField(new FakeField());
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
    }));
    // @Uat("VO-46")
    it('aNumbersFieldAsksNothingAndTheNextFieldStillDoes', 0, async () => harnessCase('VoiceAskHarness/aNumbersFieldAsksNothingAndTheNextFieldStillDoes', async () => {
      const h = await typing();
      for (const pattern of [inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_DATETIME,
        inputMethodEngine.PATTERN_ONE_TIME_CODE, inputMethodEngine.PATTERN_PASSWORD]) {
        h.switchField(new FakeField(pattern));
        expect(`${pattern} ${Typing.voice.askNow().sensitive}`).assertEqual(`${pattern} true`);
        says(h, SAID);
        h.clock.advance(READ_MS);
        expect(notice()).assertEqual('');
      }
      h.switchField(new FakeField());
      expect(Typing.voice.askNow().sensitive).assertFalse();
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual(ASKS);
    }));
    // @Uat("VO-47")
    it('typingWhileATalkLastsEndsTheLastOnesAndAnEmptyTalkDoesNot', 0, async () => harnessCase('VoiceAskHarness/typingWhileATalkLastsEndsTheLastOnesAndAnEmptyTalkDoesNot', async () => {
      const h = await typing();
      says(h, SAID);
      const empty = new FakeTalk();
      VOICE.began(empty, 0);
      empty.says([turn('end', '没有听到说话')]);
      h.settle();
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual(ASKS);
      says(h, SAID);
      const talk = new FakeTalk();
      VOICE.began(talk, 0);
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual('');
      talk.says([turn('commit', '再找徐静'), turn('end', '')]);
      h.settle();
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual(ASKS);
    }));
    // @Uat("VO-48")
    it('aWordAddedAlreadyOrBlockedIsNotAskedAbout', 0, async () => harnessCase('VoiceAskHarness/aWordAddedAlreadyOrBlockedIsNotAskedAbout', async () => {
      const h = await typing();
      Typing.engineNow()?.putWord('徐婧', 'xu jing', false);
      expect(retyped(h, SAID, 'xujing', '徐婧').startsWith('让语音记住')).assertFalse();
      Typing.engineNow()?.removeWords('added', Typing.engineNow()?.userWords('added') ?? []);
      Typing.engineNow()?.putWord('徐婧', 'xu jing', true);
      h.switchField(new FakeField());
      expect(`${retyped(h, SAID, 'xujing', '徐婧')}|${h.field?.text}`).assertEqual('|麻烦你去找一下徐婧');
    }));
    // @Uat("VO-49")
    it('aWordInTheMiddleTypedAgainOrOverTheSelectionIsAskedAbout', 0, async () => harnessCase('VoiceAskHarness/aWordInTheMiddleTypedAgainOrOverTheSelectionIsAskedAbout', async () => {
      const h = await typing();
      const field = h.field!;
      says(h, '我找徐静了');
      field.selectByRangeSync({ start: 4, end: 4 });
      h.settle();
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(`${field.text} ${notice()}`).assertEqual(`我找徐婧了 ${ASKS}`);
      const next = new FakeField();
      h.switchField(next);
      says(h, '我找徐静了');
      next.selectByRangeSync({ start: 2, end: 4 });
      h.settle();
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(`${next.text} ${notice()}`).assertEqual(`我找徐婧了 ${ASKS}`);
    }));
    // the app does not say where the cursor is, nor its text: not asked rather than wrongly
    // @Uat("VO-49")
    it('aFieldThatCannotBeReadIsNotAskedOver', 0, async () => harnessCase('VoiceAskHarness/aFieldThatCannotBeReadIsNotAskedOver', async () => {
      const h = await typing();
      h.field!.readable = false;
      expect(retyped(h, SAID, 'xujing', '徐婧')).assertEqual('');
    }));
    // @Uat("VO-51")
    it('howToHaveAWordRememberedIsSaidOnce', 0, async () => harnessCase('VoiceAskHarness/howToHaveAWordRememberedIsSaidOnce', async () => {
      const h = await typing();
      expect(retyped(h, SAID, 'jing', '婧')).assertEqual('把整个词删掉重打，语音才能记住');
      h.switchField(new FakeField());
      expect(`${retyped(h, SAID, 'jing', '婧')}|${counts()}`).assertEqual('|0 0');
    }));
    // @Uat("VO-59")
    it('whereTheModelWouldNotTakeItAlwaysIsAsked', 0, async () => harnessCase('VoiceAskHarness/whereTheModelWouldNotTakeItAlwaysIsAsked', async () => {
      const h = await typing();
      Typing.engineNow()?.putWord('攻势', 'gong shi', false);
      expect(retyped(h, '推导这个公式', 'gongshi', '攻势')).assertEqual('以后总是把『公式』写成『攻势』？ 总是换');
      Typing.undoAct();
      h.settle();
      expect(notice()).assertEqual('语音以后总是写『攻势』 撤销');
      Typing.undoAct();
      expect(added()).assertEqual('攻势');
    }));
    // @Uat("VO-67")
    it('anotherToneIsAskedAboutToo', 0, async () => harnessCase('VoiceAskHarness/anotherToneIsAskedAboutToo', async () => {
      const h = await typing();
      expect(retyped(h, '我找许静', 'xujing', '徐静')).assertEqual('让语音记住『徐静』？ 记住');
    }));
    // 悬浮语音键盘's talk, its text and keys the same field's
    // @Uat("VO-41")
    it('whatTheFloatingBoardTypedIsAskedAboutToo', 0, async () => harnessCase('VoiceAskHarness/whatTheFloatingBoardTypedIsAskedAboutToo', async () => {
      const h = await typing();
      const board = new Board();
      const talk = new FakeTalk();
      VOICE.began(talk, 0, board);
      talk.says([turn('commit', SAID), turn('end', '')]);
      h.settle();
      expect(board.said).assertEqual(SAID);
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual(ASKS);
    }));
    // what showed typed by the keyboard as the talk hung, and what its thread says after: once in, followed as any talk's
    // @Uat("VO-161")
    it('aHungTalksTextIsFollowedOnce', 0, async () => harnessCase('VoiceAskHarness/aHungTalksTextIsFollowedOnce', async () => {
      const h = await typing();
      const talk = new FakeTalk();
      VOICE.began(talk, 0);
      talk.says([turn('compose', '', SAID)]);
      VOICE.tap();
      h.clock.advance(15100);
      h.settle();
      expect(h.field?.text).assertEqual(SAID);
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(notice()).assertEqual(ASKS);
    }));
    // a talk part of whose text the field did not take is not followed
    it('aTalkTheFieldDidNotTakeIsNotFollowed', 0, async () => harnessCase('VoiceAskHarness/aTalkTheFieldDidNotTakeIsNotFollowed', async () => {
      const h = await typing();
      const field = h.field!;
      const talk = new FakeTalk();
      VOICE.began(talk, 0);
      talk.says([turn('commit', SAID)]);
      h.settle();
      field.inserts = 'throws';
      talk.says([turn('commit', '好吗'), turn('end', '')]);
      h.settle();
      field.inserts = 'made';
      taken(h, 2);
      picks(h, 'xujing', '徐婧');
      h.clock.advance(READ_MS);
      expect(`${field.text} ${notice()}`).assertEqual('麻烦你去找一下徐婧 ');
    }));
  });
}
