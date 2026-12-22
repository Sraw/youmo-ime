// What the theme's sounds, key effects and pet go by, under Android's keys and defaults: 按键音音色 and 按键声音量
// (InputFeedbacks), 键盘动效 and 禁用动画 (KeyMotionSwitch), 宠物站在键盘上方 (ThemePrefs), and the pet's gestures and
// the spots it was dragged to (ime-core's PetActionStore, PetSpotStore: the board's pet_stores reads them).
import { preferences } from '@kit.ArkData';

export const KEY_SOUND_SOURCE = 'key_sound_source';
export const SOUND_VOLUME = 'button_sound_volume';
export const KEYBOARD_MOTION = 'keyboard_motion';
export const NO_ANIMATION = 'disable_animation';
export const PET_ABOVE = 'pet_above';
export const PET_ACTIONS = 'pet_actions';
export const PET_SPOTS = 'pet_spots';
export const FOLLOW_THEME = 'FollowTheme';
// 振动强度 (InputFeedbacks): a key's and a long press's buzz in ms, then their amplitudes; all 0 the system's own tap
export const BUZZ_KEYS = ['button_vibration_press_milliseconds', 'button_vibration_long_press_milliseconds',
  'button_vibration_press_amplitude', 'button_vibration_long_press_amplitude'];
const BUZZ_MAX = [100, 100, 255, 255];
export const BUZZ_NAMES = ['系统默认', '轻', '中', '强'];
export const BUZZ_LEVELS = [[0, 0, 0, 0], [10, 20, 60, 90], [20, 30, 128, 160], [35, 45, 220, 255]];

type Get = (key: string, fallback: preferences.ValueType) => preferences.ValueType;

export class FxSettings {
  soundFromTheme: boolean = true;
  // 0: the default
  soundPercent: number = 0;
  noAnimation: boolean = false;
  keyMotion: boolean = true;
  // a theme's effects play: both allow it
  motion: boolean = true;
  petAbove: boolean = true;
  petActions: string = '@1';
  petSpots: string = '@1';
  // BUZZ_KEYS' values
  buzz: number[] = [0, 0, 0, 0];

  /** How long an animation of the keyboard's own of [ms] takes. */
  lasts(ms: number): number {
    return this.noAnimation ? 0 : ms;
  }

  static from(get: Get): FxSettings {
    const s = new FxSettings();
    s.soundFromTheme = get(KEY_SOUND_SOURCE, FOLLOW_THEME) !== 'System';
    const v = get(SOUND_VOLUME, 0);
    s.soundPercent = typeof v === 'number' && Number.isInteger(v) && v >= 0 && v <= 100 ? v : 0;
    s.noAnimation = get(NO_ANIMATION, false) === true;
    s.keyMotion = get(KEYBOARD_MOTION, true) !== false;
    s.motion = s.keyMotion && !s.noAnimation;
    s.petAbove = get(PET_ABOVE, true) !== false;
    const text = (key: string): string => {
      const t = get(key, '@1');
      return typeof t === 'string' ? t : '@1';
    };
    s.petActions = text(PET_ACTIONS);
    s.petSpots = text(PET_SPOTS);
    s.buzz = BUZZ_KEYS.map((k: string, i: number) => {
      const n = get(k, 0);
      return typeof n === 'number' && Number.isInteger(n) && n >= 0 && n <= BUZZ_MAX[i] ? n : 0;
    });
    return s;
  }
}
