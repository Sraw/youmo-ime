import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { spotKeys, STYLE_KEYS, StyleSettings, styleKey, underKey, widthKey } from '../main/ets/common/StyleSettings';

function from(stored: Record<string, preferences.ValueType>): (key: string, fallback: preferences.ValueType) => preferences.ValueType {
  return (key: string, fallback: preferences.ValueType) => stored[key] ?? fallback;
}

export default function styleSettingsTest() {
  describe('StyleSettings', () => {
    it('android_s_keys_each_shape_its_own', 0, () => {
      expect(`${styleKey(false)} ${underKey(true)} ${widthKey(false)} ${spotKeys(true).join()}`).assertEqual(
        'keyboard_style_portrait keyboard_style_landscape_under floating_portrait_width_dp floating_landscape_x,floating_landscape_y');
      expect(STYLE_KEYS.length).assertEqual(13);
    });

    it('nothing_stored_is_never_set_and_the_right_hand_and_0_6_0_s_place', 0, () => {
      const s = StyleSettings.from(from({}));
      expect(`${s.text(styleKey(false))}|${s.number(widthKey(false))}|${s.side()}|${s.oldSpot().join()}`).assertEqual('|-1|Right|0.5,1');
    });

    it('what_is_stored_is_read_and_nonsense_is_not', 0, () => {
      const s = StyleSettings.from(from({ 'keyboard_style_portrait': 'FLOATING', 'one_handed_side': 'Left',
        'floating_portrait_width_dp': 320, 'floating_keyboard_x': 0.2, 'floating_keyboard_y': 0.3, 'floating_landscape_width_dp': 'x' }));
      expect(`${s.text(styleKey(false))} ${s.side()} ${s.number(widthKey(false))} ${s.oldSpot().join()} ${s.number(widthKey(true))}`)
        .assertEqual('FLOATING Left 320 0.2,0.3 -1');
    });
  });
}
