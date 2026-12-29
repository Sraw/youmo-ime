// The theme the keyboard draws for the settings: a built-in's, or one of the data directory's packs, which the app alone
// writes (pages/Themes.ets); youmo-themes chooses (`themeShown`) and guards (Android's PackDrawGuard: a pack the keyboard
// twice did not live to draw is not drawn again, and the app says so).
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  settleThemes, stoppedThemes, ThemeGuard, themeKeyName, ThemeShown, themeShown, ThemeSlots, ThemeVersions, themeVersions
} from 'libyoumo_ohos.so';
import { DARK_THEME, LIGHT_THEME, NORMAL_THEME, Settings, SettingsStore, ThemeChoice, themePuts } from './Settings';

// in the data directory: the imported packs, and Android's built-in ones unpacked, each a directory under its id
export const THEMES_DIR = 'themes';
export const BUILT_IN_DIR = 'builtin-themes';
// a setting's imported theme is `user:<id>`, as a backup restores it
export const USER = 'user:';

export interface ThemeDisk {
  // undefined where it is not there, or does not read now
  read(name: string): string | undefined;
  path(name: string): string;
  // false while the directory is not found: nothing there says anything
  ready(): boolean;
}

// the data directory's, both processes' once they find it
export class SystemThemes implements ThemeDisk {
  private readonly store: () => SettingsStore | undefined;

  constructor(store: () => SettingsStore | undefined) {
    this.store = store;
  }

  path(name: string): string {
    const store = this.store();
    if (store === undefined) {
      throw new Error('no settings yet');
    }
    return store.dataFiles.path(name);
  }

  read(name: string): string | undefined {
    try {
      return fs.readTextSync(this.path(name));
    } catch (e) {
      return undefined;
    }
  }

  ready(): boolean {
    return this.store()?.dataReady ?? false;
  }
}


export class DrawnTheme {
  readonly name: string;
  readonly dark: boolean;
  // the pack's directory, '' for a built-in theme the engine has
  readonly dir: string;
  // another for a reimport of the same name
  readonly key: string;

  constructor(name: string, dark: boolean, dir: string, key: string) {
    this.name = name;
    this.dark = dark;
    this.dir = dir;
    this.key = key;
  }
}

// a keyboard's guard of the packs it draws (ThemeGuard)
export interface DrawGuard {
  begin(key: string, landscape: boolean): boolean;
  drew(): void;
  hidden(): boolean;
  stopped(key: string): boolean;
}

// youmo-themes' doors, each with the data directory
export interface ThemeDoors {
  shown(home: string, slots: ThemeSlots, systemDark: boolean): ThemeShown;
  // picture: of the packs' moving pictures
  guard(home: string, picture: boolean): DrawGuard;
  stopped(home: string): string[];
  settle(home: string, keys: string[]): void;
  keyName(key: string): string;
  versions(text: string): ThemeVersions | null;
}

class NativeDoors implements ThemeDoors {
  shown(home: string, slots: ThemeSlots, systemDark: boolean): ThemeShown {
    return themeShown(home, slots, systemDark);
  }

  guard(home: string, picture: boolean): DrawGuard {
    return new ThemeGuard(home, picture);
  }

  stopped(home: string): string[] {
    return stoppedThemes(home);
  }

  settle(home: string, keys: string[]): void {
    settleThemes(home, keys);
  }

  keyName(key: string): string {
    return themeKeyName(key);
  }

  versions(text: string): ThemeVersions | null {
    return themeVersions(text);
  }
}

export const NATIVE: ThemeDoors = new NativeDoors();

function slotsOf(s: Settings): ThemeSlots {
  return { follow: s.followDark, light: s.lightTheme.value(), dark: s.darkTheme.value(), normal: s.normalTheme.value(),
    lightKept: s.lightKept, darkKept: s.darkKept, normalKept: s.normalKept };
}

// the app's: the settings on the themes the keyboard stopped drawing back to the default; what the user is told, '' for
// nothing. The list goes only once they are written: a theme still chosen would be drawn again
export function settleStopped(disk: ThemeDisk, s: Settings, nameOf: (choice: ThemeChoice) => string,
  change: (puts: [string, string | boolean][]) => Promise<void>, doors: ThemeDoors = NATIVE): string {
  const home = disk.ready() && s.appOk ? disk.path('.') : '';
  const keys = home.length > 0 ? doors.stopped(home) : [];
  if (keys.length === 0) {
    return '';
  }
  const names = keys.map((k: string) => doors.keyName(k));
  const slots: [string, ThemeChoice, string][] =
    [[NORMAL_THEME, s.normalTheme, 'pixel#dark'], [LIGHT_THEME, s.lightTheme, 'pixel#light'], [DARK_THEME, s.darkTheme, 'pixel#dark']];
  const puts = slots.filter((t) => t[1].pack.length > 0 && names.includes(t[1].name)).flatMap((t) => themePuts(t[0], t[2]));
  (puts.length > 0 ? change(puts) : Promise.resolve())
    .then(() => doors.settle(home, keys))
    .catch((e: Error) => hilog.warn(0x5970, 'youmo', 'theme reset: %{public}s', e.message));
  const said = names.map((n: string) => nameOf(new ThemeChoice(n, false, n)));
  return `主题 ${said.join('、')} 上次显示时出错，已换回默认主题`;
}

function dirOf(name: string): string {
  return name.startsWith(USER) ? `${THEMES_DIR}/${name.substring(USER.length)}` : `${BUILT_IN_DIR}/${name}`;
}

export class ThemeShelf {
  private readonly disk: ThemeDisk;
  private readonly doors: ThemeDoors;
  private readonly keyboard: boolean;
  // the packs' names by their theme.xml: read once
  private readonly read: Map<string, ThemeVersions | null> = new Map();
  private made: DrawGuard | undefined = undefined;
  private madePicture: DrawGuard | undefined = undefined;

  // [keyboard] false in the app, where a mark is of a keyboard that may be drawing now
  constructor(disk: ThemeDisk, keyboard: boolean, doors: ThemeDoors = NATIVE) {
    this.disk = disk;
    this.keyboard = keyboard;
    this.doors = doors;
  }

  // made once the data directory is found: a mark there before is of a keyboard that ended drawing
  private guard(): DrawGuard | undefined {
    if (this.made === undefined && this.keyboard && this.disk.ready()) {
      this.made = this.doors.guard(this.disk.path('.'), false);
    }
    return this.made;
  }

  /** The moving pictures', undefined while the data directory is not found. */
  pictureGuard(): DrawGuard | undefined {
    if (this.madePicture === undefined && this.keyboard && this.disk.ready()) {
      this.madePicture = this.doors.guard(this.disk.path('.'), true);
    }
    return this.madePicture;
  }

  of(s: Settings, systemDark: boolean): DrawnTheme {
    if (!this.disk.ready()) {
      // no pack read yet: the engine's own themes alone
      const choice = s.themeFor(systemDark);
      return choice.pack.length === 0 ? new DrawnTheme(choice.name, choice.dark, '', choice.name) :
        new DrawnTheme('pixel', choice.dark, '', 'pixel');
    }
    // the guard first: the mark it finds can stop the theme the settings show
    this.guard();
    const shown = this.doors.shown(this.disk.path('.'), slotsOf(s), systemDark);
    return new DrawnTheme(shown.name, shown.dark, shown.dir, shown.key.length > 0 ? shown.key : shown.name);
  }

  // as the user reads it
  label(choice: ThemeChoice): string {
    const name = choice.pack.length === 0 || !this.disk.ready() ? undefined : this.versionsOf(choice.name)?.name;
    return name === undefined ? choice.label() : choice.name.startsWith(USER) || choice.pack === choice.name ? name :
      `${name}（${choice.dark ? '深色' : '浅色'}）`;
  }

  private versionsOf(name: string): ThemeVersions | undefined {
    const text = this.disk.read(`${dirOf(name)}/theme.xml`);
    if (text === undefined) {
      return undefined;
    }
    let v = this.read.get(text);
    if (v === undefined) {
      v = this.doors.versions(text);
      this.read.set(text, v);
    }
    return v === null ? undefined : v;
  }

  // before the pack's files are read and drawn, the screen turned or not; true where its frame is to be waited for,
  // then [done]
  begin(theme: DrawnTheme, landscape: boolean): boolean {
    if (theme.dir.length === 0) {
      this.done(false);
      return false;
    }
    return this.guard()?.begin(theme.key, landscape) ?? false;
  }

  // [shown]: its frame is drawn, and the pack is trusted that way while this process lives; else hidden first
  done(shown: boolean): void {
    if (shown) {
      this.guard()?.drew();
    } else {
      this.guard()?.hidden();
    }
  }
}
