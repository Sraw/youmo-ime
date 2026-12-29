// Where the settings lie: each process's preferences files, the data directory's files for the large texts, and the note of
// the preferences this process once read. SettingsStore (Settings.ets) reads and writes by them.
import { common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { COMMON_WORDS } from './CommonWords';
import { NO_FILE, noFile, unlocked, utf8, writeWhole } from './Files';
import { LayoutFiles, LAYOUTS_DIR } from './Layouts';
import { PHRASES } from './Phrases';
import { RARE_CHARS } from './RareChars';
import { MailFiles } from './WordFiles';
import { WORDS } from './Words';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// the app data group both the app and the extension name, as AGC assigned it to this app (it chooses the id); module.json5
// and the profile must say the same
export const GROUP = 'group.1516753898738609155';
const SEEN_FILE = 'settings-seen.json';
const PROBE_FILE = 'unlocked.probe';
export const VOICE_WRITING = 'voice_writing';
export const PHRASES_GEN = 'custom_phrases_gen';
export const COMMON_WORDS_GEN = 'common_words_gen';
export const RARE_CHARS_GEN = 'rare_chars_gen';
export const WORDS_GEN = 'words_gen';
export const VOICE_WRITING_GEN = 'voice_writing_gen';

// a large text (preferences are for small values): a file of its own in the data directory, written by one process,
// and its generation in that process's preferences; [key] the preferences key it was before (read while the
// generation is 0, a build before the files)
export interface TextFile {
  key: string;
  gen: string;
  file: string;
}

export const PHRASES_FILE: TextFile = { key: PHRASES, gen: PHRASES_GEN, file: 'host/pinyin/customphrase' };
export const COMMON_FILE: TextFile = { key: COMMON_WORDS, gen: COMMON_WORDS_GEN, file: 'host/pinyin/commonwords.txt' };
export const RARE_FILE: TextFile = { key: RARE_CHARS, gen: RARE_CHARS_GEN, file: 'host/pinyin/rarechars.txt' };
export const WORDS_FILE: TextFile = { key: WORDS, gen: WORDS_GEN, file: 'words.json' };
export const VOICE_FILE: TextFile = { key: VOICE_WRITING, gen: VOICE_WRITING_GEN, file: 'host/voice/writing.txt' };

// where a test build before the backups had them, and a layout as `layout-<id>.xml`
const MOVED: string[][] = [['custom_phrases.txt', PHRASES_FILE.file], ['commonwords.txt', COMMON_FILE.file], ['rarechars.txt', RARE_FILE.file]];

export class TextRead {
  gen: number;
  text: string;
  // the file's as it was read ([DataFiles.stamp])
  stamp: string;

  constructor(gen: number, text: string, stamp: string) {
    this.gen = gen;
    this.stamp = stamp;
    this.text = text;
  }
}

export type Getter = (key: string, fallback: preferences.ValueType) => preferences.ValueType;

// one process's preferences files, as @kit.ArkData's: they throw as it does
export interface PrefsFiles {
  // the file's keys: as this process left them, or ([fresh]) as any process last flushed them
  getter(file: string, group: string | undefined, fresh: boolean): Getter;
  // the key put into this process's copy at once, then the whole copy flushed to the file
  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void>;
  // every key this process's copy has
  all(file: string, group: string | undefined): Map<string, preferences.ValueType>;
  // as put, all of them in one flush
  change(file: string, group: string | undefined, puts: [string, preferences.ValueType][], removes: string[]): Promise<void>;
}

export class SystemPrefs implements PrefsFiles {
  private readonly context: common.Context;

  constructor(context: common.Context) {
    this.context = context;
  }

  private static options(file: string, group: string | undefined): preferences.Options {
    return group === undefined ? { name: file } : { name: file, dataGroupId: group };
  }

  getter(file: string, group: string | undefined, fresh: boolean): Getter {
    if (fresh) {
      preferences.removePreferencesFromCacheSync(this.context, SystemPrefs.options(file, group));
    }
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    return (key: string, fallback: preferences.ValueType) => p.getSync(key, fallback);
  }

  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void> {
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    p.putSync(key, value);
    return p.flush();
  }

  all(file: string, group: string | undefined): Map<string, preferences.ValueType> {
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    return new Map<string, preferences.ValueType>(Object.entries(p.getAllSync()) as [string, preferences.ValueType][]);
  }

  change(file: string, group: string | undefined, puts: [string, preferences.ValueType][], removes: string[]): Promise<void> {
    const p = preferences.getPreferencesSync(this.context, SystemPrefs.options(file, group));
    puts.forEach((w: [string, preferences.ValueType]) => p.putSync(w[0], w[1]));
    removes.forEach((key: string) => p.deleteSync(key));
    return p.flush();
  }
}

// the data directory's files (TextFile's), as @kit.CoreFileKit's: they throw as it does
export interface DataFiles extends MailFiles, LayoutFiles {
  // the directory found: [grouped] the data group's, false this process's own (the other process does not see it)
  find(grouped: boolean | undefined): Promise<void>;
  // the file's text; throws where it does not read (not there, the directory not found yet)
  read(name: string): string;
  // what changes with the file, whichever process writes it; throws as [read] does
  stamp(name: string): string;
  // the whole text into a temporary file then renamed over the file, so a read has the old text or the new
  write(name: string, text: string): void;
  // whether the directory is found, so read and write can work
  ready(): boolean;
  // the directory to be found again
  lose(): void;
  // the directory's path, for the engine's library to read and write in; throws where it is not found yet
  home(): string;
}

export class SystemData implements DataFiles {
  private readonly context: common.Context;
  private dir: string | undefined = undefined;
  private finding: Promise<void> | undefined = undefined;

  // the process's own directory: the context's files, or a test's
  private readonly own: string;

  constructor(context: common.Context, own?: string) {
    this.context = context;
    this.own = own ?? context.filesDir;
  }

  find(grouped: boolean | undefined): Promise<void> {
    if (this.dir !== undefined) {
      return Promise.resolve();
    }
    if (grouped === false) {
      this.dir = this.own;
      return Promise.resolve();
    }
    // only an asynchronous one; a failure (before the first unlock) is tried again at the next find
    if (this.finding === undefined) {
      this.finding = this.context.getGroupDir(GROUP).then((dir: string) => {
        if (dir.length === 0) {
          throw new Error('no data group directory');
        }
        this.dir = dir;
        this.moveOld();
      }).finally(() => {
        this.finding = undefined;
      });
    }
    return this.finding;
  }

  // one not moved is tried again by the next process; where the new one is there, the old would come back once that is
  // deleted
  private moveOld(): void {
    try {
      const names = this.list();
      const layouts = names.map((n: string) => [n, /^layout-(.*\.xml)$/.exec(n)?.[1] ?? '']).filter((m: string[]) => m[1].length > 0)
        .map((m: string[]) => [m[0], `${LAYOUTS_DIR}/${m[1]}`]);
      MOVED.concat(layouts).filter((m: string[]) => names.includes(m[0])).forEach((m: string[]) => {
        const to = this.path(m[1]);
        try {
          if (fs.accessSync(to)) {
            fs.unlinkSync(this.path(m[0]));
          } else {
            this.makeParent(to);
            fs.renameSync(this.path(m[0]), to);
          }
        } catch (e) {
          // the other process's move among them
          hilog.warn(DOMAIN, TAG, 'old file: %{public}s', (e as Error).message);
        }
      });
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'old files: %{public}s', (e as Error).message);
    }
  }

  private makeParent(path: string): void {
    const parent = path.substring(0, path.lastIndexOf('/'));
    if (!fs.accessSync(parent)) {
      fs.mkdirSync(parent, true);
    }
  }

  list(dir: string = '.'): string[] {
    try {
      return fs.listFileSync(this.path(dir));
    } catch (e) {
      if (dir !== '.' && noFile(e as Error, () => this.probe())) {
        return [];
      }
      throw e as Error;
    }
  }

  stamp(name: string): string {
    const s = fs.statSync(this.path(name));
    return `${s.ino} ${s.size} ${s.mtime}`;
  }

  remove(name: string): void {
    const path = this.path(name);
    try {
      if (fs.accessSync(path)) {
        fs.unlinkSync(path);
      }
    } catch (e) {
      // the other process deleted it in between
      if (Number((e as BusinessError).code) !== NO_FILE) {
        throw e as Error;
      }
    }
  }

  path(name: string): string {
    if (this.dir === undefined) {
      throw new Error('the data directory is not found yet');
    }
    return `${this.dir}/${name}`;
  }

  ready(): boolean {
    return this.dir !== undefined;
  }

  lose(): void {
    this.dir = undefined;
  }

  home(): string {
    if (this.dir === undefined) {
      throw new Error('the data directory is not found yet');
    }
    return this.dir;
  }

  read(name: string): string {
    return fs.readTextSync(this.path(name));
  }

  probe(): void {
    const path = this.path(PROBE_FILE);
    fs.closeSync(fs.openSync(path, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY));
    try {
      fs.unlinkSync(path);
    } catch (e) {
      // the other process, probing too, deleted it
      hilog.debug(DOMAIN, TAG, 'probe: %{public}s', (e as Error).message);
    }
  }

  write(name: string, text: string): void {
    const path = this.path(name);
    const temp = `${path}.tmp`;
    this.makeParent(path);
    const f = fs.openSync(temp, fs.OpenMode.CREATE | fs.OpenMode.TRUNC | fs.OpenMode.WRITE_ONLY);
    try {
      // short, it would take the place of the whole one
      writeWhole((part: ArrayBuffer) => fs.writeSync(f.fd, part), utf8(text));
      fs.fsyncSync(f.fd);
    } finally {
      fs.closeSync(f);
    }
    fs.renameSync(temp, path);
  }
}

// the preferences files this process once read with something in them, noted in its own sandbox: preferences that fail
// to load read as empty, they do not throw, so one of these that reads empty was not read
export class SeenFiles {
  private readonly files: DataFiles;
  private seen: string[] | undefined = undefined;
  // the note reads, but is no list: written anew
  private broken: boolean = false;
  private readonly putting: Set<string> = new Set();

  // [files] this process's own (DataFiles.find false)
  constructor(files: DataFiles) {
    this.files = files;
  }

  // undefined where the note is there but does not read, or it cannot be told yet whether it is there
  private load(): string[] | undefined {
    if (this.seen === undefined) {
      let text = '[]';
      try {
        text = this.files.read(SEEN_FILE);
      } catch (e) {
        if (!noFile(e as Error, () => this.files.probe())) {
          return undefined;
        }
      }
      try {
        this.seen = JSON.parse(text) as string[];
      } catch (e) {
        this.broken = true;
      }
    }
    return this.seen;
  }

  // false while the note could not be read, so an empty preferences file says nothing (before the first unlock)
  get known(): boolean {
    return this.load() !== undefined || this.broken;
  }

  // the process's own directory is open
  get unlocked(): boolean {
    return unlocked(() => this.files.probe());
  }

  // a file of the data group [group] was read here once
  grouped(group: string): boolean {
    return this.load()?.some((file: string) => file.startsWith(`${group}/`)) ?? false;
  }

  // true also where that cannot be told
  has(file: string): boolean {
    return this.load()?.includes(file) ?? true;
  }

  // [file]'s mark put by this process: not seen until [flushed], as one killed before would leave a good file without it
  markPut(file: string, flushed: Promise<void>): Promise<void> {
    this.putting.add(file);
    return flushed.then(() => {
      this.putting.delete(file);
      this.add(file);
    });
  }

  // one not written is tried again at the next read
  add(file: string): void {
    if (!this.known) {
      return;
    }
    const seen = this.seen ?? [];
    if (seen.includes(file) || this.putting.has(file)) {
      return;
    }
    try {
      const all = seen.concat([file]);
      this.files.write(SEEN_FILE, JSON.stringify(all));
      this.seen = all;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings seen: %{public}s', (e as Error).message);
    }
  }
}
