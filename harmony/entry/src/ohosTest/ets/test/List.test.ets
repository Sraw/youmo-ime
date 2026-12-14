import filesTest from './Files.test';
import harnessSelfTest from '../harness/HarnessSelf.test';
import keyboardActsTest from '../harness/KeyboardActs.test';
import inkTest from './Ink.test';
import replayTest from './Replay.test';
import voiceTest from './Voice.test';

export default function testsuite() {
  harnessSelfTest();
  keyboardActsTest();
  replayTest();
  inkTest();
  filesTest();
  voiceTest();
}
