import filesTest from './Files.test';
import harnessSelfTest from '../harness/HarnessSelf.test';
import inkTest from './Ink.test';
import replayTest from './Replay.test';
import voiceTest from './Voice.test';

export default function testsuite() {
  harnessSelfTest();
  replayTest();
  inkTest();
  filesTest();
  voiceTest();
}
