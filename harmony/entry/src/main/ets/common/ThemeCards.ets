// 主题's cards, as Android's ThemeListAdapter lists them.
import type { ThemePack, ThemePacks } from 'libyoumo_ohos.so';
import { USER } from './DrawnTheme';
import { BuiltinTheme, Settings, ThemeChoice, THEMES } from './Settings';

// Android's built-in packs (BuiltinPacks.FILES), in its order
export const BUILT_IN: string[] = ['jianlan', 'chengfeng', 'suya', 'qingxin', 'mohui', 'liquid-glass', 'neon-cyber', 'tianqing', 'keycap', 'cream',
  'paper', 'dopamine'];

// a theme as a card: its light and dark version one card
export class ThemeCard {
  // as a setting names it, without its version
  readonly name: string;
  readonly label: string;
  readonly light: boolean;
  readonly dark: boolean;
  // '' for one in the HAP
  readonly dir: string;
  readonly info: string;
  readonly preview: string;
  readonly stamp: number;

  constructor(name: string, label: string, light: boolean, dark: boolean, dir: string, info: string, preview: string, stamp: number) {
    this.name = name;
    this.label = label;
    this.light = light;
    this.dark = dark;
    this.dir = dir;
    this.info = info;
    this.preview = preview;
    this.stamp = stamp;
  }

  // imported, so deleted too
  get own(): boolean {
    return this.name.startsWith(USER);
  }

  get paired(): boolean {
    return this.light && this.dark;
  }

  // the version the settings show it in, being the one they choose
  shownDark(s: Settings, systemDark: boolean): boolean {
    return !this.paired ? this.dark : this.own && !s.keptFor(systemDark) ? systemDark : s.themeFor(systemDark).dark;
  }

  // the version its card starts at: the one in use, else the system's mode's
  startDark(s: Settings, systemDark: boolean): boolean {
    return this.paired && (s.followDark || s.normalTheme.name !== this.name) ? systemDark : this.shownDark(s, systemDark);
  }

  choice(dark: boolean): ThemeChoice {
    if (this.dir.length === 0) {
      return new ThemeChoice(this.name, dark);
    }
    return new ThemeChoice(this.name, dark, this.paired ? `${this.name}#${dark ? 'dark' : 'light'}` : this.name);
  }
}

// ThemeManager.getAllThemes' order: the imported ones, then the app's
export function cardsOf(own: ThemePacks, ownDir: string, builtIn: ThemePacks, builtInDir: string): ThemeCard[] {
  const card = (t: ThemePack, dir: string, prefix: string): ThemeCard =>
    new ThemeCard(prefix + t.id, t.name, t.light, t.dark, `${dir}/${t.id}`, t.info, t.preview ?? '', t.stamp);
  const packs = builtIn.packs.filter((t: ThemePack) => BUILT_IN.includes(t.id))
    .sort((a: ThemePack, b: ThemePack) => BUILT_IN.indexOf(a.id) - BUILT_IN.indexOf(b.id));
  return own.packs.map((t: ThemePack) => card(t, ownDir, USER)).concat(
    THEMES.map((t: BuiltinTheme) => new ThemeCard(t.name, t.label, t.light, t.dark, '', '', '', 0)),
    packs.map((t: ThemePack) => card(t, builtInDir, '')));
}

/** A theme's file name to save it as, from its label: what no file name may hold made _. */
// a theme setting's choice, and beside it whether that names a version (youmo_themes::kept)
export function themePuts(slot: string, value: string): [string, string | boolean][] {
  return [[`${slot}_kept`, value.endsWith('#light') || value.endsWith('#dark')], [slot, value]];
}

export function themeExportName(name: string): string {
  const safe = name.replace(/[\/\\:]/g, '_').trim().replace(/^\.+|\.+$/g, '');
  return `${safe.length > 0 ? safe : 'theme'}.theme`;
}
