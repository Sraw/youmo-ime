import inkTest from './Ink.test';
import replayTest from './Replay.test';

export default function testsuite() {
  replayTest();
  inkTest();
}
