import { describe, expect, it } from '@ohos/hypium';
import type { ThemePack, ThemePacks, ThemeShown, ThemeSlots, ThemeVersions } from 'libyoumo_ohos.so';
import { DrawGuard, settleStopped, ThemeDisk, ThemeDoors, ThemeShelf } from '../main/ets/common/DrawnTheme';
import { DARK_THEME, LIGHT_THEME, NORMAL_THEME, Settings, ThemeChoice, themePuts } from '../main/ets/common/Settings';
import { listsToDraw } from '../main/ets/common/TrialLists';
import { cardsOf, ThemeCard, themeExportName } from '../main/ets/common/ThemeCards';

const FALLBACK = new ThemeChoice('pixel', true);

class Disk implements ThemeDisk {
  readonly files: Map<string, string> = new Map();
  there: boolean = true;

  read(name: string): string | undefined {
    return this.files.get(name);
  }

  path(name: string): string {
    return `/group/${name}`;
  }

  ready(): boolean {
    return this.there;
  }
}

class Guard implements DrawGuard {
  private readonly asked: string[];

  constructor(asked: string[]) {
    this.asked = asked;
  }

  begin(key: string, landscape: boolean): boolean {
    this.asked.push(`begin ${key} ${landscape}`);
    return true;
  }

  drew(): void {
    this.asked.push('drew');
  }

  hidden(): boolean {
    this.asked.push('hidden');
    return false;
  }

  stopped(_key: string): boolean {
    return false;
  }
}

// what youmo-themes was asked, and what it answers
class Doors implements ThemeDoors {
  readonly asked: string[] = [];
  readonly kept: string[] = [];
  answer: ThemeShown = { name: 'pixel', dark: false, dir: '', key: '' };
  stops: string[] = [];
  guards: number = 0;

  shown(home: string, slots: ThemeSlots, systemDark: boolean): ThemeShown {
    this.asked.push(`${home} ${slots.follow} ${slots.light} ${slots.dark} ${slots.normal} ${systemDark}`);
    this.kept.push([slots.lightKept, slots.darkKept, slots.normalKept].join());
    return this.answer;
  }

  guard(home: string, picture: boolean): DrawGuard {
    this.guards++;
    this.asked.push(`${picture ? 'picture guard' : 'guard'} ${home}`);
    return new Guard(this.asked);
  }

  stopped(home: string): string[] {
    return this.stops;
  }

  settle(home: string, keys: string[]): void {
    this.asked.push(`settle ${keys.join(',')}`);
    this.stops = this.stops.filter((k: string) => !keys.includes(k));
  }

  keyName(key: string): string {
    return key.substring(0, key.lastIndexOf('@'));
  }

  versions(text: string): ThemeVersions | null {
    return text === 'broken' ? null : { name: `名 ${text}`, light: text.includes('light'), dark: text.includes('dark') };
  }
}

function pack(id: string, name: string, light: boolean, dark: boolean): ThemePack {
  return { id: id, name: name, light: light, dark: dark, stamp: 5, info: '' };
}

function settings(light: string, dark: string, normal: string): Settings {
  const s = new Settings();
  s.appOk = true;
  s.lightTheme = ThemeChoice.of(light, FALLBACK);
  s.darkTheme = ThemeChoice.of(dark, FALLBACK);
  s.normalTheme = ThemeChoice.of(normal, FALLBACK);
  return s;
}

export default function themesTest() {
  describe('Themes', () => {
    it('a_trial_draws_each_long_press_list_once', 0, () => {
      const lists = (caps: boolean, semicolon: boolean): string[][] =>
        [[], ['1', '!'], caps ? ['A', 'À'] : ['a', 'à'], semicolon ? [';', ':'] : ['1', '!']];
      expect(listsToDraw(lists).map((l: string[]) => l.join('')).join()).assertEqual('1!,aà,;:,AÀ');
    });

    it('the_settings_are_told_to_youmo_themes_as_they_are_written', 0, () => {
      const doors = new Doors();
      doors.answer = { name: 'user:zhi', dark: true, dir: '/group/./themes/zhi', key: 'user:zhi@3' };
      const s = settings('user:zhi#light', 'cream', 'suya#dark');
      const t = new ThemeShelf(new Disk(), true, doors).of(s, true);
      expect(`${t.name} ${t.dark} ${t.dir} ${t.key}`).assertEqual('user:zhi true /group/./themes/zhi user:zhi@3');
      expect(doors.asked.find((a: string) => a.startsWith('/'))).assertEqual(`/group/. ${s.followDark} user:zhi#light cream suya#dark true`);
      s.normalKept = true;
      new ThemeShelf(new Disk(), true, doors).of(s, true);
      expect(doors.kept.join(' ')).assertEqual('false,false,false false,false,true');
      // one the engine has is keyed by its name
      doors.answer = { name: 'material', dark: false, dir: '', key: '' };
      expect(new ThemeShelf(new Disk(), true, doors).of(s, false).key).assertEqual('material');
    });

    it('an_imported_pairs_card_shows_the_version_chosen', 0, () => {
      const card = (name: string, dir: string): ThemeCard => new ThemeCard(name, '', true, true, dir, '', '', 0);
      const pair = card('user:zhi', '/t/zhi');
      const s = settings('user:zhi#light', 'user:zhi#dark', 'user:zhi#dark');
      s.followDark = false;
      // chosen by 0.8.0: it follows the system
      expect(pair.startDark(s, false)).assertFalse();
      expect(pair.shownDark(s, false)).assertFalse();
      s.normalKept = true;
      expect(pair.startDark(s, false)).assertTrue();
      expect(pair.shownDark(s, false)).assertTrue();
      // one not in use starts at the system's
      expect(card('user:other', '/t/other').startDark(s, false)).assertFalse();
      s.followDark = true;
      expect(pair.startDark(s, false)).assertFalse();
      expect(pair.shownDark(s, true)).assertTrue();
    });

    it('a_theme_chosen_says_whether_it_names_a_version', 0, () => {
      expect(themePuts(NORMAL_THEME, 'user:zhi#dark').map((p) => p.join('=')).join(' '))
        .assertEqual('normal_mode_theme_kept=true normal_mode_theme=user:zhi#dark');
      expect(themePuts(NORMAL_THEME, 'user:zhi')[0][1]).assertFalse();
    });

    it('before_the_data_directory_is_found_only_the_engines_own_themes_are_drawn', 0, () => {
      const doors = new Doors();
      const disk = new Disk();
      disk.there = false;
      const shelf = new ThemeShelf(disk, true, doors);
      const s = settings('material#light', 'user:a', 'material#light');
      s.followDark = true;
      expect(shelf.of(s, false).key).assertEqual('material');
      expect(shelf.of(s, true).key).assertEqual('pixel');
      expect(doors.asked.length).assertEqual(0);
      expect(shelf.begin(shelf.of(s, true), false)).assertFalse();
      expect(doors.guards).assertEqual(0);
    });

    it('the_keyboard_guards_a_pack_upright_and_turned_and_the_app_never', 0, () => {
      const doors = new Doors();
      doors.answer = { name: 'cream', dark: false, dir: '/group/./builtin-themes/cream', key: 'cream@4' };
      const disk = new Disk();
      disk.there = false;
      const keyboard = new ThemeShelf(disk, true, doors);
      const theme = keyboard.of(settings('cream', 'cream', 'cream'), false);
      // a guard made before the directory is found would read no mark
      expect(keyboard.begin(theme, false)).assertFalse();
      disk.there = true;
      const pack = keyboard.of(settings('cream', 'cream', 'cream'), false);
      expect(keyboard.begin(pack, true)).assertTrue();
      keyboard.done(true);
      keyboard.done(false);
      // made once a process
      expect(keyboard.begin(keyboard.of(new Settings(), false), false)).assertTrue();
      expect(doors.asked.filter((a: string) => !a.startsWith('/')).join(';'))
        .assertEqual('guard /group/.;begin cream@4 true;drew;hidden;begin cream@4 false');
      const app = new ThemeShelf(disk, false, doors);
      expect(app.begin(pack, false)).assertFalse();
      expect(doors.guards).assertEqual(1);
      // the engine's own theme: nothing begun, anything begun before hidden
      doors.answer = { name: 'pixel', dark: false, dir: '', key: '' };
      expect(keyboard.begin(keyboard.of(new Settings(), false), false)).assertFalse();
      expect(doors.asked[doors.asked.length - 1]).assertEqual('hidden');
    });

    it('the_moving_pictures_have_a_guard_of_their_own_made_once_in_the_keyboard_alone', 0, () => {
      const doors = new Doors();
      const disk = new Disk();
      disk.there = false;
      const keyboard = new ThemeShelf(disk, true, doors);
      expect(keyboard.pictureGuard()).assertUndefined();
      disk.there = true;
      keyboard.pictureGuard()?.begin('a', false);
      keyboard.pictureGuard()?.hidden();
      expect(new ThemeShelf(disk, false, doors).pictureGuard()).assertUndefined();
      expect(doors.asked.join(';')).assertEqual('picture guard /group/.;begin a false;hidden');
    });

    it('the_keyboards_guard_reads_its_mark_before_the_theme_is_chosen', 0, () => {
      const doors = new Doors();
      new ThemeShelf(new Disk(), true, doors).of(settings('cream', 'cream', 'cream'), false);
      // a theme the mark stops is not chosen once more, to end a third keyboard
      expect(doors.asked[0]).assertEqual('guard /group/.');
      const app = new Doors();
      new ThemeShelf(new Disk(), false, app).of(settings('cream', 'cream', 'cream'), false);
      expect(app.guards).assertEqual(0);
    });

    it('a_theme_is_named_by_its_own_name', 0, () => {
      const disk = new Disk();
      disk.files.set('themes/zhi/theme.xml', 'light dark');
      disk.files.set('builtin-themes/suya/theme.xml', 'light dark');
      const s = new ThemeShelf(disk, false, new Doors());
      const label = (v: string): string => s.label(ThemeChoice.of(v, FALLBACK));
      expect(label('user:zhi#light')).assertEqual('名 light dark');
      expect(label('suya#dark')).assertEqual('名 light dark（深色）');
      expect(label('amoled-black')).assertEqual(new ThemeChoice('amoled-black', true).label());
    });

    it('the_app_puts_the_settings_on_a_stopped_theme_back_and_says_so_once', 0, async () => {
      const doors = new Doors();
      doors.stops = ['user:a@3'];
      const s = settings('user:a#light', 'user:b', 'user:a#dark');
      const puts: string[] = [];
      let flushes = 0;
      const put = async (all: [string, string | boolean][]): Promise<void> => {
        flushes++;
        puts.push(...all.map((p) => p.join('=')));
      };
      const name = (c: ThemeChoice): string => c.name.substring(5);
      expect(settleStopped(new Disk(), s, name, put, doors)).assertEqual('主题 a 上次显示时出错，已换回默认主题');
      expect(puts.join(' ')).assertEqual(
        `${NORMAL_THEME}_kept=true ${NORMAL_THEME}=pixel#dark ${LIGHT_THEME}_kept=true ${LIGHT_THEME}=pixel#light`);
      expect(flushes).assertEqual(1);
      expect(puts.some((p: string) => p.startsWith(DARK_THEME))).assertFalse();
      await new Promise<void>((done: () => void) => setTimeout(done, 20));
      expect(doors.asked.join(';')).assertEqual('settle user:a@3');
      expect(settleStopped(new Disk(), s, name, put, doors)).assertEqual('');
    });

    it('a_stopped_built_in_puts_back_only_the_settings_on_it', 0, async () => {
      const doors = new Doors();
      doors.stops = ['cream@4'];
      const puts: string[] = [];
      const put = async (all: [string, string | boolean][]): Promise<void> => {
        puts.push(...all.map((p) => p.join('=')));
      };
      settleStopped(new Disk(), settings('user:cream', 'cream', 'user:cream'), (c: ThemeChoice) => c.name, put, doors);
      expect(puts.join(' ')).assertEqual(`${DARK_THEME}_kept=true ${DARK_THEME}=pixel#dark`);
    });

    it('settings_that_did_not_read_are_not_written_over_for_a_stopped_theme', 0, () => {
      const doors = new Doors();
      doors.stops = ['user:a@3'];
      const s = new Settings();
      s.appOk = false;
      expect(settleStopped(new Disk(), s, (c: ThemeChoice) => c.name, async () => {}, doors)).assertEqual('');
      expect(doors.stops.length).assertEqual(1);
    });

    it('the_cards_are_the_imported_themes_then_the_apps_in_androids_order', 0, () => {
      const own: ThemePacks = { packs: [pack('suya', '纸', true, true)], unread: [] };
      const app: ThemePacks = { packs: [pack('mohui', '墨灰', false, true), pack('suya', '素雅', true, true)], unread: [] };
      const cards = cardsOf(own, '/t', app, '/b');
      expect(cards.map((c: ThemeCard) => c.name).join(',')).assertEqual('user:suya,pixel,material,amoled-black,suya,mohui');
      expect(cards[0].dir).assertEqual('/t/suya');
      expect(cards[0].own && !cards[4].own).assertTrue();
      expect(cards[0].choice(true).value()).assertEqual('user:suya#dark');
      expect(cards[5].choice(true).value()).assertEqual('mohui');
      expect(cards[3].choice(true).value()).assertEqual('amoled-black');
    });

    it('a_theme_is_exported_by_its_label_with_what_no_file_name_may_hold_made_safe', 0, () => {
      // [why, label, file name]
      const rows: string[][] = [
        ['a label as it is', '墨镜猴', '墨镜猴.theme'],
        ['a path\'s separators and a drive\'s colon are not a file name\'s', 'a/b\\c:d', 'a_b_c_d.theme'],
        ['dots at the ends would hide the file or leave the directory', ' .墨镜. ', '墨镜.theme'],
        ['nothing left: a name of its own', '..', 'theme.theme']
      ];
      const wrong = rows.filter((r: string[]) => themeExportName(r[1]) !== r[2])
        .map((r: string[]) => `${r[0]}: ${themeExportName(r[1])}`);
      expect(wrong.join('\n')).assertEqual('');
    });
  });
}
