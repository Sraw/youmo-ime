import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { vibrator } from '@kit.SensorServiceKit';
import { BUZZ_LEVELS, FxSettings } from '../main/ets/common/FxSettings';
import {
  Buzz, buzzChain, effectOf, firstPlayable, forgiven, LONG_PRESS, NOT_SUPPORTED, PRESS, presetIds, refused, TICK
} from '../main/ets/ime/KeyFeedback';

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
    it('禁用动画 and 键盘动效 are told apart; no animation takes time with 禁用动画', 0, () => {
      const said = (values: [string, preferences.ValueType][]): string => {
        const s = read(new Map<string, preferences.ValueType>(values));
        return `${s.noAnimation} ${s.keyMotion} ${s.motion} ${s.lasts(150)}`;
      };
      expect(said([])).assertEqual('false true true 150');
      expect(said([['disable_animation', true]])).assertEqual('true true false 0');
      expect(said([['keyboard_motion', false]])).assertEqual('false false false 150');
      expect(said([['disable_animation', 1], ['keyboard_motion', 'x']])).assertEqual('false true true 150');
    });

    it('振动强度 reads its four values, one out of range as 0; Android\'s levels', 0, () => {
      expect(read(new Map<string, preferences.ValueType>()).buzz.join(',')).assertEqual('0,0,0,0');
      const s = read(new Map<string, preferences.ValueType>([['button_vibration_press_milliseconds', 20],
        ['button_vibration_long_press_milliseconds', 130], ['button_vibration_press_amplitude', 128],
        ['button_vibration_long_press_amplitude', 'x']]));
      expect(s.buzz.join(',')).assertEqual('20,0,128,0');
      expect(BUZZ_LEVELS.map((l: number[]) => l.join(' ')).join('|')).assertEqual('0 0 0 0|10 20 60 90|20 30 128 160|35 45 220 255');
    });

    it('each level buzzes by a chain of short clicks: the keyboard\'s effects first, never a continuous buzz', 0, () => {
      const said = (c: Buzz[]): string => c.map((b: Buzz) => b.key()).join(' ');
      expect(said(buzzChain(0, PRESS))).assertEqual('preset:haptic.virtual_keyboard.sharp:0:0 ' +
        'preset:haptic.grade.normal.strength3:0:0 preset:haptic.effect.sharp:60:0 transient::60:0 time::0:10');
      expect(said(buzzChain(1, PRESS))).assertEqual('preset:haptic.grade.normal.strength2:0:0 preset:haptic.effect.sharp:40:0 ' +
        'transient::40:0 time::0:8');
      expect(said(buzzChain(3, PRESS))).assertEqual('preset:haptic.grade.normal.strength5:0:0 preset:haptic.effect.sharp:100:0 ' +
        'transient::100:0 time::0:16');
      expect(said(buzzChain(2, LONG_PRESS))).assertEqual('preset:haptic.grade.normal.strength5:0:0 ' +
        'preset:haptic.effect.sharp:100:0 transient::100:0 preset:haptic.effect.hard:0:0 time::0:24');
      expect(said(buzzChain(2, TICK))).assertEqual('preset:haptic.virtual_keyboard.soft:0:0 ' +
        'preset:haptic.grade.normal.strength2:0:0 preset:haptic.effect.soft:36:0 time::0:7');
      // a level not among them is 系统默认
      expect(said(buzzChain(-1, PRESS))).assertEqual(said(buzzChain(0, PRESS)));
      for (const level of [0, 1, 2, 3]) {
        for (const kind of [PRESS, LONG_PRESS, TICK]) {
          const chain = buzzChain(level, kind);
          expect(chain.every((b: Buzz) => ['preset', 'transient', 'time'].includes(b.kind))).assertTrue();
          // a device with no presets and no HD haptics still buzzes, a long press too
          expect(chain[chain.length - 1].kind).assertEqual('time');
        }
      }
      expect(presetIds(0).join(' ')).assertEqual('haptic.virtual_keyboard.sharp haptic.grade.normal.strength3 ' +
        'haptic.effect.sharp haptic.grade.normal.strength4 haptic.effect.hard haptic.virtual_keyboard.soft ' +
        'haptic.grade.normal.strength2 haptic.effect.soft');
    });

    it('the first a device has is played; one refused is passed over', 0, () => {
      const chain = buzzChain(2, PRESS);
      const has = new Map<string, boolean>([['haptic.grade.normal.strength3', true], ['haptic.effect.sharp', true]]);
      const bad = new Set<string>();
      expect(firstPlayable(chain, has, true, bad)?.key()).assertEqual('preset:haptic.grade.normal.strength3:0:0');
      bad.add(chain[0].key());
      expect(firstPlayable(chain, has, true, bad)?.key()).assertEqual('preset:haptic.effect.sharp:60:0');
      // not yet answered, or not had: past the presets; a transient click only with HD haptics
      expect(firstPlayable(chain, new Map<string, boolean>(), true, new Set<string>())?.kind).assertEqual('transient');
      expect(firstPlayable(chain, new Map<string, boolean>([['haptic.effect.sharp', false]]), false, new Set<string>())?.key())
        .assertEqual('time::0:12');
      const none = new Set<string>(chain.map((b: Buzz) => b.key()));
      expect(firstPlayable(chain, has, true, none) === undefined).assertTrue();
    });

    it('only a buzz the device lacks is given up for good; one refused for a passing reason is tried again', 0, () => {
      const tries = new Map<string, number>();
      const bad = new Set<string>();
      refused('a', NOT_SUPPORTED, tries, bad);
      refused('b', 14600101, tries, bad);
      refused('b', 14600101, tries, bad);
      expect(`${bad.has('a')} ${bad.has('b')}`).assertEqual('true false');
      refused('b', 14600101, tries, bad);
      expect(bad.has('b')).assertTrue();
      forgiven(tries, bad);
      expect(`${bad.has('a')} ${bad.has('b')} ${tries.has('b')}`).assertEqual('true false false');
    });

    it('a buzz is made as its kind says', 0, () => {
      const p = effectOf(buzzChain(1, PRESS)[1]) as vibrator.VibratePreset;
      expect(`${p.type} ${p.effectId} ${p.intensity} ${p.count}`).assertEqual('preset haptic.effect.sharp 40 1');
      const own = effectOf(buzzChain(1, PRESS)[0]) as vibrator.VibratePreset;
      expect(own.intensity === undefined).assertTrue();
      const t = effectOf(buzzChain(1, PRESS)[3]) as vibrator.VibrateTime;
      expect(`${t.type} ${t.duration}`).assertEqual('time 8');
      expect(effectOf(buzzChain(1, PRESS)[2]).type).assertEqual('pattern');
    });
  });
}
