// The theme's key sounds (Android's ThemeSounds): a pool made after the theme is drawn where they are wanted, each file
// loaded once and read off the UI thread, a new pool when the theme or the stream changes, a load for one since replaced
// dropped. Which sound a press plays is the engine's (keySound); one not loaded plays the keyboard's click.
import { audio } from '@kit.AudioKit';
import { media } from '@kit.MediaKit';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ThemeSound } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAX_STREAMS = 4;
// ThemeSound.key of a file of single keys (sound_key.rs SINGLE)
const SINGLE = 'keys';

class Pool {
  readonly pool: media.SoundPool;
  // by file
  readonly ids: Map<string, number> = new Map();
  // open while the pool may read them
  readonly fds: number[] = [];

  constructor(pool: media.SoundPool) {
    this.pool = pool;
  }
}

export class ThemeSounds {
  // the theme's identity and its sounds, read only once they are wanted
  private static theme: string = '';
  private static read: () => Promise<ThemeSound[]> = async () => [];
  private static sounds: Promise<ThemeSound[]> | undefined = undefined;
  // the wanted theme's files by class, and those of single keys
  private static classes: Map<string, string> = new Map();
  private static own: Set<string> = new Set();
  private static wanted: string = '';
  private static current: Pool | undefined = undefined;
  // counted per change: a pool built for an earlier ask is not the one wanted now
  private static asked: number = 0;

  /** The theme drawn now: its key and how to read its sounds. */
  static use(theme: string, read: () => Promise<ThemeSound[]>): void {
    if (theme !== ThemeSounds.theme) {
      ThemeSounds.theme = theme;
      ThemeSounds.read = read;
      ThemeSounds.sounds = undefined;
    }
  }

  private static async readOnce(): Promise<ThemeSound[]> {
    try {
      ThemeSounds.sounds ??= ThemeSounds.read();
      return await ThemeSounds.sounds;
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'theme sounds: %{public}s', (e as Error).message);
      return [];
    }
  }

  /** The classes the theme gives a sound, loaded or not; none where not wanted, or not yet read. */
  static given(): string[] {
    return Array.from(ThemeSounds.classes.keys());
  }

  static loaded(): string[] {
    return ThemeSounds.given().filter((key: string) => ThemeSounds.current?.ids.has(ThemeSounds.classes.get(key) ?? ''));
  }

  /** Whether [file], a key's own, is loaded; undefined where the theme gives none such, or it is not wanted. */
  static has(file: string | undefined): boolean | undefined {
    return file !== undefined && ThemeSounds.own.has(file) ? ThemeSounds.current?.ids.has(file) === true : undefined;
  }

  static file(key: string): string | undefined {
    return ThemeSounds.classes.get(key);
  }

  /** Cheap when unchanged, called per press: a pool for the theme's sounds on [usage]'s stream, or none. */
  static sync(wanted: boolean, usage: audio.StreamUsage): void {
    const key = wanted && ThemeSounds.theme.length > 0 ? `${ThemeSounds.theme}#${usage}` : '';
    if (key === ThemeSounds.wanted) {
      return;
    }
    ThemeSounds.wanted = key;
    const n = ++ThemeSounds.asked;
    ThemeSounds.drop();
    ThemeSounds.classes = new Map();
    ThemeSounds.own = new Set();
    if (key.length > 0) {
      ThemeSounds.build(n, usage);
    }
  }

  /** False where not loaded (the caller plays the click). */
  static play(file: string | undefined, volume: number): boolean {
    const p = ThemeSounds.current;
    const id = p?.ids.get(file ?? '');
    if (p === undefined || id === undefined) {
      return false;
    }
    p.pool.play(id, { leftVolume: volume, rightVolume: volume })
      .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'theme sound: %{public}s', e.message));
    return true;
  }

  // once all are in: what uat reads to know they play
  private static told(p: Pool, all: number): void {
    if (p.ids.size === all) {
      const single = Array.from(ThemeSounds.own).filter((f: string) => p.ids.has(f)).length;
      hilog.info(DOMAIN, TAG, 'theme sounds: %{public}s%{public}s', ThemeSounds.loaded().sort().join(','),
        single > 0 ? ` keys=${single}` : '');
    }
  }

  private static drop(): void {
    const p = ThemeSounds.current;
    ThemeSounds.current = undefined;
    if (p !== undefined) {
      p.pool.release().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'theme sounds: %{public}s', e.message))
        .finally(() => p.fds.forEach((fd: number) => ThemeSounds.close(fd)));
    }
  }

  private static close(fd: number): void {
    try {
      fileIo.closeSync(fd);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'theme sound file: %{public}s', (e as Error).message);
    }
  }

  private static async build(n: number, usage: audio.StreamUsage): Promise<void> {
    const sounds = await ThemeSounds.readOnce();
    if (n !== ThemeSounds.asked) {
      return;
    }
    for (const s of sounds) {
      if (s.key === SINGLE) {
        ThemeSounds.own.add(s.path);
      } else {
        ThemeSounds.classes.set(s.key, s.path);
      }
    }
    const files = Array.from(new Set(sounds.filter((s: ThemeSound) => s.ok).map((s: ThemeSound) => s.path)));
    if (files.length === 0) {
      return;
    }
    let made: media.SoundPool | undefined = undefined;
    try {
      made = await media.createSoundPool(MAX_STREAMS, { usage: usage, rendererFlags: 0 });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'theme sounds: %{public}s', (e as Error).message);
      return;
    }
    const p = new Pool(made);
    if (n !== ThemeSounds.asked) {
      made.release().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'theme sounds: %{public}s', e.message));
      return;
    }
    ThemeSounds.current = p;
    const pending: Map<number, string> = new Map();
    // one may finish before its load's promise is seen
    const done: Set<number> = new Set();
    made.on('loadComplete', (id: number) => {
      const file = pending.get(id);
      if (file === undefined) {
        done.add(id);
      } else if (ThemeSounds.current === p) {
        p.ids.set(file, id);
        ThemeSounds.told(p, files.length);
      }
    });
    for (const file of files) {
      // a pool dropped meanwhile closes the files it has, not one opened after
      if (ThemeSounds.current !== p) {
        return;
      }
      try {
        const f = await fileIo.open(file, fileIo.OpenMode.READ_ONLY);
        if (ThemeSounds.current !== p) {
          ThemeSounds.close(f.fd);
          return;
        }
        p.fds.push(f.fd);
        const id = await made.load(f.fd, 0, fileIo.statSync(f.fd).size);
        pending.set(id, file);
        if (done.has(id) && ThemeSounds.current === p) {
          p.ids.set(file, id);
          ThemeSounds.told(p, files.length);
        }
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme sound %{public}s: %{public}s', file.substring(file.lastIndexOf('/') + 1), (e as Error).message);
      }
    }
  }
}
