import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { HardSettings } from '../main/ets/common/HardwareSettings';
import { optionsOf, PAGE_SIZE, SHUANGPIN_SCHEME, storedAs } from '../main/ets/common/InputMethods';

function from(stored: Record<string, preferences.ValueType>): (key: string, fallback: preferences.ValueType) => preferences.ValueType {
  return (key: string, fallback: preferences.ValueType) => stored[key] ?? fallback;
}

export default function hardwareSettingsTest() {
  describe('HardwareSettings', () => {
    it('android_s_defaults_where_nothing_or_nonsense_is_stored', 0, () => {
      const h = HardSettings.from(from({}));
      expect(`${h.window} ${h.shortcuts} ${h.orientation} ${h.fontSize}`).assertEqual('InputDevice true Automatic 20');
      const bad = HardSettings.from(from({ 'show_candidates_window': 'Floating', 'candidates_window_font_size': 99 }));
      expect(`${bad.window} ${bad.fontSize}`).assertEqual('InputDevice 20');
    });

    it('the_page_stands_up_as_set_or_as_the_engine_asks', 0, () => {
      const set = HardSettings.from(from({ 'show_candidates_window': 'Disabled', 'hardware_switch_shortcuts': false,
        'candidates_window_orientation': 'Vertical', 'candidates_window_font_size': 30 }));
      expect(`${set.window} ${set.shortcuts} ${set.fontSize} ${set.vertical(false)}`).assertEqual('Disabled false 30 true');
      const auto = HardSettings.from(from({}));
      expect(`${auto.vertical(true)} ${auto.vertical(false)}`).assertEqual('true false');
    });

    it('the_page_size_reaches_the_engine_unless_it_is_the_default', 0, () => {
      const key = storedAs(PAGE_SIZE);
      const page = (v: string) => {
        const stored: Record<string, preferences.ValueType> = {};
        stored[key] = v;
        return optionsOf(from(stored))
          .filter((o: string[]) => o[0] === 'PageSize').map((o: string[]) => o[1]).join();
      };
      expect(`${page('3')}|${page('7')}`).assertEqual('3|');
    });

    // left out, the engine would type 小鹤 while the page says the user's own
    it('a_scheme_of_the_users_own_reaches_the_engine_and_one_that_is_none_does_not', 0, () => {
      const scheme = (v: string) => {
        const stored: Record<string, preferences.ValueType> = {};
        stored[storedAs(SHUANGPIN_SCHEME)] = v;
        return optionsOf(from(stored)).filter((o: string[]) => o[0] === SHUANGPIN_SCHEME.key).map((o: string[]) => o[1]).join();
      };
      expect(['own-0123abcd', 'GB Standard', 'MS', 'Xiaohe', 'own-0123ABCD', 'own-0123abcd/..', 'Gone'].map(scheme).join())
        .assertEqual('own-0123abcd,GB Standard,MS,,,,');
    });
  });
}
