import feedbackTest from './Feedback.test';
import keyPopupsTest from './KeyPopups.test';
import keysTest from './Keys.test';
import phrasesTest from './Phrases.test';
import wordsTest from './Words.test';
import sceneBytesTest from './SceneBytes.test';
import settingsTest from './Settings.test';
import symbolsTest from './Symbols.test';

export default function testsuite() {
  settingsTest();
  keysTest();
  keyPopupsTest();
  symbolsTest();
  sceneBytesTest();
  feedbackTest();
  phrasesTest();
  wordsTest();
}
