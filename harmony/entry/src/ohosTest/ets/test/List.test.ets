import filesTest from './Files.test';
import harnessSelfTest from '../harness/HarnessSelf.test';
import keyboardActsTest from '../harness/KeyboardActs.test';
import typingHarnessTest from '../harness/Typing.test';
import fieldHarnessTest from '../harness/Field.test';
import swipesHarnessTest from '../harness/Swipes.test';
import keySwipesHarnessTest from '../harness/KeySwipes.test';
import variablesHarnessTest from '../harness/Variables.test';
import boardsHarnessTest from '../harness/Boards.test';
import restoresHarnessTest from '../harness/Restores.test';
import openedHarnessTest from '../harness/Opened.test';
import commonHarnessTest from '../harness/Common.test';
import keysHarnessTest from '../harness/Keys.test';
import panelsHarnessTest from '../harness/Panels.test';
import methodsHarnessTest from '../harness/Methods.test';
import dailyHarnessTest from '../harness/Daily.test';
import terminalHarnessTest from '../harness/Terminal.test';
import panelHarnessTest from '../harness/Panel.test';
import searchHarnessTest from '../harness/Search.test';
import inkTest from './Ink.test';
import replayTest from './Replay.test';
import voiceTest from './Voice.test';

export default function testsuite() {
  harnessSelfTest();
  keyboardActsTest();
  typingHarnessTest();
  fieldHarnessTest();
  swipesHarnessTest();
  keySwipesHarnessTest();
  variablesHarnessTest();
  boardsHarnessTest();
  restoresHarnessTest();
  openedHarnessTest();
  commonHarnessTest();
  keysHarnessTest();
  panelsHarnessTest();
  methodsHarnessTest();
  dailyHarnessTest();
  terminalHarnessTest();
  searchHarnessTest();
  // last of the harness's: it gives the keyboard's singletons a panel
  panelHarnessTest();
  replayTest();
  inkTest();
  filesTest();
  voiceTest();
}
