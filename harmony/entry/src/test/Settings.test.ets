import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { FULL, NINE_KEYS, PINYIN_KEYBOARD } from '../main/ets/common/Layouts';
import {
  CLEAR_ASKED, CLEAR_DONE, CLEAR_NOT, CLEARED_AT, clearAsk, clearLearnedFor, clearMessage, clearRequest, clearsAll, clearStatus,
  clearToDo, DARK_THEME, DISABLED, ENABLED, FOLLOW_DARK, FOLLOWING_SYSTEM, FUZZY, fuzzyToggled, Getter, HAPTIC, LIGHT_THEME,
  NORMAL_THEME, PHRASES_GEN, NO_FILE, PrefsFiles, DataFiles, SeenFiles, Settings, SettingsStore, SOUND, ThemeChoice, fuzzyOf,
  themeChoices, USE_HABITS, Writer
} from '../main/ets/common/Settings';
import { feedbackOn, keptUnlessNone } from '../main/ets/ime/KeyFeedback';
import { PHRASES } from '../main/ets/common/Phrases';
import { WORD_OPS, WORDS, WORDS_ANSWERED, WORDS_ASKED } from '../main/ets/common/Words';

function settingsOf(values: Map<string, preferences.ValueType>): Settings {
  const get: Getter = (key: string, fallback: preferences.ValueType) => values.get(key) ?? fallback;
  return Settings.from(get, get);
}

// what is on disk, each file's keys by its group and name
export class Disk {
  readonly files: Map<string, Map<string, preferences.ValueType>> = new Map();
  // the data directory's files
  readonly folder: Map<string, string> = new Map();
}

export class CodedError extends Error {
  code: number | string;

  constructor(code: number | string) {
    super(`error ${code}`);
    this.code = code;
  }
}

// one process as @kit.ArkData's preferences have it: a cached copy of each file it opened, a put into that copy at
// once, and a flush (here when the test says) writing the whole copy back
export class Process implements PrefsFiles, DataFiles {
  private readonly disk: Disk;
  private readonly copies: Map<string, Map<string, preferences.ValueType>> = new Map();
  private pending: (() => void)[] = [];
  // the code a group's file throws with, 0 for none
  groupFails: number | string = 0;
  // files that throw as one being flushed by the other process might
  unreadable: string[] = [];
  puts: number = 0;
  // the data directory's files read, and those that throw
  reads: number = 0;
  unreadableData: string[] = [];
  unwritableData: string[] = [];
  dataFound: boolean = true;
  // a flush at once, not when the test says
  instant: boolean = false;
  // keys read of the app's file before it loads
  lateKeys: number = 0;

  constructor(disk: Disk) {
    this.disk = disk;
  }

  private copyOf(file: string, group: string | undefined): Map<string, preferences.ValueType> {
    if (this.unreadable.includes(file)) {
      throw new Error(`${file} unreadable`);
    }
    if (group !== undefined && this.groupFails !== 0) {
      throw new CodedError(this.groupFails);
    }
    const id = `${group ?? ''}/${file}`;
    let copy = this.copies.get(id);
    if (copy === undefined) {
      copy = new Map<string, preferences.ValueType>(this.disk.files.get(id) ?? new Map<string, preferences.ValueType>());
      this.copies.set(id, copy);
    }
    return copy;
  }

  getter(file: string, group: string | undefined, fresh: boolean): Getter {
    if (fresh) {
      this.copies.delete(`${group ?? ''}/${file}`);
    }
    const copy = this.copyOf(file, group);
    return (key: string, fallback: preferences.ValueType) => {
      if (fresh && file === 'settings' && this.lateKeys > 0) {
        this.lateKeys--;
        return fallback;
      }
      return copy.get(key) ?? fallback;
    };
  }

  put(file: string, group: string | undefined, key: string, value: preferences.ValueType): Promise<void> {
    const copy = this.copyOf(file, group);
    copy.set(key, value);
    this.puts++;
    const id = `${group ?? ''}/${file}`;
    if (this.instant) {
      this.disk.files.set(id, new Map<string, preferences.ValueType>(copy));
      return Promise.resolve();
    }
    return new Promise<void>((resolve: () => void) => this.pending.push(() => {
      this.disk.files.set(id, new Map<string, preferences.ValueType>(copy));
      resolve();
    }));
  }

  find(grouped: boolean | undefined): Promise<void> {
    return Promise.resolve();
  }

  read(name: string): string {
    this.reads++;
    if (!this.dataFound || this.unreadableData.includes(name)) {
      throw new Error(`${name} unreadable`);
    }
    const text = this.disk.folder.get(name);
    if (text === undefined) {
      throw new CodedError(NO_FILE);
    }
    return text;
  }

  write(name: string, text: string): void {
    if (!this.dataFound || this.unwritableData.includes(name)) {
      throw new Error(`${name} unwritable`);
    }
    this.disk.folder.set(name, text);
  }

  path(name: string): string {
    return name;
  }

  remove(name: string): void {
    this.disk.folder.delete(name);
  }

  list(): string[] {
    return Array.from(this.disk.folder.keys());
  }

  ready(): boolean {
    return this.dataFound;
  }

  flush(): void {
    const pending = this.pending;
    this.pending = [];
    pending.forEach((f: () => void) => f());
  }
}

// a process that has read nothing yet
function unseen(): SeenFiles {
  return new SeenFiles(new Process(new Disk()));
}

export default function settingsTest() {
  describe('Settings', () => {
    it('defaults_are_androids', 0, () => {
      const s = settingsOf(new Map());
      expect(s.haptic).assertEqual(FOLLOWING_SYSTEM);
      expect(s.sound).assertEqual(FOLLOWING_SYSTEM);
      expect(s.followDark).assertTrue();
      expect(s.lightTheme.value()).assertEqual('pixel#light');
      expect(s.darkTheme.value()).assertEqual('pixel#dark');
      expect(s.normalTheme.value()).assertEqual('pixel#dark');
      expect(s.fuzzy.length).assertEqual(0);
      expect(s.useHabits).assertTrue();
      expect(settingsOf(new Map([[USE_HABITS, false]])).useHabits).assertFalse();
    });

    it('the_theme_follows_the_system_or_is_the_one_chosen', 0, () => {
      const values = new Map<string, preferences.ValueType>();
      values.set(LIGHT_THEME, 'material#light');
      values.set(DARK_THEME, 'amoled-black');
      values.set(NORMAL_THEME, 'material#light');
      const following = settingsOf(values);
      expect(following.themeFor(false).value()).assertEqual('material#light');
      expect(following.themeFor(true).value()).assertEqual('amoled-black');
      values.set(FOLLOW_DARK, false);
      const fixed = settingsOf(values);
      expect(fixed.themeFor(true).value()).assertEqual('material#light');
    });

    it('a_theme_or_variant_not_built_in_is_the_default', 0, () => {
      const values = new Map<string, preferences.ValueType>();
      // AMOLED 黑 has no light variant
      values.set(LIGHT_THEME, 'amoled-black#light');
      values.set(DARK_THEME, 'nosuch#dark');
      values.set(HAPTIC, 'Loud');
      values.set(SOUND, ENABLED);
      const s = settingsOf(values);
      expect(s.lightTheme.value()).assertEqual('pixel#light');
      expect(s.darkTheme.value()).assertEqual('pixel#dark');
      expect(s.haptic).assertEqual(FOLLOWING_SYSTEM);
      expect(s.sound).assertEqual(ENABLED);
      expect(ThemeChoice.of('pixel', new ThemeChoice('material', false)).value()).assertEqual('material#light');
    });

    it('only_androids_built_in_themes_are_offered_and_retired_ones_are_the_default', 0, () => {
      expect(themeChoices(true, false).some((c: ThemeChoice) => c.name === 'amoled-black')).assertFalse();
      expect(themeChoices(false, true).map((c: ThemeChoice) => c.value()).join(','))
        .assertEqual('pixel#dark,material#dark,amoled-black');
      expect(themeChoices(true, true).length).assertEqual(5);
      const values = new Map<string, preferences.ValueType>();
      values.set(LIGHT_THEME, 'nord#light');
      values.set(DARK_THEME, 'monokai#dark');
      const s = settingsOf(values);
      expect(s.lightTheme.value()).assertEqual('pixel#light');
      expect(s.darkTheme.value()).assertEqual('pixel#dark');
    });

    it('a_one_variant_theme_is_stored_by_its_bare_name_as_android_and_read_either_way', 0, () => {
      const fallback = new ThemeChoice('pixel', true);
      expect(new ThemeChoice('amoled-black', true).value()).assertEqual('amoled-black');
      expect(ThemeChoice.of('amoled-black', fallback).dark).assertTrue();
      expect(ThemeChoice.of('amoled-black', fallback).name).assertEqual('amoled-black');
      expect(ThemeChoice.of('amoled-black#dark', fallback).value()).assertEqual('amoled-black');
    });

    it('fuzzy_pairs_are_kept_in_the_lists_order_and_unknown_or_broken_ones_dropped', 0, () => {
      expect(fuzzyOf('["Z_ZH","V_U","nope"]').join(',')).assertEqual('V_U,Z_ZH');
      expect(fuzzyOf('{').length).assertEqual(0);
      expect(fuzzyOf('{"a":1}').length).assertEqual(0);
      const values = new Map<string, preferences.ValueType>();
      values.set(FUZZY, '["L_N"]');
      expect(settingsOf(values).fuzzy.join(',')).assertEqual('L_N');
    });

    it('fuzzy_toggles_build_on_each_other_and_an_unchanged_one_writes_nothing', 0, () => {
      expect(fuzzyToggled([], 'L_N', false)).assertUndefined();
      expect(fuzzyToggled(['L_N'], 'L_N', true)).assertUndefined();
      expect((fuzzyToggled(['Z_ZH'], 'V_U', true) ?? []).join(',')).assertEqual('V_U,Z_ZH');
      expect((fuzzyToggled(['V_U', 'Z_ZH'], 'V_U', false) ?? []).join(',')).assertEqual('Z_ZH');
    });

    it('the_pinyin_keyboard_is_the_full_one_unless_the_nine_keys', 0, () => {
      const of = (v: string) => settingsOf(new Map<string, preferences.ValueType>([[PINYIN_KEYBOARD, v]])).pinyinKeyboard;
      expect(settingsOf(new Map<string, preferences.ValueType>()).pinyinKeyboard).assertEqual(FULL);
      expect(of(NINE_KEYS)).assertEqual(NINE_KEYS);
      expect(of('Keys14')).assertEqual(FULL);
    });

    it('following_the_system_buzzes_and_clicks_only_where_its_switch_is_on', 0, () => {
      expect(feedbackOn(FOLLOWING_SYSTEM, false)).assertFalse();
      expect(feedbackOn(FOLLOWING_SYSTEM, true)).assertTrue();
      expect(feedbackOn(ENABLED, false)).assertTrue();
      expect(feedbackOn(DISABLED, true)).assertFalse();
    });

    it('a_click_that_came_to_nothing_is_made_anew_next_time', 0, async (done: Function) => {
      const kept = new Map<string, Promise<number | undefined>>();
      let made = 0;
      const make = (): Promise<number | undefined> => {
        made++;
        return Promise.resolve(made === 1 ? undefined : made);
      };
      expect(await keptUnlessNone(kept, 'a', make)).assertUndefined();
      expect(await keptUnlessNone(kept, 'a', make)).assertEqual(2);
      expect(await keptUnlessNone(kept, 'a', make)).assertEqual(2);
      expect(made).assertEqual(2);
      done();
    });
  });

  describe('SettingsStore', () => {
    it('an_app_writing_from_an_old_copy_does_not_undo_the_keyboards_clear', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const imeSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      const ime = new SettingsStore(imeSide, Writer.KEYBOARD, imeSide, unseen());
      app.read();
      app.put(CLEAR_ASKED, 'r1');
      appSide.flush();
      expect(clearStatus(app.read(), true)).assertEqual('下次打开键盘时清空');
      // the keyboard's next field: cleared, and said so
      const asked = clearToDo(ime.read());
      expect(asked).assertEqual('r1');
      ime.put(CLEARED_AT, 1000);
      ime.put(CLEAR_DONE, asked);
      imeSide.flush();
      // the page, never reread, ticks a pair
      app.put(FUZZY, '["L_N"]');
      appSide.flush();
      const s = ime.read();
      expect(s.fuzzy.join(',')).assertEqual('L_N');
      expect(clearToDo(s)).assertEqual('');
      expect(clearStatus(app.read(), true).startsWith('已清空')).assertTrue();
    });

    it('a_file_that_does_not_read_is_told_from_an_empty_one', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      app.put(PHRASES, 'dz,1=北京');
      appSide.flush();
      const reader = new Process(disk);
      const page = new SettingsStore(reader, Writer.APP, reader, unseen());
      // the keyboard's file being flushed: the app's own keys still read, the keyboard's are not known
      reader.unreadable = ['settings-ime'];
      const half = page.read();
      expect(half.appOk).assertTrue();
      expect(half.imeOk).assertFalse();
      expect(half.phrases).assertEqual('dz,1=北京');
      // the app's: nothing known, which a page must not save over
      const kb = new Process(disk);
      kb.unreadable = ['settings'];
      const none = new SettingsStore(kb, Writer.KEYBOARD, kb, unseen()).read();
      expect(none.appOk).assertFalse();
      expect(none.phrases).assertEqual('');
      reader.unreadable = [];
      const both = page.read();
      expect(both.appOk && both.imeOk).assertTrue();
    });

    it('phrases_in_the_old_key_move_into_their_file_once_and_read_the_same', 0, async (done: Function) => {
      const disk = new Disk();
      disk.files.set('group.youmo/settings', new Map<string, preferences.ValueType>([[PHRASES, 'dz,1=北京']]));
      const kbSide = new Process(disk);
      // not moved yet: the old key reads
      expect(new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen()).read().phrases).assertEqual('dz,1=北京');
      const appSide = new Process(disk);
      appSide.instant = true;
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      await app.migrate();
      expect(disk.folder.get('custom_phrases.txt')).assertEqual('dz,1=北京');
      const moved = disk.files.get('group.youmo/settings');
      expect(moved?.get(PHRASES)).assertEqual('');
      expect((moved?.get(PHRASES_GEN) as number) > 0).assertTrue();
      const after = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen()).read();
      expect(after.phrasesOk).assertTrue();
      expect(after.phrases).assertEqual('dz,1=北京');
      // moved once: nothing written again
      const puts = appSide.puts;
      await app.migrate();
      expect(appSide.puts).assertEqual(puts);
      done();
    });

    it('an_unchanged_generation_is_not_read_again', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      app.put(PHRASES, 'a,1=甲');
      appSide.flush();
      const kbSide = new Process(disk);
      const kb = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen());
      kb.read();
      expect(kb.read().phrases).assertEqual('a,1=甲');
      expect(kbSide.reads).assertEqual(1);
      // written again within the same millisecond: a generation of its own all the same
      app.put(PHRASES, 'b,1=乙');
      appSide.flush();
      expect(kb.read().phrases).assertEqual('b,1=乙');
      expect(kbSide.reads).assertEqual(2);
      // the writer has what it wrote
      expect(app.read().phrases).assertEqual('b,1=乙');
      expect(appSide.reads).assertEqual(0);
    });

    it('a_text_file_that_does_not_read_is_its_preferences_not_read_and_is_tried_again', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      app.put(PHRASES, 'a,1=甲');
      appSide.flush();
      const kbSide = new Process(disk);
      const kb = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen());
      kbSide.unreadableData = ['custom_phrases.txt'];
      const bad = kb.read();
      expect(bad.phrasesOk).assertFalse();
      // the preferences did read
      expect(bad.appOk).assertTrue();
      expect(bad.phrases).assertEqual('');
      kbSide.unreadableData = [];
      const good = kb.read();
      expect(good.phrasesOk).assertTrue();
      expect(good.phrases).assertEqual('a,1=甲');
      // the lists are the keyboard's
      kb.put(WORDS, '{"at":1}');
      kbSide.flush();
      const pageSide = new Process(disk);
      const page = new SettingsStore(pageSide, Writer.APP, pageSide, unseen());
      pageSide.unreadableData = ['words.json'];
      const half = page.read();
      expect(half.appOk).assertTrue();
      expect(half.imeOk).assertFalse();
      pageSide.unreadableData = [];
      expect(page.read().words).assertEqual('{"at":1}');
    });

    it('a_phrase_file_gone_reads_as_not_readable_and_only_then_starts_anew_empty', 0, async (done: Function) => {
      const disk = new Disk();
      const appSide = new Process(disk);
      appSide.instant = true;
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      await app.put(PHRASES, 'a,1=甲');
      // there but not readable for now: never started over
      const otherSide = new Process(disk);
      otherSide.instant = true;
      const other = new SettingsStore(otherSide, Writer.APP, otherSide, unseen());
      otherSide.unreadableData = ['custom_phrases.txt'];
      const unread = other.read();
      expect(unread.phrasesOk).assertFalse();
      expect(unread.phrasesGone).assertFalse();
      let refused = false;
      await other.restartText(PHRASES).catch(() => {
        refused = true;
      });
      expect(refused).assertTrue();
      otherSide.unreadableData = [];
      expect(other.read().phrases).assertEqual('a,1=甲');
      // removed from outside: still not readable at this read and the next, until started anew
      disk.folder.delete('custom_phrases.txt');
      const afterSide = new Process(disk);
      afterSide.instant = true;
      const after = new SettingsStore(afterSide, Writer.APP, afterSide, unseen());
      const lost = after.read();
      expect(lost.phrasesOk).assertFalse();
      expect(lost.phrasesGone).assertTrue();
      expect(after.read().phrasesOk).assertFalse();
      await after.restartText(PHRASES);
      const anew = after.read();
      expect(anew.phrasesOk).assertTrue();
      expect(anew.phrasesGone).assertFalse();
      expect(anew.phrases).assertEqual('');
      // a second start over finds the file there and leaves it
      await after.put(PHRASES, 'b,1=乙');
      refused = false;
      await after.restartText(PHRASES).catch(() => {
        refused = true;
      });
      expect(refused).assertTrue();
      expect(disk.folder.get('custom_phrases.txt')).assertEqual('b,1=乙');
      done();
    });

    it('the_data_directory_not_found_yet_is_said_and_its_files_refused', 0, async (done: Function) => {
      const disk = new Disk();
      const kbSide = new Process(disk);
      kbSide.dataFound = false;
      const kb = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen());
      kb.read();
      expect(kb.dataReady).assertFalse();
      let refused = false;
      await kb.put(WORDS, '{"at":1}').catch(() => {
        refused = true;
      });
      expect(refused).assertTrue();
      kbSide.dataFound = true;
      expect(kb.dataReady).assertTrue();
      done();
    });

    it('a_process_writes_only_its_own_keys', 0, async (done: Function) => {
      const disk = new Disk();
      const app = new SettingsStore(new Process(disk), Writer.APP, new Process(disk), unseen());
      const ime = new SettingsStore(new Process(disk), Writer.KEYBOARD, new Process(disk), unseen());
      let refused = 0;
      await app.put(CLEAR_DONE, 'r1').catch(() => refused++);
      await ime.put(FUZZY, '[]').catch(() => refused++);
      expect(refused).assertEqual(2);
      done();
    });

    it('a_change_made_before_the_last_is_flushed_builds_on_it', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.put(FUZZY, JSON.stringify(fuzzyToggled(app.read().fuzzy, 'L_N', true)));
      app.put(FUZZY, JSON.stringify(fuzzyToggled(app.read().fuzzy, 'Z_ZH', true)));
      appSide.flush();
      expect(new SettingsStore(new Process(disk), Writer.KEYBOARD, new Process(disk), unseen()).read().fuzzy.join(',')).assertEqual('L_N,Z_ZH');
    });

    it('a_group_not_open_yet_is_tried_again_and_a_profile_without_it_is_final', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      new SettingsStore(appSide, Writer.APP, appSide, unseen()).put(FUZZY, '["L_N"]');
      appSide.flush();
      const imeSide = new Process(disk);
      // before the first unlock
      imeSide.groupFails = 13900001;
      const ime = new SettingsStore(imeSide, Writer.KEYBOARD, imeSide, unseen());
      expect(ime.read().fuzzy.length).assertEqual(0);
      imeSide.groupFails = 0;
      expect(ime.read().fuzzy.join(',')).assertEqual('L_N');
      expect(ime.shared).assertTrue();
      const lone = new Process(disk);
      lone.groupFails = 15501002;
      const none = new SettingsStore(lone, Writer.APP, lone, unseen());
      expect(none.shared).assertFalse();
      lone.groupFails = 0;
      expect(none.shared).assertFalse();
      expect(none.read().fuzzy.length).assertEqual(0);
      // as the emulator throws it
      const spelt = new Process(disk);
      spelt.groupFails = '15501002';
      expect(new SettingsStore(spelt, Writer.APP, spelt, unseen()).shared).assertFalse();
    });

    it('a_clear_is_written_done_only_where_the_engine_cleared', 0, () => {
      const s = new Settings();
      s.clearAsked = 'r1';
      let clears = 0;
      // before the first unlock the engine learns in memory alone: not cleared there, and the page says to unlock
      expect(JSON.stringify(clearLearnedFor(s, () => false, () => { clears++; return true; }, 5)))
        .assertEqual(JSON.stringify([[CLEAR_NOT, 'r1|locked']]));
      expect(clears).assertEqual(0);
      expect(clearStatus(s, true)).assertEqual('现在还清不了：先解锁手机，下次打开键盘时再试');
      expect(clearLearnedFor(s, () => false, () => true, 5).length).assertEqual(0);
      // unlocked, but the learning would not open: said differently, and written once the state changed
      expect(JSON.stringify(clearLearnedFor(s, () => true, () => { clears++; return false; }, 5)))
        .assertEqual(JSON.stringify([[CLEAR_NOT, 'r1|unavailable']]));
      expect(s.clearDone).assertEqual('');
      expect(clearStatus(s, true)).assertEqual('没清掉：学到的词现在打不开，下次打开键盘时再试');
      const writes = clearLearnedFor(s, () => true, () => { clears++; return true; }, 7);
      expect(JSON.stringify(writes)).assertEqual(JSON.stringify([[CLEARED_AT, 7], [CLEAR_DONE, 'r1'], [WORDS_ANSWERED, '']]));
      expect(s.clearDone).assertEqual('r1');
      expect(clearLearnedFor(s, () => true, () => { clears++; return true; }, 9).length).assertEqual(0);
      expect(clears).assertEqual(2);
    });

    it('a_clear_that_could_not_be_written_says_so_and_stays_asked', 0, () => {
      const s = new Settings();
      s.clearAsked = 'r2';
      const failing = (): boolean => {
        throw new Error('not cleared: the record could not be written');
      };
      expect(JSON.stringify(clearLearnedFor(s, () => true, failing, 5)))
        .assertEqual(JSON.stringify([[CLEAR_NOT, 'r2|failed']]));
      expect(clearStatus(s, true)).assertEqual('没清掉：学到的词写不进去，下次打开键盘时再试');
      // told once; tried again at each field
      expect(clearLearnedFor(s, () => true, failing, 6).length).assertEqual(0);
      expect(clearToDo(s)).assertEqual('r2');
      clearLearnedFor(s, () => true, () => true, 7);
      expect(clearStatus(s, true).startsWith('已清空')).assertTrue();
    });

    it('an_older_builds_request_by_its_time_is_still_one', 0, () => {
      const s = settingsOf(new Map<string, preferences.ValueType>([[CLEAR_ASKED, 1234]]));
      expect(clearToDo(s)).assertEqual('1234');
    });

    it('a_clear_is_asked_by_an_id_done_once_whatever_the_clock_says', 0, () => {
      const s = new Settings();
      expect(clearToDo(s)).assertEqual('');
      // done while the clock ran ahead, asked again after it was set back
      s.clearDone = clearRequest(5000, 0.5, 0, false);
      s.clearAsked = clearRequest(1000, 0.25, 0, false);
      expect(clearToDo(s)).assertEqual(s.clearAsked);
      expect(clearStatus(s, true)).assertEqual('下次打开键盘时清空');
      s.clearDone = s.clearAsked;
      expect(clearToDo(s)).assertEqual('');
      expect(clearRequest(1000, 0.25, 0, false) === clearRequest(1000, 0.75, 0, false)).assertFalse();
      expect(clearStatus(s, false).length > 0).assertTrue();
      expect(clearStatus(s, false) === clearStatus(s, true)).assertFalse();
    });

    it('clearing_all_is_asked_only_of_files_read_and_words_listed_and_drops_what_is_queued', 0, () => {
      const s = new Settings();
      s.wordsGen = 7;
      // neither file, then one of them, read
      expect(clearAsk(s, true, 5, 0.5, false, false).length).assertEqual(0);
      s.appOk = true;
      expect(clearAsk(s, true, 5, 0.5, false, false).length).assertEqual(0);
      expect(clearAsk(s, false, 5, 0.5, false, false).length).assertEqual(0);
      s.imeOk = true;
      const keys = (w: [string, preferences.ValueType]) => w[0];
      const all = clearAsk(s, true, 5, 0.5, false, false);
      expect(all.map(keys).join(',')).assertEqual(`${WORD_OPS},${WORDS_ASKED},${CLEAR_ASKED}`);
      expect(all[0][1] as string).assertEqual('');
      expect(clearsAll(all[2][1] as string)).assertTrue();
      // the plain one leaves the user's words, so the queued adds too
      const plain = clearAsk(s, false, 5, 0.5, false, false);
      expect(plain.map(keys).join(',')).assertEqual(`${WORDS_ASKED},${CLEAR_ASKED}`);
      expect(clearsAll(plain[1][1] as string)).assertFalse();
      // never listed: what it takes cannot be said
      s.wordsGen = 0;
      expect(clearAsk(s, true, 5, 0.5, false, false).length).assertEqual(0);
      expect(clearAsk(s, false, 5, 0.5, false, false).length).assertEqual(2);
      expect(clearMessage(true).startsWith('回到刚装好')).assertTrue();
      expect(clearMessage(true).includes('手动加的词、导入的词\n· 固定、往后排、屏蔽、不再联想\n\n留下：\n· 自定义短语')).assertTrue();
      expect(clearMessage(false).includes('留下：\n· 手动加的词')).assertTrue();
    });

    it('the_keyboard_clears_all_only_where_asked_and_the_request_stays_till_it_did', 0, () => {
      const s = new Settings();
      s.wordsGen = 7;
      const how: boolean[] = [];
      const clear = (all: boolean) => {
        how.push(all);
        return true;
      };
      s.clearAsked = clearRequest(5, 0.5, 7, false);
      clearLearnedFor(s, () => true, clear, 9);
      s.clearAsked = clearRequest(6, 0.5, 7, true);
      expect(clearStatus(s, true)).assertEqual('下次打开键盘时全部清空');
      clearLearnedFor(s, () => false, clear, 9);
      // not cleared: still to do, so the words asked after it wait (Typing.settle)
      expect(clearsAll(clearToDo(s))).assertTrue();
      clearLearnedFor(s, () => true, clear, 9);
      expect(clearsAll(clearToDo(s))).assertFalse();
      expect(how.join(',')).assertEqual('false,true');
    });

    it('a_file_is_not_called_seen_before_its_mark_is_on_the_disk', 0, async () => {
      const disk = new Disk();
      const own = new Process(new Disk());
      const side = new Process(disk);
      const app = new SettingsStore(side, Writer.APP, side, new SeenFiles(own));
      app.put(FUZZY, '["L_N"]');
      expect(app.read().fuzzy.join()).assertEqual('L_N');
      // killed before the flush
      const again = new Process(disk);
      expect(new SettingsStore(again, Writer.APP, again, new SeenFiles(own)).read().appOk).assertTrue();
      side.flush();
      await Promise.resolve();
      await Promise.resolve();
      // once it is, one that reads empty did not load
      const empty = new Process(new Disk());
      expect(new SettingsStore(empty, Writer.APP, empty, new SeenFiles(own)).read().appOk).assertFalse();
    });

    it('a_request_whose_done_mark_was_lost_with_the_keyboards_file_clears_nothing', 0, () => {
      // asked and done long ago; the keyboard's file then reads empty
      const s = new Settings();
      s.clearAsked = clearRequest(5, 0.5, 7, true);
      let clears = 0;
      const clear = () => {
        clears++;
        return true;
      };
      const writes = clearLearnedFor(s, () => true, clear, 9);
      expect(JSON.stringify(writes)).assertEqual(JSON.stringify([[CLEAR_NOT, `${s.clearAsked}|lost`], [CLEAR_DONE, s.clearAsked]]));
      expect(clearStatus(s, true)).assertEqual('没清掉：键盘的记录丢了，要清就再点一次');
      // the lists made anew since: it stays given up
      s.wordsGen = 100;
      expect(clearLearnedFor(s, () => true, clear, 10).length).assertEqual(0);
      expect(clears).assertEqual(0);
      // asked again: done
      s.clearAsked = clearRequest(11, 0.5, 100, true);
      clearLearnedFor(s, () => true, clear, 12);
      expect(clears).assertEqual(1);
      expect(clearStatus(s, true).startsWith('已清空')).assertTrue();
    });
  });
}
