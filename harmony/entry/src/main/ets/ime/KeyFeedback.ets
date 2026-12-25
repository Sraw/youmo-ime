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
import { keySound, nearestLevel } from 'libyoumo_ohos.so';
import { BUZZ_LEVELS } from '../common/FxSettings';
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

// one way to buzz: a preset by its id (at an intensity, or the effect's own where 0), a transient event (devices with
// HD haptics alone), or a plain length
export class Buzz {
  readonly kind: string;
  readonly id: string;
  readonly intensity: number;
  readonly ms: number;

  constructor(kind: string, id: string, intensity: number, ms: number) {
    this.kind = kind;
    this.id = id;
    this.intensity = intensity;
    this.ms = ms;
  }

  key(): string {
    return `${this.kind}:${this.id}:${this.intensity}:${this.ms}`;
  }
}

export const PRESS = 0;
export const LONG_PRESS = 1;
// a slide reaching its place, the selection moving in a long press's keys
export const TICK = 2;

// Huawei's keyboard effects, not in the SDK: the system keyboard (小艺) plays haptic.grade.normal.strength1-5
const KEYBOARD_SHARP = 'haptic.virtual_keyboard.sharp';
const KEYBOARD_SOFT = 'haptic.virtual_keyboard.soft';
const SHARP = 'haptic.effect.sharp';
const SOFT = 'haptic.effect.soft';
const HARD = 'haptic.effect.hard';

function grade(n: number): Buzz {
  return new Buzz('preset', `haptic.grade.normal.strength${n}`, 0, 0);
}

function preset(id: string, intensity: number = 0): Buzz {
  return new Buzz('preset', id, intensity, 0);
}

// 振动强度's levels (系统默认, 轻, 中, 强): a press's grade, intensity where no grade plays, and length where nothing else does
const GRADES = [3, 2, 3, 5];
const INTENSITIES = [60, 40, 60, 100];
const LENGTHS = [10, 8, 12, 16];
// a long press one level up
const LONG_GRADES = [4, 3, 5, 5];
const LONG_INTENSITIES = [80, 60, 100, 100];

/** The ways [kind] buzzes at 振动强度 [level] (0 系统默认 .. 3 强), the first a device has the one played. Short
 *  transient clicks all, no continuous buzz: on a linear motor that hums. */
export function buzzChain(level: number, kind: number): Buzz[] {
  const l = level >= 0 && level < GRADES.length ? level : 0;
  if (kind === LONG_PRESS) {
    return [grade(LONG_GRADES[l]), preset(SHARP, LONG_INTENSITIES[l]),
      new Buzz('transient', '', LONG_INTENSITIES[l], 0), preset(HARD), new Buzz('time', '', 0, LENGTHS[l] * 2)];
  }
  if (kind === TICK) {
    return [preset(KEYBOARD_SOFT), grade(Math.max(1, GRADES[l] - 1)), preset(SOFT, Math.round(INTENSITIES[l] * 0.6)),
      new Buzz('time', '', 0, Math.round(LENGTHS[l] * 0.6))];
  }
  const own = [grade(GRADES[l]), preset(SHARP, INTENSITIES[l]), new Buzz('transient', '', INTENSITIES[l], 0),
    new Buzz('time', '', 0, LENGTHS[l])];
  return l === 0 ? [preset(KEYBOARD_SHARP)].concat(own) : own;
}

/** The first of [chain] the device can play: a preset it said it has, a transient event where it has HD haptics, a
 *  length; none [bad] (see refused). Undefined where none is. */
export function firstPlayable(chain: Buzz[], has: Map<string, boolean>, hd: boolean, bad: Set<string>): Buzz | undefined {
  return chain.find((b: Buzz) => !bad.has(b.key()) &&
    (b.kind === 'time' || (b.kind === 'transient' && hd) || (b.kind === 'preset' && has.get(b.id) === true)));
}

// the device has no such effect; any other refusal (busy, the system's switch off, the motor's service restarting) may pass
export const NOT_SUPPORTED = 801;
const BUZZ_TRIES = 3;

/** [key] refused with [code]: among [bad] at once where the device lacks it, else after BUZZ_TRIES refusals in a row. */
export function refused(key: string, code: number, tries: Map<string, number>, bad: Set<string>): void {
  const n = code === NOT_SUPPORTED ? Number.POSITIVE_INFINITY : (tries.get(key) ?? 0) + 1;
  tries.set(key, n);
  if (n >= BUZZ_TRIES) {
    bad.add(key);
  }
}

/** A new field: the buzzes refused for a passing reason are tried again, those the device lacks are not. */
export function forgiven(tries: Map<string, number>, bad: Set<string>): void {
  const passing = Array.from(tries.keys()).filter((key: string) => tries.get(key) !== Number.POSITIVE_INFINITY);
  for (const key of passing) {
    tries.delete(key);
    bad.delete(key);
  }
}

export function effectOf(b: Buzz): vibrator.VibrateEffect {
  if (b.kind === 'preset') {
    const p: vibrator.VibratePreset = b.intensity > 0 ?
      { type: 'preset', effectId: b.id, count: 1, intensity: b.intensity } : { type: 'preset', effectId: b.id, count: 1 };
    return p;
  }
  if (b.kind === 'transient') {
    const pattern = new vibrator.VibratorPatternBuilder().addTransientEvent(0, { intensity: b.intensity }).build();
    const made: vibrator.VibrateFromPattern = { type: 'pattern', pattern: pattern };
    return made;
  }
  const time: vibrator.VibrateTime = { type: 'time', duration: b.ms };
  return time;
}

/** The preset ids [level]'s chains ask the device about. */
export function presetIds(level: number): string[] {
  const ids: string[] = [];
  for (const kind of [PRESS, LONG_PRESS, TICK]) {
    for (const b of buzzChain(level, kind)) {
      if (b.kind === 'preset' && !ids.includes(b.id)) {
        ids.push(b.id);
      }
    }
  }
  return ids;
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
  private static animationsOff: boolean = false;
  private static fromTheme: boolean = true;
  private static percent: number = 0;
  // 振动强度's level, from FxSettings.buzz's stored lengths and amplitudes: 0 系统默认 .. 3 强
  private static level: number = 0;
  private static levelSet: boolean = false;
  // what the device said it has, asked once a process for each id; refused buzzes as refused() and forgiven() keep them
  private static readonly has: Map<string, boolean> = new Map();
  private static readonly bad: Set<string> = new Set();
  private static readonly tries: Map<string, number> = new Map();
  private static hd: boolean | undefined = undefined;
  // the click for each mode's stream, made at the first press that plays it
  private static readonly clicks: Map<string, Promise<Loaded<media.SoundPool> | undefined>> = new Map();
  private static readonly clicksFailed: Map<string, number> = new Map();

  /** The system's touch sounds (sound) or touch vibration switch, as read with the settings: 跟随系统 plays by it. */
  static systemOn(sound: boolean): boolean {
    return sound ? KeyFeedback.systemSound : KeyFeedback.systemHaptic;
  }

  /** The system's animations off (动画时长缩放 0), as read with the settings. */
  static systemStill(): boolean {
    return KeyFeedback.animationsOff;
  }

  static setContext(context: common.Context): void {
    KeyFeedback.context = context;
  }

  static set(haptic: string, sound: string): void {
    KeyFeedback.haptic = haptic;
    KeyFeedback.sound = sound;
    forgiven(KeyFeedback.tries, KeyFeedback.bad);
    const context = KeyFeedback.context;
    if (context !== undefined) {
      KeyFeedback.systemHaptic = KeyFeedback.system(context, settings.sound.HAPTIC_FEEDBACK_STATUS, '1') !== '0';
      KeyFeedback.systemSound = KeyFeedback.system(context, settings.sound.SOUND_EFFECTS_STATUS, '0') === '1';
      KeyFeedback.animationsOff = KeyFeedback.system(context, settings.display.ANIMATOR_DURATION_SCALE, '1') === '0';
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
    KeyFeedback.readySounds();
  }

  /** The theme's sounds loading where presses play them, before the first press; cheap when they are. */
  static readySounds(): void {
    ThemeSounds.sync(KeyFeedback.fromTheme && feedbackOn(KeyFeedback.sound, KeyFeedback.systemSound),
      KeyFeedback.usage(KeyFeedback.sound));
  }

  /** 振动强度: [buzz] as FxSettings.buzz, all 0 系统默认; a level's effects asked about now, not at a key. */
  static buzzLengths(buzz: number[]): void {
    const level = Math.max(0, nearestLevel(buzz, BUZZ_LEVELS));
    if (level === KeyFeedback.level && KeyFeedback.levelSet) {
      return;
    }
    KeyFeedback.level = level;
    KeyFeedback.levelSet = true;
    if (KeyFeedback.hd === undefined) {
      try {
        KeyFeedback.hd = vibrator.isHdHapticSupported();
      } catch (e) {
        KeyFeedback.hd = false;
      }
    }
    const asked = presetIds(level).filter((id: string) => !KeyFeedback.has.has(id));
    // undefined: the question refused (the service busy, restarting), not a no: asked again at the next call
    const ask = (id: string): Promise<boolean | undefined> => {
      try {
        return vibrator.isSupportEffect(id).catch((): undefined => undefined);
      } catch (e) {
        return Promise.resolve(undefined);
      }
    };
    Promise.all(asked.map(ask))
      .then((answers: (boolean | undefined)[]) => {
        asked.forEach((id: string, i: number) => {
          const answer = answers[i];
          if (answer === undefined) {
            KeyFeedback.levelSet = false;
          } else {
            KeyFeedback.has.set(id, answer);
          }
        });
        hilog.info(DOMAIN, TAG, 'buzz level %{public}d hd %{public}s has %{public}s', level, `${KeyFeedback.hd}`,
          asked.map((id: string, i: number) => `${id}=${answers[i]}`).join(' '));
      });
  }

  /** A key pressed, before what it does: its buzz, and the theme's sound for a key of layout `sound=` [layoutSound] and
   *  [kind], [own] the file it gives the key alone; else the click. */
  static press(layoutSound: string = '', kind: string = '', own?: string): void {
    KeyFeedback.buzz(false);
    if (!feedbackOn(KeyFeedback.sound, KeyFeedback.systemSound)) {
      return;
    }
    KeyFeedback.readySounds();
    const choice = keySound(ThemeSounds.has(own), layoutSound, kind, ThemeSounds.given(), ThemeSounds.loaded(),
      KeyFeedback.percent);
    if (choice.theme && ThemeSounds.play(choice.own ? own : ThemeSounds.file(choice.key), choice.volume)) {
      return;
    }
    const volume = choice.theme ? keySound(undefined, layoutSound, kind, [], [], KeyFeedback.percent).volume : choice.volume;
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

  /** A long press's keys opening (true), or a key's press (false). */
  static buzz(longPress: boolean): void {
    KeyFeedback.buzzOf(longPress ? LONG_PRESS : PRESS);
  }

  /** A slide reaching its place, the selection moving in a long press's keys. */
  static tick(): void {
    KeyFeedback.buzzOf(TICK);
  }

  /** The pet's touch: a light press whatever 振动强度 is, where keys buzz. */
  static pet(): void {
    if (!feedbackOn(KeyFeedback.haptic, KeyFeedback.systemHaptic)) {
      return;
    }
    KeyFeedback.play(buzzChain(1, PRESS));
  }

  private static buzzOf(kind: number): void {
    if (!feedbackOn(KeyFeedback.haptic, KeyFeedback.systemHaptic)) {
      return;
    }
    KeyFeedback.play(buzzChain(KeyFeedback.level, kind));
  }

  private static play(chain: Buzz[]): void {
    const b = firstPlayable(chain, KeyFeedback.has, KeyFeedback.hd === true, KeyFeedback.bad);
    if (b === undefined) {
      return;
    }
    // 'touch' for every mode: an enabled input method buzzes past the system's switch whatever its usage, and
    // 'unknown' would lose to any buzz under way
    const key = b.key();
    const failed = (e: BusinessError): void => {
      refused(key, e.code, KeyFeedback.tries, KeyFeedback.bad);
      hilog.warn(DOMAIN, TAG, 'buzz %{public}s: %{public}d %{public}s', key, e.code, e.message);
    };
    // a device without the effect may throw rather than reject: the key must still type
    try {
      vibrator.startVibration(effectOf(b), { id: 0, usage: 'touch' })
        .then(() => {
          KeyFeedback.tries.delete(key);
        }, failed);
    } catch (e) {
      failed(e as BusinessError);
    }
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

/** A finger down on what is no key of a scene (a candidate, a button, an entry): felt and heard as a key is, as Android's
 *  CustomGestureView. */
export function pressFeel(e: TouchEvent): void {
  if (e.type === TouchType.Down) {
    KeyFeedback.press();
  }
}
