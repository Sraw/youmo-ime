import filesTest from './Files.test';
import inkTest from './Ink.test';
import replayTest from './Replay.test';
import voiceTest from './Voice.test';

export default function testsuite() {
  replayTest();
  inkTest();
  filesTest();
  voiceTest();
}
