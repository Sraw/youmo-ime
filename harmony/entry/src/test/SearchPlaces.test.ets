import { describe, expect, it } from '@ohos/hypium';
import { FoundSetting } from 'libyoumo_ohos.so';
import { askOf, pageUrl, rowId, standsAlone } from '../main/ets/common/SearchPlaces';

function found(page: string, row: string, via: string[] = [], hint: string = ''): FoundSetting {
  return { id: `pref:${row}`, title: '', said: '', page: page, row: row, via: via, im: '', hint: hint };
}

// that each of them is on its page: harness/Search.test.ets
export default function searchPlacesTest() {
  describe('SearchPlaces', () => {
    it('a result opens its page at its row, or where that is shown', 0, () => {
      expect(pageUrl(found('InputMethodConfig', 't9_letters'))).assertEqual('pages/Settings');
      const ask = askOf(found('InputMethodConfig', 'Wubi/Hint', ['methods']), 7);
      expect(`${ask.cat} ${ask.aim} ${ask.asked}`).assertEqual('methods settings-engine/Wubi/Hint,settings-methods 7');
      const page = askOf(found('Gestures', ''), 0);
      expect(`${page.cat} ${page.aim.length}`).assertEqual('undefined 0');
      expect(pageUrl(found('Nowhere', ''))).assertEqual('');
    });

    it('the rows go by their pages\' names, the engine\'s options by theirs', 0, () => {
      expect(rowId('SharedInput', 'Prediction')).assertEqual('settings-engine/Prediction');
      expect(rowId('SharedInput', 'AuxCodeButton')).assertEqual('settings-engine/AuxCodeButton');
      expect(rowId('SharedInput', 'AuxCodeDirect')).assertEqual('settings-engine/AuxCodeDirect');
      expect(rowId('Keys', 'letter_case')).assertEqual('settings-letter_case');
      expect(rowId('SizeStyle', 'pet_above')).assertEqual('size-pet_above');
      expect(rowId('ClipboardHistory', 'clipboard_enable')).assertEqual('clipboard-clipboard_enable');
      expect(rowId('Packs', '')).assertEqual('pack-state');
      // a page of its own, whose rows are all named: none guessed
      expect(rowId('Voice', 'unknown')).assertEqual('');
    });

    it('the English words are another row on each of their pages', 0, () => {
      expect(rowId('InputMethodConfig', 'english_words')).assertEqual('settings-english-words');
      expect(rowId('PinyinDict', 'english_words')).assertEqual('settings-words-english');
    });

    it('a command\'s hint goes with it', 0, () => {
      const ask = askOf(found('PopupOverrides', '', [], '点一个键'), 0);
      expect(`${ask.hint} ${ask.aim.length}`).assertEqual('点一个键 0');
    });

    it('a button is lit alone', 0, () => {
      expect(standsAlone('swipes-presets') && standsAlone('rare-reset')).assertTrue();
      expect(standsAlone('settings-sound')).assertFalse();
    });
  });
}
