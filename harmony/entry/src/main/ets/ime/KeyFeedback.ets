// Android's InputFeedbacks: a key's buzz and click, each by its 跟随系统设置 / 启用 / 禁用. 跟随系统设置 goes by the
// system's haptic-feedback and touch-sound switches, as Android's by its own.
import { common } from '@kit.AbilityKit';
import { BusinessError, settings } from '@kit.BasicServicesKit';
import { vibrator } from '@kit.SensorServiceKit';
import { audio } from '@kit.AudioKit';
import { media } from '@kit.MediaKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ENABLED, FOLLOWING_SYSTEM } from '../common/Settings';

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

// a click that failed this often is not tried again in this process
const CLICK_TRIES = 3;

export class KeyFeedback {
  private static haptic: string = FOLLOWING_SYSTEM;
  private static sound: string = FOLLOWING_SYSTEM;
  private static context: common.Context | undefined = undefined;
  // the system's switches, read with the settings at each field
  private static systemHaptic: boolean = false;
  private static systemSound: boolean = false;
  // the click for each mode's stream, made at the first press that plays it
  private static readonly clicks: Map<string, Promise<Loaded<media.SoundPool> | undefined>> = new Map();
  private static readonly clicksFailed: Map<string, number> = new Map();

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

  /** A key pressed, before what it does: its buzz and click. */
  static press(): void {
    KeyFeedback.buzz(false);
    if (feedbackOn(KeyFeedback.sound, KeyFeedback.systemSound)) {
      KeyFeedback.clickFor(KeyFeedback.sound).then((c: Loaded<media.SoundPool> | undefined) => {
        if (c !== undefined) {
          c.pool.play(c.sound).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'click: %{public}s', e.message));
        }
      });
    }
  }

  /** A long press's keys opening (true), or the finger moving between them. */
  static buzz(longPress: boolean): void {
    if (!feedbackOn(KeyFeedback.haptic, KeyFeedback.systemHaptic)) {
      return;
    }
    // Android's HapticFeedbackConstants.KEYBOARD_TAP and LONG_PRESS; 启用 past the system's switch, as its
    // FLAG_IGNORE_GLOBAL_SETTING
    const effect: vibrator.VibratePreset = {
      type: 'preset', effectId: longPress ? vibrator.HapticFeedback.EFFECT_HARD : vibrator.HapticFeedback.EFFECT_SOFT,
      count: 1
    };
    const usage: vibrator.Usage = KeyFeedback.haptic === ENABLED ? 'physicalFeedback' : 'touch';
    // a device without the effect may throw rather than reject: the key must still type
    try {
      vibrator.startVibration(effect, { id: 0, usage: usage }).catch((e: BusinessError) => {
        hilog.debug(DOMAIN, TAG, 'buzz: %{public}s', e.message);
      });
    } catch (e) {
      hilog.debug(DOMAIN, TAG, 'buzz: %{public}s', (e as BusinessError).message);
    }
  }

  private static clickFor(mode: string): Promise<Loaded<media.SoundPool> | undefined> {
    // no context yet is no failure of the click's: not counted among its tries
    if (KeyFeedback.context === undefined) {
      return Promise.resolve(undefined);
    }
    return keptUnlessNone(KeyFeedback.clicks, mode, () => KeyFeedback.makeClick(mode === ENABLED ?
      audio.StreamUsage.STREAM_USAGE_GAME : audio.StreamUsage.STREAM_USAGE_NOTIFICATION), KeyFeedback.clicksFailed,
      CLICK_TRIES);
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
      // not closed on a failure: closing goes by the file's name, and the other mode's pool may read the same fd
      () => {},
      (pool: media.SoundPool) => pool.release());
  }
}
