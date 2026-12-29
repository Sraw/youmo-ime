import {
  ABBREVIATIONS, addable, AUX_BUTTON, AUX_CODE, AUX_DIRECT, AUX_MODE, BUILT_IN_PHRASES, CANDIDATE_READING, CHAIZI, correctionsSaid, EMOJI, FUZZY_EVEN, SYMBOLS, ENABLED_METHODS, EngineOption, LATIN_WORDS, MODEL_LEVEL,
  PREDICTION, SHUANGPIN_UNPAIRED_SLIPS, SPACE_PICKS_PREDICTION, STROKE_MODE, STROKE_SINGLES, TONE_MODE, TYPOS, KEY_TWICE, KEY_MISSED, KEYS_SWAPPED, ENGLISH_SUGGEST, methodsOf, movedTo, movedUp, putBack, optionIn, removed, storedAs, STROKE_ORDER,
  autoSelectPuts, inSentences, TABLE_SETTINGS, topOnNextIn, topOnNextKept,
  TableSettings
} from '../main/ets/common/InputMethods';
import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { NO_FILE } from '../main/ets/common/Files';
import { FULL, NINE_KEYS, PINYIN_KEYBOARD } from '../main/ets/common/Layouts';
import {
  CLEAR_ASKED, CLEAR_DONE, CLEAR_NOT, CLEARED_AT, DARK_THEME, DISABLED, ENABLED, FOLLOW_DARK, FOLLOWING_SYSTEM, FUZZY, fuzzyToggled, HANDWRITING_OPEN,
  HAPTIC, LIGHT_THEME, NORMAL_THEME, Settings, SettingsStore, KEY_DRAWING, LONG_PRESS_DELAY, SPACE_MOVES, SWIPE_DOWN, SWIPE_LEFT, SWIPE_LEFT_AT,
  SWIPE_UP, SWIPE_WAYS, SOUND, ThemeChoice, fuzzyOf, settingsAfter, READING_LAST, USE_HABITS, Writer, KEY_SWIPES, MOST_KEY_SWIPES, SCROLL_LISTS,
  TOOLBAR_BUTTONS, SPACE_LONG_PRESS, DOUBLE_SPACE, VOICE_END_MARK, VOICE_PAUSE, VOICE_UNIT_SYMBOLS, VOICE_SENSITIVITY, VOICE_MARKS_AS_SPACES,
  VOICE_ASK, VOICE_ASK_HINTED, VOICE_ASK_SHOWN, VOICE_ASK_TAKEN, SYSTEM_ROWS, ZONES_HINT, ZONES_HINT_AGAIN
} from '../main/ets/common/Settings';
import {
  clearAsk, clearLearnedFor, clearMessage, clearNotes, clearRequest, clearsAll, clearStatus, clearToDo, mailWaits
} from '../main/ets/common/ClearLearned';
import { Getter, PHRASES_GEN, PrefsFiles, DataFiles, SeenFiles, TextRead, VOICE_WRITING, VOICE_WRITING_GEN } from '../main/ets/common/SettingsFiles';
import { feedbackOn, keptUnlessNone } from '../main/ets/ime/KeyFeedback';
import { PHRASES, putOver } from '../main/ets/common/Phrases';
import { WORD_OPS, WORDS, WORDS_ANSWERED, WORDS_ASKED } from '../main/ets/common/Words';
import { EXPORT_ASKED } from '../main/ets/common/WordFiles';
import { BACKUP_ASK, BackupAsk, BackupOp, DELETE, RESTORE, REVERT } from '../main/ets/common/KeptBackups';
import { BAR_KEYS, KEYBOARDS_GEN, KEYBOARDS_SEEN } from '../main/ets/common/KeyboardPicks';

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
  // what the data directory was looked for with
  found: (boolean | undefined)[] = [];
  // before the first unlock: no file is there or can be made, and preferences read empty
  locked: boolean = false;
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
      copy = new Map<string, preferences.ValueType>((this.locked ? undefined : this.disk.files.get(id)) ?? new Map<string, preferences.ValueType>());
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

  all(file: string, group: string | undefined): Map<string, preferences.ValueType> {
    return new Map<string, preferences.ValueType>(this.copyOf(file, group));
  }

  change(file: string, group: string | undefined, puts: [string, preferences.ValueType][], removes: string[]): Promise<void> {
    const copy = this.copyOf(file, group);
    removes.forEach((key: string) => copy.delete(key));
    return Promise.all(puts.map((w: [string, preferences.ValueType]) => this.put(file, group, w[0], w[1]))).then(() => {});
  }

  find(grouped: boolean | undefined): Promise<void> {
    this.found.push(grouped);
    return Promise.resolve();
  }

  read(name: string): string {
    this.reads++;
    if (!this.dataFound || this.unreadableData.includes(name)) {
      throw new Error(`${name} unreadable`);
    }
    const text = this.locked ? undefined : this.disk.folder.get(name);
    if (text === undefined) {
      throw new CodedError(NO_FILE);
    }
    return text;
  }

  stamp(name: string): string {
    const text = this.dataFound && !this.locked ? this.disk.folder.get(name) : undefined;
    if (text === undefined) {
      throw new CodedError(NO_FILE);
    }
    return text;
  }

  probe(): void {
    if (!this.dataFound || this.locked) {
      throw new CodedError(13900012);
    }
  }

  write(name: string, text: string): void {
    if (!this.dataFound || this.locked || this.unwritableData.includes(name)) {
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

  list(dir?: string): string[] {
    return Array.from(this.disk.folder.keys()).filter((n: string) => dir === undefined || n.startsWith(`${dir}/`))
      .map((n: string) => dir === undefined ? n : n.substring(dir.length + 1));
  }

  ready(): boolean {
    return this.dataFound;
  }

  lose(): void {
    this.dataFound = false;
  }

  home(): string {
    return '/data/storage/el2/group/test';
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
    it('the_bars_word_hint_and_habits_are_the_keyboards_picks_over_the_apps', 0, () => {
      expect(JSON.stringify(BAR_KEYS)).assertEqual(JSON.stringify([storedAs(ENGLISH_SUGGEST), USE_HABITS, storedAs(CANDIDATE_READING), SOUND, HAPTIC]));
      const app = new Map<string, preferences.ValueType>([[USE_HABITS, true], [SOUND, DISABLED], [HAPTIC, ENABLED]]);
      const ime = new Map<string, preferences.ValueType>([[storedAs(ENGLISH_SUGGEST), 'False'], [USE_HABITS, false],
        [storedAs(CANDIDATE_READING), 'Zhuyin'], [READING_LAST, 'Pinyin'], [SOUND, ENABLED], [HAPTIC, DISABLED], [KEYBOARDS_SEEN, 0]]);
      const read = (): Settings => Settings.from((k: string, f: preferences.ValueType) => app.get(k) ?? f,
        (k: string, f: preferences.ValueType) => ime.get(k) ?? f);
      const s = read();
      expect(optionIn(s.options, ENGLISH_SUGGEST)).assertEqual('False');
      expect(s.useHabits).assertFalse();
      expect(optionIn(s.options, CANDIDATE_READING)).assertEqual('Zhuyin');
      expect(s.readingLast).assertEqual('Pinyin');
      expect(s.sound).assertEqual(ENABLED);
      expect(s.haptic).assertEqual(DISABLED);
      // the app's page wrote one of them since
      app.set(KEYBOARDS_GEN, 1);
      expect(read().sound).assertEqual(DISABLED);
      expect(read().haptic).assertEqual(ENABLED);
    });
    it('the_column_menus_scroll_lists_is_the_keyboards_pick_while_it_stands', 0, () => {
      const app = new Map<string, preferences.ValueType>([[SCROLL_LISTS, 'app']]);
      const ime = new Map<string, preferences.ValueType>([[SCROLL_LISTS, 'keyboard'], [KEYBOARDS_SEEN, 0]]);
      const read = (): Settings => Settings.from((k: string, f: preferences.ValueType) => app.get(k) ?? f,
        (k: string, f: preferences.ValueType) => ime.get(k) ?? f);
      expect(read().scrollLists).assertEqual('keyboard');
      // the app's page wrote it since
      app.set(KEYBOARDS_GEN, 1);
      expect(read().scrollLists).assertEqual('app');
    });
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
      expect(s.engineOptions().length).assertEqual(0);
      expect(s.englishAutoCaps).assertTrue();
      expect(s.doubleSpace).assertEqual('Off');
      expect(settingsOf(new Map([[DOUBLE_SPACE, 'Question']])).doubleSpace).assertEqual('Question');
    });

    // @Uat("ST-590")
    it('input_methods_are_the_users_in_order_and_as_installed_where_none_are_kept', 0, () => {
      expect(settingsOf(new Map()).methods.join()).assertEqual('engine-pinyin,keyboard-us');
      expect(settingsOf(new Map([[ENABLED_METHODS, '["keyboard-us","gone","engine-pinyin","keyboard-us"]']])).methods.join())
        .assertEqual('keyboard-us,engine-pinyin');
      expect(methodsOf('[]').length + methodsOf('{').length + methodsOf('null').length).assertEqual(6);
      expect(movedUp(['a', 'b', 'c'], 'c').join() + movedUp(['a', 'b'], 'a').join()).assertEqual('a,c,ba,b');
      expect(movedTo(['a', 'b', 'c'], 'a', 2).join() + movedTo(['a', 'b', 'c'], 'c', 0).join() + movedTo(['a'], 'b', 0).join())
        .assertEqual('b,c,ac,a,ba');
      expect(putBack(['a', 'c'], 'b', 1).join() + putBack(['a'], 'c', 5).join() + putBack(['b', 'a'], 'a', 0).join())
        .assertEqual('a,b,ca,cb,a');
      expect(removed(['a', 'b'], 'a').join() + removed(['b'], 'b').join()).assertEqual('bb');
    });

    it('table_settings_are_the_engines_keys_and_defaults', 0, () => {
      const keys = TABLE_SETTINGS.map((t: TableSettings) => t.options().map((o: EngineOption) => `${o.key}=${o.values[0]}`).join(' '));
      expect(keys[0]).assertEqual('Wubi/KeyLabels=None Wubi/AutoSelect=True Wubi/TopOnNext=True Wubi/Sentence=False Wubi/Hint=True Wubi/OrderPolicy=No');
      expect(keys[1]).assertEqual('Cangjie/KeyLabels=Names Cangjie/AutoSelect=True Cangjie/TopOnNext=True Cangjie/Hint=False Cangjie/OrderPolicy=No');
      expect(keys[4]).assertEqual('WubiPinyin/KeyLabels=None WubiPinyin/AutoSelect=True WubiPinyin/TopOnNext=True WubiPinyin/Sentence=False WubiPinyin/Hint=True WubiPinyin/OrderPolicy=No');
      expect(keys[3]).assertEqual('Erbi/AutoSelect=True Erbi/TopOnNext=True Erbi/Hint=False Erbi/OrderPolicy=No');
      const set: Map<string, preferences.ValueType> = new Map([['engine/Wubi/KeyLabels', 'Roots'], ['engine/Cangjie/KeyLabels', 'None']]);
      expect(JSON.stringify(settingsOf(set).options)).assertEqual('[["Wubi/KeyLabels","Roots"],["Cangjie/KeyLabels","None"]]');
      expect(addable(['engine-pinyin'])[0]).assertEqual('engine-wubi');
      expect(STROKE_ORDER.values[0]).assertEqual('Freq');
    });

    it('top_on_next_follows_auto_select_until_kept_apart', 0, () => {
      const wubi = TABLE_SETTINGS[0];
      const old = settingsOf(new Map<string, preferences.ValueType>([['engine/Wubi/AutoSelect', 'False']])).options;
      expect(topOnNextIn(old, wubi)).assertEqual('False');
      expect(topOnNextKept(old, wubi)).assertFalse();
      const kept = settingsOf(new Map<string, preferences.ValueType>([['engine/Wubi/AutoSelect', 'False'],
        ['engine/Wubi/TopOnNext', 'True']])).options;
      expect(JSON.stringify(kept)).assertEqual('[["Wubi/AutoSelect","False"],["Wubi/TopOnNext","True"]]');
      expect(topOnNextIn(kept, wubi)).assertEqual('True');
      expect(topOnNextIn([], wubi)).assertEqual('True');
    });

    // @Uat("TBL-469")
    it('whole_sentences_turn_off_only_their_own_tables_rows', 0, () => {
      const on = (key: string): string => {
        const options = settingsOf(new Map<string, preferences.ValueType>([[key, 'True']])).options;
        return TABLE_SETTINGS.filter((t: TableSettings) => inSentences(options, t)).map((t: TableSettings) => t.im).join(' ');
      };
      expect(on('engine/Wubi/Hint')).assertEqual('');
      expect(on('engine/Wubi/Sentence')).assertEqual('engine-wubi');
      expect(on('engine/WubiPinyin/Sentence')).assertEqual('engine-wubipinyin');
    });

    it('auto_select_off_then_top_on_next_off_then_auto_select_on_keeps_top_on_next_off', 0, () => {
      const wubi = TABLE_SETTINGS[0];
      const stored = new Map<string, preferences.ValueType>();
      const now = (): string[][] => settingsOf(stored).options;
      autoSelectPuts(now(), wubi, false).forEach((p: string[]) => stored.set(p[0], p[1]));
      expect(topOnNextIn(now(), wubi)).assertEqual('True');
      stored.set(storedAs(wubi.topOnNext), 'False');
      autoSelectPuts(now(), wubi, true).forEach((p: string[]) => stored.set(p[0], p[1]));
      expect(optionIn(now(), wubi.autoSelect)).assertEqual('True');
      expect(topOnNextIn(now(), wubi)).assertEqual('False');
    });

    it('the_engine_is_given_its_settings_apart_from_their_defaults_and_known_values_alone', 0, () => {
      const off: Map<string, preferences.ValueType> = new Map([[storedAs(ENGLISH_SUGGEST), 'False'], [FUZZY, '["L_N"]']]);
      const s = settingsOf(off);
      expect(JSON.stringify(s.engineOptions())).assertEqual('[["Fuzzy/L_N","True"],["EnglishSuggest","False"]]');
      expect(optionIn(s.options, ENGLISH_SUGGEST)).assertEqual('False');
      expect(settingsOf(new Map([[storedAs(ENGLISH_SUGGEST), 'Maybe']])).options.length).assertEqual(0);
    });

    it('通用输入 goes to the engine by the schema\'s keys, each default as docs/settings.md says', 0, () => {
      const defaults = [PREDICTION, SPACE_PICKS_PREDICTION, EMOJI, SYMBOLS, BUILT_IN_PHRASES, MODEL_LEVEL, CANDIDATE_READING, TYPOS, KEY_TWICE, KEY_MISSED, KEYS_SWAPPED, LATIN_WORDS,
        CHAIZI, ABBREVIATIONS, STROKE_SINGLES, SHUANGPIN_UNPAIRED_SLIPS, STROKE_MODE, TONE_MODE, AUX_CODE, AUX_MODE, AUX_BUTTON, AUX_DIRECT,
        FUZZY_EVEN].map((o: EngineOption) => `${o.key}=${o.values[0]}`).join(' ');
      expect(defaults).assertEqual('Prediction=True SpacePicksPrediction=False Emoji=True Symbols=False BuiltInPhrases=True ModelLevel=Auto ' +
        'CandidateReading=Off Fuzzy/NG_GN=True Fuzzy/KEY_TWICE=False Fuzzy/KEY_MISSED=False Fuzzy/KEYS_SWAPPED=False LatinWords=True Chaizi=True Abbreviations=True StrokeSingles=2 ShuangpinUnpairedSlips=False ' +
        'StrokeMode=Head ToneMode=PerChar AuxCode=Off AuxCodeMode=Head AuxCodeButton=True AuxCodeDirect=False FuzzyEven=False');
      expect(correctionsSaid([])).assertEqual('错拼和按偏的键');
      expect(correctionsSaid([[KEYS_SWAPPED.key, 'True'], [KEY_TWICE.key, 'True']])).assertEqual('错拼和按偏的键，连按了两下的键，按反的键');
      expect(correctionsSaid([[TYPOS.key, 'False'], [KEY_MISSED.key, 'True']])).assertEqual('漏按的键');
      expect(correctionsSaid([[TYPOS.key, 'False']])).assertEqual('未开启');
      const set: Map<string, preferences.ValueType> = new Map([[storedAs(TYPOS), 'False'], [storedAs(MODEL_LEVEL), 'Low'],
        [storedAs(STROKE_SINGLES), '0'], [storedAs(PREDICTION), 'True'], [FUZZY, '["L_N"]'], [storedAs(AUX_CODE), 'Ziranma'], [storedAs(TONE_MODE), 'Any'],
        [storedAs(AUX_MODE), 'Tail'], [storedAs(FUZZY_EVEN), 'True']]);
      expect(JSON.stringify(settingsOf(set).engineOptions()))
        .assertEqual('[["Fuzzy/L_N","True"],["ModelLevel","Low"],["Fuzzy/NG_GN","False"],["StrokeSingles","0"],["ToneMode","Any"],["AuxCode","Ziranma"],["FuzzyEven","True"]]');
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

    it('a_built_in_themes_wrong_variant_is_the_default_and_another_name_is_kept_as_a_packs', 0, () => {
      const values = new Map<string, preferences.ValueType>();
      // AMOLED 黑 has no light variant
      values.set(LIGHT_THEME, 'amoled-black#light');
      values.set(DARK_THEME, 'nosuch#dark');
      values.set(HAPTIC, 'Loud');
      values.set(SOUND, ENABLED);
      const s = settingsOf(values);
      expect(s.lightTheme.value()).assertEqual('pixel#light');
      expect(s.darkTheme.value()).assertEqual('nosuch#dark');
      expect(s.darkTheme.pack).assertEqual('nosuch#dark');
      expect(s.darkTheme.name).assertEqual('nosuch');
      expect(s.haptic).assertEqual(FOLLOWING_SYSTEM);
      expect(s.sound).assertEqual(ENABLED);
      // 滑行输入 only by Android's word for it; 笔画筛选 is another's
      expect(s.glide).assertFalse();
      values.set(KEY_DRAWING, 'StrokeFilter');
      expect(`${settingsOf(values).glide} ${settingsOf(values).drawing} ${settingsOf(values).strokeLift}`).assertEqual('false StrokeFilter Medium');
      values.set(KEY_DRAWING, 'Glide');
      expect(settingsOf(values).glide).assertTrue();
      expect(`${s.longPressMs} ${s.swipeUp} ${s.swipeDown} ${s.spaceMoves}`).assertEqual('300 true true true');
      values.set(LONG_PRESS_DELAY, 450);
      values.set(SWIPE_UP, false);
      values.set(SWIPE_DOWN, false);
      values.set(SPACE_MOVES, false);
      const keys = settingsOf(values);
      expect(`${keys.longPressMs} ${keys.swipeUp} ${keys.swipeDown} ${keys.spaceMoves}`).assertEqual('450 false false false');
      values.set(LONG_PRESS_DELAY, 9);
      expect(settingsOf(values).longPressMs).assertEqual(300);
      // left and right off where never set; their places read as stored, mark_places' order kept
      expect(`${s.swipeLeft} ${s.swipeRight} ${s.swipeLeftAt}`).assertEqual('false false ');
      values.set(SWIPE_LEFT, true);
      values.set(SWIPE_LEFT_AT, 'TopRight');
      expect(`${settingsOf(values).swipeLeft} ${settingsOf(values).swipeLeftAt}`).assertEqual('true TopRight');
      expect(SWIPE_WAYS.map((w: [string, string, string, string]) => w[3]).join()).assertEqual('TopRight,TopLeft,Left,Right');
      expect(ThemeChoice.of('pixel', new ThemeChoice('material', false)).value()).assertEqual('material#light');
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

    it('the_pinyin_keyboard_is_the_full_one_unless_another_is_chosen', 0, () => {
      const of = (v: string) => settingsOf(new Map<string, preferences.ValueType>([[PINYIN_KEYBOARD, v]])).pinyinKeyboard;
      expect(settingsOf(new Map<string, preferences.ValueType>()).pinyinKeyboard).assertEqual(FULL);
      expect(of(NINE_KEYS)).assertEqual(NINE_KEYS);
      expect(`${of('Keys14')} ${of('ZhuyinNine')} ${of('Keys15')}`).assertEqual('Keys14 ZhuyinNine Full');
    });

    it('key_swipes_past_their_most_read_as_none', 0, () => {
      const of = (v: string) => settingsOf(new Map<string, preferences.ValueType>([[KEY_SWIPES, v]])).keySwipes;
      const own = '@1\tfirst-up\nfull/a.down\tswipe_select\n';
      expect(of(own)).assertEqual(own);
      const long = own + 'x'.repeat(MOST_KEY_SWIPES);
      expect(of(long)).assertEqual('');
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
    it('a_path_in_the_data_directory_is_none_until_the_directory_is_found', 0, () => {
      const side = new Process(new Disk());
      const store = new SettingsStore(side, Writer.KEYBOARD, side, unseen());
      side.dataFound = false;
      // the keyboard told of a field as its process starts: no throw, no path
      expect(store.foundPath('') === undefined).assertTrue();
      side.dataFound = true;
      expect(store.foundPath('engine')).assertEqual('engine');
    });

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

    // the words' may be 2 MB: SettingsStore.of gives every page's store the same texts
    it('a_page_opened_after_another_reads_no_text_again', 0, () => {
      const disk = new Disk();
      const side = new Process(disk);
      const texts = new Map<string, TextRead>();
      const page = (): SettingsStore => new SettingsStore(side, Writer.APP, side, unseen(), false, texts);
      page().put(PHRASES, 'dz,1=北京');
      side.flush();
      page().read();
      const before = side.reads;
      expect(page().read().phrases).assertEqual('dz,1=北京');
      expect(side.reads).assertEqual(before);
      page().put(PHRASES, 'dz,1=上海');
      expect(page().read().phrases).assertEqual('dz,1=上海');
      expect(new SettingsStore(side, Writer.APP, side, unseen()).read().phrases).assertEqual('dz,1=上海');
      expect(side.reads).assertEqual(before + 1);
      // gone meanwhile: said so on a page newly opened, not read as it was
      page().put(PHRASES, 'dz,1=南京');
      side.flush();
      const shown = page();
      expect(shown.read().phrasesOk).assertTrue();
      disk.folder.delete('host/pinyin/customphrase');
      expect(page().read().phrasesOk).assertFalse();
      expect(shown.read().phrases).assertEqual('dz,1=南京');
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
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([[PHRASES, 'dz,1=北京']]));
      const kbSide = new Process(disk);
      // not moved yet: the old key reads
      expect(new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen()).read().phrases).assertEqual('dz,1=北京');
      const appSide = new Process(disk);
      appSide.instant = true;
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      await app.migrate();
      expect(disk.folder.get('host/pinyin/customphrase')).assertEqual('dz,1=北京');
      const moved = disk.files.get('group.1516753898738609155/settings');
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

    // @Uat("WD-43")
    it('a_list_the_keyboard_deleted_from_is_read_again_in_the_app_and_the_keyboard', 0, () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.put(PHRASES, 'a,1=甲\nb,1=乙\n');
      appSide.flush();
      const kbSide = new Process(disk);
      const kb = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen());
      kb.read();
      // written past both stores, under the app's generation
      disk.folder.set('host/pinyin/customphrase', 'b,1=乙\n');
      expect(app.read().phrases).assertEqual('b,1=乙\n');
      expect(kb.read().phrases).assertEqual('b,1=乙\n');
    });

    // @Uat("WD-43")
    it('a_built_in_phrase_deleted_before_the_app_saved_any_is_read_and_saved_over', 0, async (done: Function) => {
      const disk = new Disk();
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([[SOUND, true]]));
      const side = new Process(disk);
      const app = new SettingsStore(side, Writer.APP, side, unseen());
      expect(app.read().phrases).assertEqual('');
      disk.folder.set('host/pinyin/customphrase', 'rq,-1=x\n');
      const kbSide = new Process(disk);
      expect(new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen()).read().phrases).assertEqual('rq,-1=x\n');
      const read = app.read();
      expect(read.phrases).assertEqual('rq,-1=x\n');
      expect(read.phrasesOk).assertTrue();
      const kept = app.put(PHRASES, 'rq,-1=x\na,1=甲\n', (_: string) => {
        putOver(disk.folder.get('host/pinyin/customphrase') === read.phrases);
        disk.folder.set('host/pinyin/customphrase', 'rq,-1=x\na,1=甲\n');
      });
      side.flush();
      await kept;
      expect(app.read().phrases).assertEqual('rq,-1=x\na,1=甲\n');
      done();
    });

    // @Uat("WD-43")
    it('phrases_of_the_old_key_the_keyboard_deleted_from_are_not_moved_back', 0, async (done: Function) => {
      const disk = new Disk();
      const stored = new Map<string, preferences.ValueType>([[PHRASES, 'a,1=甲\nb,1=乙\n']]);
      disk.files.set('group.1516753898738609155/settings', stored);
      const side = new Process(disk);
      side.instant = true;
      const app = new SettingsStore(side, Writer.APP, side, unseen());
      disk.folder.set('host/pinyin/customphrase', 'b,1=乙\n');
      expect(app.read().phrases).assertEqual('b,1=乙\n');
      await app.migrate();
      expect(app.read().phrases).assertEqual('b,1=乙\n');
      expect(disk.folder.get('host/pinyin/customphrase')).assertEqual('b,1=乙\n');
      done();
    });

    it('phrases_of_the_old_key_stay_while_their_file_cannot_be_looked_at', 0, async (done: Function) => {
      const disk = new Disk();
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([['written', true], [PHRASES, 'dz,1=北京']]));
      const side = new Process(disk);
      side.instant = true;
      side.dataFound = false;
      const app = new SettingsStore(side, Writer.APP, side, unseen());
      await app.migrate().catch(() => {});
      expect(disk.files.get('group.1516753898738609155/settings')?.get(PHRASES)).assertEqual('dz,1=北京');
      side.dataFound = true;
      await app.migrate();
      expect(disk.folder.get('host/pinyin/customphrase')).assertEqual('dz,1=北京');
      done();
    });

    // @Uat("WD-43")
    it('a_list_written_over_as_its_page_read_it_or_not_at_all', 0, async (done: Function) => {
      const disk = new Disk();
      const side = new Process(disk);
      const app = new SettingsStore(side, Writer.APP, side, unseen());
      app.put(PHRASES, 'a,1=甲\n');
      side.flush();
      const over = (was: string, text: string) => (_: string) => {
        const same = disk.folder.get('host/pinyin/customphrase') === was;
        if (same) {
          disk.folder.set('host/pinyin/customphrase', text);
        }
        putOver(same);
      };
      const kept = app.put(PHRASES, 'c,1=丙\n', over('a,1=甲\n', 'c,1=丙\n'));
      side.flush();
      await kept;
      expect(app.read().phrases).assertEqual('c,1=丙\n');
      let said = '';
      await app.put(PHRASES, 'd,1=丁\n', over('a,1=甲\n', 'd,1=丁\n')).catch((e: Error) => {
        said = e.message;
      });
      expect(said).assertEqual('刚在别处改过，再改一次');
      expect(app.read().phrases).assertEqual('c,1=丙\n');
      done();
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
      kbSide.unreadableData = ['host/pinyin/customphrase'];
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
      otherSide.unreadableData = ['host/pinyin/customphrase'];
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
      disk.folder.delete('host/pinyin/customphrase');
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
      expect(disk.folder.get('host/pinyin/customphrase')).assertEqual('b,1=乙');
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

    it('a_bar_a_long_press_arranged_is_the_keyboards_until_the_page_writes_one', 0, async (done: Function) => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const imeSide = new Process(disk);
      appSide.instant = true;
      imeSide.instant = true;
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      const ime = new SettingsStore(imeSide, Writer.KEYBOARD, imeSide, unseen());
      ime.read();
      await ime.put(TOOLBAR_BUTTONS, 'undo,|,hide,|,clipboard');
      expect(app.read().toolbar).assertEqual('undo,|,hide,|,clipboard');
      await app.put(TOOLBAR_BUTTONS, 'undo,|,hide');
      expect(ime.read().toolbar).assertEqual('undo,|,hide');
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
      // but for a keyboard with no pack, which asks again at each field
      lone.groupFails = 15501002;
      expect(none.regroup()).assertFalse();
      expect(none.dataReady).assertTrue();
      lone.groupFails = 0;
      expect(none.regroup()).assertTrue();
      expect(none.dataReady).assertFalse();
      expect(none.read().fuzzy.join(',')).assertEqual('L_N');
      expect(none.regroup()).assertFalse();
      // as the emulator throws it
      const spelt = new Process(disk);
      spelt.groupFails = '15501002';
      expect(new SettingsStore(spelt, Writer.APP, spelt, unseen()).shared).assertFalse();
    });

    it('no_group_told_where_there_is_one_hides_and_scatters_nothing', 0, async (done: Function) => {
      const group = 'group.1516753898738609155';
      // [why the group is known to be there, the build always has it, the keyboard's note of files read before]
      const rows: [string, boolean, string][] = [
        ['a release', true, ''],
        ['a debug build that read its files once', false, `["${group}/settings"]`]
      ];
      const wrong: string[] = [];
      for (const r of rows) {
        const holds = (what: string, is: boolean) => {
          if (!is) {
            wrong.push(`${r[0]}: ${what}`);
          }
        };
        const disk = new Disk();
        disk.files.set(`${group}/settings`, new Map<string, preferences.ValueType>([['written', true], [FUZZY, '["L_N"]']]));
        const side = new Process(disk);
        side.groupFails = 15501002;
        const own = new Process(new Disk());
        if (r[2].length > 0) {
          own.write('settings-seen.json', r[2]);
        }
        const ime = new SettingsStore(side, Writer.KEYBOARD, side, new SeenFiles(own), r[1]);
        holds('told as not shared', !ime.shared && ime.astray);
        holds('the defaults are not taken for the settings', !ime.read().appOk);
        await ime.migrate();
        holds('no other directory is taken', side.found.length === 0);
        let refused = false;
        await ime.put(HANDWRITING_OPEN, true).catch(() => {
          refused = true;
        });
        holds('nothing is written elsewhere', refused);
        side.groupFails = 0;
        await ime.migrate();
        holds('the group is found once it is back', side.found.join() === 'true' && ime.shared && !ime.astray);
        holds('and its settings', ime.read().fuzzy.join() === 'L_N');
      }
      expect(wrong.join('\n')).assertEqual('');
      done();
    });

    it('no_group_told_before_the_first_unlock_is_not_final', 0, () => {
      const disk = new Disk();
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([['written', true], [FUZZY, '["L_N"]']]));
      const side = new Process(disk);
      side.groupFails = 15501002;
      const own = new Process(new Disk());
      own.locked = true;
      const ime = new SettingsStore(side, Writer.KEYBOARD, side, new SeenFiles(own));
      expect(ime.shared).assertTrue();
      expect(ime.read().appOk).assertFalse();
      own.locked = false;
      side.groupFails = 0;
      expect(ime.read().fuzzy.join()).assertEqual('L_N');
      expect(ime.shared).assertTrue();
    });

    it('settings_read_empty_before_the_first_unlock_are_not_read_and_not_written_back', 0, async (done: Function) => {
      // the keyboard's note with and without the files it read once
      for (const note of ['["group.1516753898738609155/settings","group.1516753898738609155/settings-ime"]', '']) {
        const disk = new Disk();
        disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([['written', true], [USE_HABITS, false]]));
        disk.files.set('group.1516753898738609155/settings-ime', new Map<string, preferences.ValueType>([['written', true], [CLEAR_DONE, 'r1']]));
        const sandbox = new Disk();
        if (note.length > 0) {
          sandbox.folder.set('settings-seen.json', note);
        }
        const side = new Process(disk);
        side.instant = true;
        side.locked = true;
        const own = new Process(sandbox);
        own.locked = true;
        const ime = new SettingsStore(side, Writer.KEYBOARD, side, new SeenFiles(own));
        let refused = 0;
        // more often than a file is lost after
        for (let i = 0; i < 5; i++) {
          const s = ime.read();
          expect(s.appOk).assertFalse();
          expect(s.useHabits).assertFalse();
          await ime.put(CLEARED_AT, 5).catch(() => refused++);
        }
        expect(refused).assertEqual(5);
        expect(side.puts).assertEqual(0);
        side.locked = false;
        own.locked = false;
        // unlocked in the same process, its empty copy still there
        await ime.put(CLEARED_AT, 6).catch(() => refused++);
        const s = ime.read();
        expect(s.appOk).assertTrue();
        expect(s.useHabits).assertFalse();
        expect(s.clearDone).assertEqual('r1');
        expect(disk.files.get('group.1516753898738609155/settings-ime')?.get(CLEAR_DONE)).assertEqual('r1');
      }
      done();
    });

    it('the_keyboards_own_switch_reads_without_the_apps_file_and_begins_nothing_anew', 0, async (done: Function) => {
      const disk = new Disk();
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([['written', true]]));
      disk.files.set('group.1516753898738609155/settings-ime', new Map<string, preferences.ValueType>([['written', true], [HANDWRITING_OPEN, new Settings().handwritingKept(true)], [CLEAR_DONE, 'r1']]));
      const side = new Process(disk);
      side.instant = true;
      side.unreadable = ['settings'];
      const ime = new SettingsStore(side, Writer.KEYBOARD, side, unseen());
      let s = settingsAfter(new Settings(), ime.read());
      expect(s.handwriting && !s.appOk).assertTrue();
      // neither: as last read, and however often, the keyboard's file is not taken for lost
      side.unreadable = ['settings', 'settings-ime'];
      let refused = 0;
      for (let i = 0; i < 5; i++) {
        s = settingsAfter(s, ime.read());
        expect(s.handwriting).assertTrue();
        await ime.put(HANDWRITING_OPEN, false).catch(() => refused++);
      }
      expect(refused).assertEqual(5);
      side.unreadable = [];
      s = settingsAfter(s, ime.read());
      expect(s.handwriting && s.appOk).assertTrue();
      expect(disk.files.get('group.1516753898738609155/settings-ime')?.get(CLEAR_DONE)).assertEqual('r1');
      // the keyboard's alone reads empty: as it was, and off once that is for good
      disk.files.set('group.1516753898738609155/settings-ime', new Map<string, preferences.ValueType>());
      side.getter('settings-ime', 'group.1516753898738609155', true);
      const on: boolean[] = [];
      for (let i = 0; i < 3; i++) {
        s = settingsAfter(s, ime.read());
        on.push(s.handwriting);
      }
      expect(on.join()).assertEqual('true,true,false');
      done();
    });

    it('a_note_that_does_not_read_is_not_written_over', 0, () => {
      const disk = new Disk();
      disk.files.set('group.1516753898738609155/settings', new Map<string, preferences.ValueType>([['written', true]]));
      const sandbox = new Disk();
      sandbox.folder.set('settings-seen.json', '["group.1516753898738609155/settings-ime"]');
      const own = new Process(sandbox);
      own.unreadableData = ['settings-seen.json'];
      const side = new Process(disk);
      const ime = new SettingsStore(side, Writer.KEYBOARD, side, new SeenFiles(own));
      expect(ime.read().appOk).assertTrue();
      expect(sandbox.folder.get('settings-seen.json')).assertEqual('["group.1516753898738609155/settings-ime"]');
      own.unreadableData = [];
      ime.read();
      expect(sandbox.folder.get('settings-seen.json')).assertContain('"group.1516753898738609155/settings"');
      // nor does it keep the keyboard's own file, gone, from being begun anew
      own.unreadableData = ['settings-seen.json'];
      const later = new SettingsStore(side, Writer.KEYBOARD, side, new SeenFiles(own));
      expect(later.read().imeOk).assertFalse();
      later.read();
      expect(later.read().imeOk).assertTrue();
    });

    it('a_build_with_the_group_and_one_without_leave_each_others_settings_alone', 0, async (done: Function) => {
      const disk = new Disk();
      disk.files.set('/settings', new Map<string, preferences.ValueType>([['written', true], [FUZZY, '["L_N"]']]));
      const side = new Process(disk);
      side.instant = true;
      const app = new SettingsStore(side, Writer.APP, side, unseen());
      await app.migrate();
      expect(app.read().fuzzy.length).assertEqual(0);
      await app.put(FUZZY, '["Z_ZH"]');
      const lone = new Process(disk);
      lone.groupFails = 15501002;
      expect(new SettingsStore(lone, Writer.APP, lone, unseen()).read().fuzzy.join()).assertEqual('L_N');
      done();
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
      expect(clearMessage(true).includes('手动加的词、导入的词\n· 固定、往后排、屏蔽、不再联想、英文里不再自动改的词\n\n留下：\n· 自定义短语')).assertTrue();
      expect(clearMessage(false).includes('留下：\n· 手动加的词')).assertTrue();
      // @Uat("WD-25")
      for (const s of [clearMessage(true), clearMessage(false)]) {
        expect(s.includes('表情和符号面板的「最近」')).assertTrue();
        expect(s.includes('快速输入')).assertTrue();
        expect(s.includes('自动备份一并删掉')).assertTrue();
        expect(s.includes('不能再「退回恢复前」')).assertTrue();
      }
    });

    // @Uat("WD-25")
    it('a_clear_drops_the_restores_and_reverts_not_done_yet_and_says_so', 0, () => {
      const s = new Settings();
      s.appOk = s.imeOk = true;
      s.wordsGen = 7;
      const done: BackupOp = { id: 3, op: RESTORE, name: 'a' };
      const ops: BackupOp[] = [done, { id: 4, op: DELETE, name: 'b' }, { id: 5, op: RESTORE, name: 'c' }, { id: 6, op: REVERT, name: '' }];
      const ask: BackupAsk = { asked: 6, ops: ops };
      s.backupAsk = JSON.stringify(ask);
      s.backupAnswer = '{"asked":3,"done":3,"results":{"3":"restored:0"}}';
      for (const all of [true, false]) {
        expect(clearNotes(s, all).join()).assertEqual('学习备份里点的恢复或退回还没做，清空后不再做。');
        const kept = clearAsk(s, all, 7, 0.5, false, false).find((w: [string, preferences.ValueType]) => w[0] === BACKUP_ASK);
        expect(kept?.[1] as string).assertEqual(JSON.stringify({ asked: 6, ops: ops.slice(0, 2) } as BackupAsk));
      }
      s.backupAsk = JSON.stringify({ asked: 6, ops: ops.slice(0, 2) } as BackupAsk);
      expect(clearNotes(s, true).length).assertEqual(0);
      expect(clearAsk(s, true, 7, 0.5, false, false).some((w: [string, preferences.ValueType]) => w[0] === BACKUP_ASK)).assertFalse();
    });

    // a backup made then would be without it, and a revert would take back what a restore brought
    // @Uat("PR-145")
    it('a_restore_or_a_revert_not_done_yet_is_waited_for', 0, () => {
      const waits = (ops: BackupOp[], answer: string = ''): boolean => {
        const s = new Settings();
        s.backupAsk = JSON.stringify({ asked: 9, ops: ops } as BackupAsk);
        s.backupAnswer = answer;
        return mailWaits(s);
      };
      expect(waits([])).assertFalse();
      expect(waits([{ id: 9, op: RESTORE, name: 'a' }])).assertTrue();
      expect(waits([{ id: 9, op: REVERT, name: '' }])).assertTrue();
      expect(waits([{ id: 9, op: DELETE, name: 'a' }])).assertFalse();
      expect(waits([{ id: 9, op: REVERT, name: '' }], '{"done":9}')).assertFalse();
      const s = new Settings();
      s.clearAsked = '5';
      expect(mailWaits(s)).assertTrue();
    });

    it('a_clear_lands_in_one_change_with_the_export_it_gives_up_and_the_queue_it_drops_or_not_at_all', 0, async () => {
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      app.put(EXPORT_ASKED, 3);
      app.put(WORD_OPS, '[{"op":"add"}]');
      appSide.flush();
      const s = app.read();
      expect(`${s.wordOps.length > 0} ${s.exportAsked}`).assertEqual('true 3');
      s.wordsGen = 7;
      const asks = clearAsk(s, true, 5, 0.5, true, false);
      // the settings page's own clear, as Settings.ets writes it
      const changed = app.change(asks, []);
      appSide.flush();
      await changed;
      const kbSide = new Process(disk);
      const kb = new SettingsStore(kbSide, Writer.KEYBOARD, kbSide, unseen()).read();
      expect(`${clearsAll(clearToDo(kb))} ${kb.wordOps.length} ${kb.exportAsked}`).assertEqual('true 0 0');
      // the app's file not read: nothing written, the clear nor its drops
      const late = new Process(disk);
      late.unreadable = ['settings'];
      let refused = false;
      await new SettingsStore(late, Writer.APP, late, unseen()).change(clearAsk(s, true, 6, 0.5, true, false), [])
        .catch(() => {
          refused = true;
        });
      expect(`${refused} ${late.puts}`).assertEqual('true 0');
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
      // a task later: every step of the flush has run, however many awaits it takes
      await new Promise<void>((r: () => void) => setTimeout(r, 0));
      // once it is, one that reads empty did not load
      const empty = new Process(new Disk());
      expect(new SettingsStore(empty, Writer.APP, empty, new SeenFiles(own)).read().appOk).assertFalse();
    });

    it('a_backup_has_the_keyboards_handwriting_and_a_restores_holds_till_it_is_turned_again', 0, () => {
      const disk = new Disk();
      const store = (writer: Writer): SettingsStore => {
        const p = new Process(disk);
        p.instant = true;
        return new SettingsStore(p, writer, p, new SeenFiles(p));
      };
      const app = store(Writer.APP);
      const keyboard = store(Writer.KEYBOARD);
      const turn = (on: boolean) => keyboard.put(HANDWRITING_OPEN, keyboard.read().handwritingKept(on));
      app.put(FUZZY, '[]');
      expect(app.appValues()?.has(HANDWRITING_OPEN)).assertFalse();
      turn(true);
      expect(app.appValues()?.get(HANDWRITING_OPEN)).assertEqual(true);
      app.change([[HANDWRITING_OPEN, false]], []);
      expect(keyboard.read().handwriting).assertFalse();
      turn(true);
      expect(keyboard.read().handwriting).assertTrue();
      // another setting's change leaves it
      app.change([[FUZZY, '[]']], []);
      expect(keyboard.read().handwriting).assertTrue();
      app.change([], [HANDWRITING_OPEN]);
      expect(keyboard.read().handwriting).assertFalse();
    });

    it('the_split_pages_mask_is_the_keyboards_and_shown_again_from_the_apps_row', 0, () => {
      const disk = new Disk();
      const store = (writer: Writer): SettingsStore => {
        const p = new Process(disk);
        p.instant = true;
        return new SettingsStore(p, writer, p, new SeenFiles(p));
      };
      const app = store(Writer.APP);
      const keyboard = store(Writer.KEYBOARD);
      const keep = (hint: string) => keyboard.put(ZONES_HINT, keyboard.read().zonesHintKept(hint));
      expect(keyboard.read().zonesHint).assertEqual('');
      keep('1-early');
      expect(keyboard.read().zonesHint).assertEqual('1-early');
      keep('2');
      // the app may not write it, nor the keyboard the app's row
      expect(app.appValues()?.has(ZONES_HINT)).assertFalse();
      // 「再显示一次」: what the keyboard kept before counts no more
      app.put(ZONES_HINT_AGAIN, 7);
      expect(keyboard.read().zonesHint).assertEqual('');
      keep('1');
      expect(keyboard.read().zonesHint).assertEqual('1');
    });

    it('the_systems_row_is_the_keyboards_to_tell_each_way_up', 0, () => {
      const disk = new Disk();
      const store = (writer: Writer): SettingsStore => {
        const p = new Process(disk);
        p.instant = true;
        return new SettingsStore(p, writer, p, new SeenFiles(p));
      };
      const app = store(Writer.APP);
      expect(`${app.read().systemRows}`).assertEqual('-1,-1');
      store(Writer.KEYBOARD).put(SYSTEM_ROWS[1], 0);
      expect(`${app.read().systemRows}`).assertEqual('-1,0');
      expect(app.appValues()?.has(SYSTEM_ROWS[1])).assertFalse();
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

    // @Uat("WD-58")
    it('voice_asks_to_remember_unless_turned_off_the_counts_the_keyboards_own', 0, () => {
      expect(settingsOf(new Map()).voiceAsk).assertTrue();
      const app = new Map<string, preferences.ValueType>([[VOICE_ASK, false], [VOICE_ASK_SHOWN, 9]]);
      const ime = new Map<string, preferences.ValueType>([[VOICE_ASK_SHOWN, 3], [VOICE_ASK_TAKEN, 2], [VOICE_ASK_HINTED, true]]);
      const s = Settings.from((key: string, no: preferences.ValueType) => app.get(key) ?? no,
        (key: string, no: preferences.ValueType) => ime.get(key) ?? no);
      expect(`${s.voiceAsk} ${s.voiceAskShown} ${s.voiceAskTaken} ${s.voiceAskHinted}`).assertEqual('false 3 2 true');
    });

    it('voice_settings_read_as_androids_and_the_writing_has_a_file_of_its_own', 0, () => {
      const s = settingsOf(new Map());
      expect(s.spaceHold === 'Voice' && s.langKey && s.voicePause && !s.voiceUnitSymbols).assertTrue();
      expect(s.voiceEndMark).assertEqual('Auto');
      const set = settingsOf(new Map<string, preferences.ValueType>([[SPACE_LONG_PRESS, 'Enumerate'], [VOICE_PAUSE, false],
        [VOICE_END_MARK, 'Drop'], [VOICE_UNIT_SYMBOLS, true]]));
      expect(set.spaceHold).assertEqual('Enumerate');
      expect(set.voicePause).assertFalse();
      expect(settingsOf(new Map<string, preferences.ValueType>([[SPACE_LONG_PRESS, 'Later']])).spaceHold).assertEqual('Voice');
      expect(set.voiceEndMark).assertEqual('Drop');
      expect(set.voiceUnitSymbols).assertTrue();
      expect(settingsOf(new Map<string, preferences.ValueType>([[VOICE_END_MARK, 'Later']])).voiceEndMark).assertEqual('Auto');
      expect(s.voiceSensitivity).assertEqual('Normal');
      expect(s.voiceMarksAsSpaces).assertFalse();
      const sensitive = settingsOf(new Map<string, preferences.ValueType>([[VOICE_SENSITIVITY, 'Higher'], [VOICE_MARKS_AS_SPACES, true]]));
      expect(sensitive.voiceSensitivity).assertEqual('Higher');
      expect(sensitive.voiceMarksAsSpaces).assertTrue();
      expect(settingsOf(new Map<string, preferences.ValueType>([[VOICE_SENSITIVITY, 'Loudest']])).voiceSensitivity).assertEqual('Normal');
      const disk = new Disk();
      const appSide = new Process(disk);
      const app = new SettingsStore(appSide, Writer.APP, appSide, unseen());
      app.read();
      app.put(VOICE_WRITING, '微信\tWeChat\n');
      appSide.flush();
      expect(disk.folder.get('host/voice/writing.txt')).assertEqual('微信\tWeChat\n');
      const kb = new Process(disk);
      const read = new SettingsStore(kb, Writer.KEYBOARD, kb, unseen()).read();
      expect(read.voiceWritingOk).assertTrue();
      expect(read.voiceWritingGen > 0).assertTrue();
      expect(read.voiceWriting).assertEqual('微信\tWeChat\n');
      kb.unreadableData = ['host/voice/writing.txt'];
      const failed = new SettingsStore(kb, Writer.KEYBOARD, kb, unseen()).read();
      expect(failed.voiceWritingOk).assertFalse();
      expect(settingsAfter(read, failed).voiceWriting).assertEqual('微信\tWeChat\n');
      // contract: the key both processes' stores and an older version's keep the file's generation under
      expect(VOICE_WRITING_GEN).assertEqual('voice_writing_gen');
    });
  });
}
