import filesTest from './Files.test';
import harnessSelfTest from '../harness/HarnessSelf.test';
import keyboardActsTest from '../harness/KeyboardActs.test';
import typingHarnessTest from '../harness/Typing.test';
import fieldHarnessTest from '../harness/Field.test';
import swipesHarnessTest from '../harness/Swipes.test';
import inkTest from './Ink.test';
import replayTest from './Replay.test';
import voiceTest from './Voice.test';

export default function testsuite() {
  harnessSelfTest();
  keyboardActsTest();
  typingHarnessTest();
  fieldHarnessTest();
  swipesHarnessTest();
  replayTest();
  inkTest();
  filesTest();
  voiceTest();
}
