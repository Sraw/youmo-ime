// The theme's key sounds (Android's ThemeSounds): a pool made at the first press that wants them, a new one when the theme
// or the stream changes, a load for a pool since replaced dropped. Which sound a press plays is the engine's (keySound);
// one not loaded plays the keyboard's click.
import { audio } from '@kit.AudioKit';
import { media } from '@kit.MediaKit';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { ThemeSound } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const MAX_STREAMS = 4;

class Pool {
  readonly pool: media.SoundPool;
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
  private static read: () => ThemeSound[] = () => [];
  private static sounds: ThemeSound[] | undefined = undefined;
  private static wanted: string = '';
  private static current: Pool | undefined = undefined;
  // counted per change: a pool built for an earlier ask is not the one wanted now
  private static asked: number = 0;

  /** The theme drawn now: its key and how to read its sounds. */
  static use(theme: string, read: () => ThemeSound[]): void {
    if (theme !== ThemeSounds.theme) {
      ThemeSounds.theme = theme;
      ThemeSounds.read = read;
      ThemeSounds.sounds = undefined;
    }
  }

  /** The classes the theme gives a sound, loaded or not; none where not [wanted]. */
  static given(wanted: boolean): string[] {
    if (!wanted) {
      return [];
    }
    if (ThemeSounds.sounds === undefined) {
      try {
        ThemeSounds.sounds = ThemeSounds.read();
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme sounds: %{public}s', (e as Error).message);
        ThemeSounds.sounds = [];
      }
    }
    return ThemeSounds.sounds.map((s: ThemeSound) => s.key);
  }

  static loaded(): string[] {
    return Array.from(ThemeSounds.current?.ids.keys() ?? []);
  }

  /** Cheap when unchanged, called per press: the pool for the theme's sounds on [usage]'s stream, or none. */
  static sync(wanted: boolean, usage: audio.StreamUsage): void {
    const sounds = wanted ? ThemeSounds.sounds ?? [] : [];
    const key = sounds.length === 0 ? '' : `${ThemeSounds.theme}#${usage}`;
    if (key === ThemeSounds.wanted) {
      return;
    }
    ThemeSounds.wanted = key;
    const n = ++ThemeSounds.asked;
    ThemeSounds.drop();
    if (key.length > 0) {
      ThemeSounds.build(n, sounds.filter((s: ThemeSound) => s.ok), usage);
    }
  }

  /** False where not loaded (the caller plays the click). */
  static play(key: string, volume: number): boolean {
    const p = ThemeSounds.current;
    const id = p?.ids.get(key);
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
      hilog.info(DOMAIN, TAG, 'theme sounds: %{public}s', Array.from(p.ids.keys()).sort().join(','));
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

  private static async build(n: number, sounds: ThemeSound[], usage: audio.StreamUsage): Promise<void> {
    if (sounds.length === 0) {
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
      const key = pending.get(id);
      if (key === undefined) {
        done.add(id);
      } else if (ThemeSounds.current === p) {
        p.ids.set(key, id);
        ThemeSounds.told(p, sounds.length);
      }
    });
    for (const s of sounds) {
      // a pool dropped meanwhile closes the files it has, not one opened after
      if (ThemeSounds.current !== p) {
        return;
      }
      try {
        const f = fileIo.openSync(s.path, fileIo.OpenMode.READ_ONLY);
        p.fds.push(f.fd);
        const id = await made.load(f.fd, 0, fileIo.statSync(f.fd).size);
        pending.set(id, s.key);
        if (done.has(id) && ThemeSounds.current === p) {
          p.ids.set(s.key, id);
          ThemeSounds.told(p, sounds.length);
        }
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'theme sound %{public}s: %{public}s', s.key, (e as Error).message);
      }
    }
  }
}
