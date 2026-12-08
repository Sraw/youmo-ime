import commonWordsTest from './CommonWords.test';
import feedbackTest from './Feedback.test';
import keyPopupsTest from './KeyPopups.test';
import keysTest from './Keys.test';
import phrasesTest from './Phrases.test';
import wordFilesTest from './WordFiles.test';
import wordsTest from './Words.test';
import layoutsTest from './Layouts.test';
import rareCharsTest from './RareChars.test';
import sceneBytesTest from './SceneBytes.test';
import settingsTest from './Settings.test';
import settleTest from './Settle.test';
import symbolsTest from './Symbols.test';

export default function testsuite() {
  settingsTest();
  settleTest();
  keysTest();
  keyPopupsTest();
  symbolsTest();
  layoutsTest();
  rareCharsTest();
  sceneBytesTest();
  feedbackTest();
  phrasesTest();
  commonWordsTest();
  wordsTest();
  wordFilesTest();
}
