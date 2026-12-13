// Android's InputFeedbacks: a key's buzz and sound (the theme's, else a click), each by its 跟随系统设置 / 启用 / 禁用.
// 跟随系统设置 goes by the system's haptic-feedback and touch-sound switches, as Android's by its own.
import { common } from '@kit.AbilityKit';
import { BusinessError, settings } from '@kit.BasicServicesKit';
import { vibrator } from '@kit.SensorServiceKit';
import { audio } from '@kit.AudioKit';
import { media } from '@kit.MediaKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ENABLED, FOLLOWING_SYSTEM } from '../common/Settings';
import { keySound } from 'libyoumo_ohos.so';
import { ThemeSounds } from './ThemeSounds';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// HarmonyOS has no key click of its own an app may play: one short tick in the HAP stands for Android's
const CLICK = 'sound/click.wav';

// whether a press buzzes or clicks by its mode: 跟随系统设置 only where the system's switch is on (touch sounds are
// off by default, and the click rides the notification stream, whose volume is seldom 0)
export function feedbackOn(mode: string, systemOn: boolean): boolean {
  return mode === ENABLED || (mode === FOLLOWING_SYSTEM && systemOn);
}

// [make]'s promise kept for [key], dropped again once it comes to nothing so a later call tries anew, until it has
// come to nothing [tries] times (counted in [failed]): then the nothing is kept
export function keptUnlessNone<T>(kept: Map<string, Promise<T | undefined>>, key: string,
  make: () => Promise<T | undefined>, failed?: Map<string, number>, tries?: number): Promise<T | undefined> {
  let p = kept.get(key);
  if (p === undefined) {
    p = make().then((v: T | undefined) => {
      if (v === undefined) {
        const n = (failed?.get(key) ?? 0) + 1;
        failed?.set(key, n);
        if (tries === undefined || n < tries) {
          kept.delete(key);
        }
      }
      return v;
    });
    kept.set(key, p);
  }
  return p;
}

export class Loaded<P> {
  readonly pool: P;
  readonly sound: number;

  constructor(pool: P, sound: number) {
    this.pool = pool;
    this.sound = sound;
  }
}

// a pool with a sound loaded from a file; where a step fails, the file and the pool made so far are let go, so
// trying again leaks neither
export async function loadedOrFreed<P, F>(makePool: () => Promise<P>, open: () => F,
  load: (pool: P, file: F) => Promise<number>, close: (file: F) => void, release: (pool: P) => Promise<void>):
  Promise<Loaded<P> | undefined> {
  let pool: P | undefined = undefined;
  let file: F | undefined = undefined;
  try {
    pool = await makePool();
    file = open();
    return new Loaded<P>(pool, await load(pool, file));
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'click: %{public}s', (e as Error).message);
    if (file !== undefined) {
      try {
        close(file);
      } catch (e2) {
        hilog.warn(DOMAIN, TAG, 'click file: %{public}s', (e2 as Error).message);
      }
    }
    if (pool !== undefined) {
      await release(pool).catch((e3: Error) => hilog.warn(DOMAIN, TAG, 'click pool: %{public}s', e3.message));
    }
    return undefined;
  }
}

// Android's: a length set buzzes that long, at its amplitude where one is set (0..255 as 0..100 here); no length, the
// system's KEYBOARD_TAP and LONG_PRESS. KEYBOARD_TAP is a crisp click: the high-frequency sharp effect, not the soft
// low-frequency one, which testers felt as loose next to the system's keyboards; soft only where sharp is missing
export function buzzEffect(buzz: number[], longPress: boolean, sharp: boolean = true): vibrator.VibrateEffect {
  const ms = buzz[longPress ? 1 : 0] ?? 0;
  const amplitude = buzz[longPress ? 3 : 2] ?? 0;
  if (ms <= 0) {
    const tap = sharp ? vibrator.HapticFeedback.EFFECT_SHARP : vibrator.HapticFeedback.EFFECT_SOFT;
    const preset: vibrator.VibratePreset = {
      type: 'preset', effectId: longPress ? vibrator.HapticFeedback.EFFECT_HARD : tap, count: 1
    };
    return preset;
  }
  if (amplitude <= 0) {
    const time: vibrator.VibrateTime = { type: 'time', duration: ms };
    return time;
  }
  const pattern = new vibrator.VibratorPatternBuilder()
    .addContinuousEvent(0, ms, { intensity: Math.max(1, Math.round(amplitude * 100 / 255)) }).build();
  const made: vibrator.VibrateFromPattern = { type: 'pattern', pattern: pattern };
  return made;
}

// a click that failed this often is not tried again in this process
const CLICK_TRIES = 3;

export class KeyFeedback {
  private static haptic: string = FOLLOWING_SYSTEM;
  private static sound: string = FOLLOWING_SYSTEM;
  private static context: common.Context | undefined = undefined;
  // the system's switches, read with the settings at each field
  private static systemHaptic: boolean = false;
  private static systemSound: boolean = false;
  private static fromTheme: boolean = true;
  private static percent: number = 0;
  // FxSettings.buzz: a press's and a long press's ms, then their amplitudes (0..255)
  private static buzzes: number[] = [0, 0, 0, 0];
  // a press's and a long press's effect for them, made once, not at each key
  private static effects: Map<boolean, vibrator.VibrateEffect> = new Map();
  // the click for each mode's stream, made at the first press that plays it
  private static readonly clicks: Map<string, Promise<Loaded<media.SoundPool> | undefined>> = new Map();
  private static readonly clicksFailed: Map<string, number> = new Map();

  /** The system's touch sounds (sound) or touch vibration switch, as read with the settings: 跟随系统 plays by it. */
  static systemOn(sound: boolean): boolean {
    return sound ? KeyFeedback.systemSound : KeyFeedback.systemHaptic;
  }

  static setContext(context: common.Context): void {
    KeyFeedback.context = context;
  }

  static set(haptic: string, sound: string): void {
    KeyFeedback.haptic = haptic;
    KeyFeedback.sound = sound;
    const context = KeyFeedback.context;
    if (context !== undefined) {
      KeyFeedback.systemHaptic = KeyFeedback.system(context, settings.sound.HAPTIC_FEEDBACK_STATUS, '1') !== '0';
      KeyFeedback.systemSound = KeyFeedback.system(context, settings.sound.SOUND_EFFECTS_STATUS, '0') === '1';
    }
  }

  private static system(context: common.Context, name: string, otherwise: string): string {
    try {
      return settings.getValueSync(context, name, otherwise);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'setting %{public}s: %{public}s', name, (e as BusinessError).message);
      return otherwise;
    }
  }

  /** 按键音音色 跟随主题, and 按键声音量 (0 the default). */
  static sounds(fromTheme: boolean, percent: number): void {
    KeyFeedback.fromTheme = fromTheme;
    KeyFeedback.percent = percent;
  }

  /** 振动强度: [buzz] as FxSettings.buzz, all 0 the system's own tap. */
  static buzzLengths(buzz: number[]): void {
    if (buzz.join() !== KeyFeedback.buzzes.join()) {
      KeyFeedback.buzzes = buzz;
      KeyFeedback.effects = new Map();
    }
  }

  /** A key pressed, before what it does: its buzz, and the theme's sound for a key of layout `sound=` [layoutSound] and
   *  [kind], else the click. */
  static press(layoutSound: string = '', kind: string = ''): void {
    KeyFeedback.buzz(false);
    if (!feedbackOn(KeyFeedback.sound, KeyFeedback.systemSound)) {
      return;
    }
    const given = ThemeSounds.given(KeyFeedback.fromTheme);
    ThemeSounds.sync(given.length > 0, KeyFeedback.usage(KeyFeedback.sound));
    const choice = keySound(layoutSound, kind, given, ThemeSounds.loaded(), KeyFeedback.percent);
    if (choice.theme && ThemeSounds.play(choice.key, choice.volume)) {
      return;
    }
    const volume = choice.theme ? keySound(layoutSound, kind, [], [], KeyFeedback.percent).volume : choice.volume;
    KeyFeedback.clickFor(KeyFeedback.sound).then((c: Loaded<media.SoundPool> | undefined) => {
      if (c !== undefined) {
        // below 0 the stream's own, as Android's playSoundEffect
        const at: media.PlayParameters | undefined = volume < 0 ? undefined : { leftVolume: volume, rightVolume: volume };
        c.pool.play(c.sound, at).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'click: %{public}s', e.message));
      }
    });
  }

  private static usage(mode: string): audio.StreamUsage {
    return mode === ENABLED ? audio.StreamUsage.STREAM_USAGE_GAME : audio.StreamUsage.STREAM_USAGE_NOTIFICATION;
  }

  /** A long press's keys opening (true), or the finger moving between them. */
  static buzz(longPress: boolean): void {
    if (!feedbackOn(KeyFeedback.haptic, KeyFeedback.systemHaptic)) {
      return;
    }
    // Android's HapticFeedbackConstants.KEYBOARD_TAP and LONG_PRESS; 启用 past the system's switch, as its
    // FLAG_IGNORE_GLOBAL_SETTING
    const usage: vibrator.Usage = KeyFeedback.haptic === ENABLED ? 'physicalFeedback' : 'touch';
    // a device without the effect may throw rather than reject: the key must still type
    try {
      const effect = KeyFeedback.effects.get(longPress) ?? buzzEffect(KeyFeedback.buzzes, longPress, KeyFeedback.sharpOk());
      KeyFeedback.effects.set(longPress, effect);
      vibrator.startVibration(effect, { id: 0, usage: usage }).catch((e: BusinessError) => {
        hilog.debug(DOMAIN, TAG, 'buzz: %{public}s', e.message);
      });
    } catch (e) {
      hilog.debug(DOMAIN, TAG, 'buzz: %{public}s', (e as BusinessError).message);
    }
  }

  // asked once: a device saying it lacks the sharp effect buzzes soft rather than not at all
  private static sharp: boolean | undefined = undefined;

  private static sharpOk(): boolean {
    if (KeyFeedback.sharp === undefined) {
      try {
        KeyFeedback.sharp = vibrator.isSupportEffectSync(vibrator.HapticFeedback.EFFECT_SHARP);
      } catch (e) {
        hilog.debug(DOMAIN, TAG, 'sharp: %{public}s', (e as BusinessError).message);
        KeyFeedback.sharp = true;
      }
    }
    return KeyFeedback.sharp;
  }

  private static clickFor(mode: string): Promise<Loaded<media.SoundPool> | undefined> {
    // no context yet is no failure of the click's: not counted among its tries
    if (KeyFeedback.context === undefined) {
      return Promise.resolve(undefined);
    }
    return keptUnlessNone(KeyFeedback.clicks, mode, () => KeyFeedback.makeClick(KeyFeedback.usage(mode)),
      KeyFeedback.clicksFailed, CLICK_TRIES);
  }

  // the click's raw file stays open while its pool may read it: one per mode for the process
  private static makeClick(usage: audio.StreamUsage): Promise<Loaded<media.SoundPool> | undefined> {
    const context = KeyFeedback.context;
    if (context === undefined) {
      return Promise.resolve(undefined);
    }
    const res = context.resourceManager;
    return loadedOrFreed<media.SoundPool, resourceManager.RawFileDescriptor>(
      () => media.createSoundPool(2, { usage: usage, rendererFlags: 0 }),
      () => res.getRawFdSync(CLICK),
      (pool: media.SoundPool, fd: resourceManager.RawFileDescriptor) => pool.load(fd.fd, fd.offset, fd.length),
      // not closed on a failure: closing goes by the file's name, and the other mode's pool may read the same fd. At most
      // CLICK_TRIES a mode are left open for the process
      () => {},
      (pool: media.SoundPool) => pool.release());
  }
}
