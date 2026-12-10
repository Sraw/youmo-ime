import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { vibrator } from '@kit.SensorServiceKit';
import { BUZZ_LEVELS, FxSettings } from '../main/ets/common/FxSettings';
import { buzzEffect } from '../main/ets/ime/KeyFeedback';

function read(values: Map<string, preferences.ValueType>): FxSettings {
  return FxSettings.from((key: string, fallback: preferences.ValueType) => values.get(key) ?? fallback);
}

export default function fxSettingsTest() {
  describe('FxSettings', () => {
    it('reads Android\'s defaults where nothing is stored', 0, () => {
      const s = read(new Map<string, preferences.ValueType>());
      expect(`${s.soundFromTheme} ${s.soundPercent} ${s.motion} ${s.petAbove} ${s.petActions} ${s.petSpots}`)
        .assertEqual('true 0 true true @1 @1');
    });

    it('a stored value of the wrong kind is the default; 关闭动画 stops the motion too', 0, () => {
      const s = read(new Map<string, preferences.ValueType>([['key_sound_source', 'System'], ['button_sound_volume', 140],
        ['disable_animation', true], ['pet_above', false], ['pet_actions', 7]]));
      expect(`${s.soundFromTheme} ${s.soundPercent} ${s.motion} ${s.petAbove} ${s.petActions}`)
        .assertEqual('false 0 false false @1');
      expect(read(new Map<string, preferences.ValueType>([['button_sound_volume', 40], ['keyboard_motion', false]])).soundPercent)
        .assertEqual(40);
    });
    it('振动强度 reads its four values, one out of range as 0; Android\'s levels', 0, () => {
      expect(read(new Map<string, preferences.ValueType>()).buzz.join(',')).assertEqual('0,0,0,0');
      const s = read(new Map<string, preferences.ValueType>([['button_vibration_press_milliseconds', 20],
        ['button_vibration_long_press_milliseconds', 130], ['button_vibration_press_amplitude', 128],
        ['button_vibration_long_press_amplitude', 'x']]));
      expect(s.buzz.join(',')).assertEqual('20,0,128,0');
      expect(BUZZ_LEVELS.map((l: number[]) => l.join(' ')).join('|')).assertEqual('0 0 0 0|10 20 60 90|20 30 128 160|35 45 220 255');
    });

    it('a press buzzes as Android: no length the system\'s tap, a length that long, an amplitude as intensity', 0, () => {
      const tap = buzzEffect([0, 0, 0, 0], false) as vibrator.VibratePreset;
      expect(`${tap.type} ${tap.effectId}`).assertEqual(`preset ${vibrator.HapticFeedback.EFFECT_SHARP}`);
      const unsharp = buzzEffect([0, 0, 0, 0], false, false) as vibrator.VibratePreset;
      expect(unsharp.effectId).assertEqual(vibrator.HapticFeedback.EFFECT_SOFT);
      const held = buzzEffect([0, 0, 0, 0], true) as vibrator.VibratePreset;
      expect(held.effectId).assertEqual(vibrator.HapticFeedback.EFFECT_HARD);
      const time = buzzEffect([20, 30, 0, 0], true) as vibrator.VibrateTime;
      expect(`${time.type} ${time.duration}`).assertEqual('time 30');
      expect(buzzEffect([35, 45, 220, 255], false).type).assertEqual('pattern');
    });
  });
}
