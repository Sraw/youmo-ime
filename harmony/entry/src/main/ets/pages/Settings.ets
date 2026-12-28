// The settings, under Android's names and defaults (docs/settings.md); the keyboard reads them at
// the next field it opens on.
import { common } from '@kit.AbilityKit';
import { taskpool } from '@kit.ArkTS';
import { preferences } from '@kit.ArkData';
import { ALWAYS_HANDLE, BOARD_STYLES, FLOATING_HANDLE, SPLIT_DOCK, styleKey, STYLES, underKey, WIDE_SIDE } from '../common/StyleSettings';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  AuxImport, AuxKept, auxCodeImport, auxCodeImported, autoModelLevel, Engine, KeyboardChoice, KeyboardChoices, LayoutPage, LayoutPut, nearestLevel, RareChars, SchemeRow,
  keyboardStylePicked, keyboardStyleRow, splitDockOffered, StoredStyle
} from 'libyoumo_ohos.so';
import { fileIo, picker } from '@kit.CoreFileKit';
import { readWhole } from '../common/Files';
import { rareCharsOf, withEngine } from '../common/AppEngine';
import { SystemThemes, ThemeShelf } from '../common/DrawnTheme';
import { APP_IMPORTS } from '../common/PackImports';
import { layoutPageOf } from '../common/KeyboardChoices';
import { layoutSettings, LayoutWrite, TABLE_IMS } from '../common/Layouts';
import {
  ABBREVIATIONS, AUX_BUTTON, AUX_CODE, AUX_CODES, AUX_DIRECT, AUX_IMPORTED, AUX_MODE, BUILT_IN_PHRASES, CANDIDATE_READING, CHAIZI, Correction, CORRECTIONS, correctionsSaid, EMOJI, FILTER_WAYS, FUZZY_EVEN, SYMBOLS, LATIN_WORDS, MODEL_LEVEL, MODEL_LEVELS, PREDICTION,
  READING_STYLES, SHUANGPIN_UNPAIRED_SLIPS, SPACE_PICKS_PREDICTION, STROKE_MODE, STROKE_SINGLE_COUNTS, STROKE_SINGLES, TONE_MODE,
  CategoryAsk, CLIPBOARD_PAGE, EngineOption, LearnedItemsParams, SETTINGS_PAGE, WordListParams,
  ENGLISH, ENGLISH_AUTO_SPACE, ENGLISH_SUGGEST, METHODS_PAGE, nameOf, optionIn, PINYIN, SHUANGPIN, SHUANGPIN_KEYS_SHOWN, SHUANGPIN_SCHEME,
  autoSelectPuts, inSentences, topOnNextIn,
  PHRASES_PAGE, storedAs, VOICE_PAGE, KEY_LABELS, TABLE_SETTINGS, TableSettings, WUBI, WUBI_PINYIN, WUBI_VERSION,
} from '../common/InputMethods';
import { rareHeld } from '../common/RareChars';
import { Restores } from '../common/Restores';
import { schemeChosen, schemeRead, schemesOf } from '../common/Schemes';
import {
  DRAWS_GLIDE, DRAWS_STROKES, EMOJI_TONE, EMOJI_TONES, ENGLISH_AUTO_CAPS, FEEDBACK_MODES, FOLLOW_DARK, FUZZY, FUZZY_PAIRS, fuzzyToggled,
  HANDWRITING_PAUSE, HAPTIC, KEY_DRAWING, KEY_DRAWINGS, LONG_PRESS_DELAY, LONG_PRESS_LEVELS, PAUSES, Settings, SettingsStore, ThemeChoice, SOUND,
  SPACE_MOVES, STROKE_LIFT, STROKE_LIFTS, STROKE_PLAIN_KEYS, SWIPE_GUARD_TYPING, SWIPE_WAYS, USE_HABITS, LANG_KEY, SPACE_HOLDS, SPACE_LONG_PRESS,
  MULTI_TAPS, T9_ENGLISH, T9_ENGLISH_TYPINGS, T9_MULTI_TAP, AUTO_PAIRS, ENTER_SENDS, DOUBLE_SPACE, DOUBLE_SPACES, LETTER_CASE, LETTER_CASES,
  POPUP_ON_KEY_PRESS, NO_SHARED_DATA, Writer, DISABLED
} from '../common/Settings';
import { clearAsk, clearMessage, clearNotes, clearStatus } from '../common/ClearLearned';
import { BUZZ_KEYS, BUZZ_LEVELS, BUZZ_NAMES, FOLLOW_THEME, KEY_SOUND_SOURCE, SOUND_VOLUME } from '../common/FxSettings';
import { AUTO_BACKUP } from '../common/KeptBackups';
import { exportFailed, exportReady, exportUnsaved, sweepFiles, working } from '../common/WordFiles';
import { ITEM_LISTS, ListsRead, TABLE_BLOCKS, WORD_KINDS, WordLists, WORDS_ASKED } from '../common/Words';
import {
  BLUE, CARD, Chevron, GREY, HINT, HINT_TEXT, INSETS, LINE, longChoices, MAX_WIDTH, PAGE, PageBar, pickRow, SwitchLine, TEXT
} from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const HOME_TITLE = '设置';
// pickRow's choices of what is kept as a number or a flag
const LONG_PRESS_CHOICES: string[][] = LONG_PRESS_LEVELS.map((l: [number, string]): string[] => [`${l[0]}`, l[1]]);
const BUZZ_CHOICES: string[][] = BUZZ_NAMES.map((n: string, i: number): string[] => [`${i}`, n]);
const KEY_SOUND_SOURCES: string[][] = [[FOLLOW_THEME, '跟随主题'], ['System', '系统']];
// Android's im_not_for over the two zhuyin keyboards
const NOT_ZHUYIN = '。不适用：注音九键、注音全键盘。';

// a page of the settings, as Android's home lists them; one with a url is a page of its own
interface Category {
  key: string;
  title: string;
  summary: string;
  icon: Resource;
  tint: ResourceColor;
  url?: string;
}

const CATEGORIES: Category[] = [
  { key: 'methods', title: '输入法', summary: '添加、排序，每种输入法自己的选项', icon: $r('sys.symbol.globe_and_keyboard'), tint: '#0A59F7' },
  { key: 'typing', title: '通用输入', summary: '各输入法共用：联想、表情、滑行、模糊音', icon: $r('sys.symbol.textformat'), tint: '#5E5CE6' },
  {
    key: 'words', title: '词库与短语', summary: '你的词、导入的词库、自定义短语、常用词、生僻字屏蔽、学到的东西和它的备份',
    icon: $r('sys.symbol.book'), tint: '#E8892B'
  },
  { key: 'look', title: '外观', summary: '主题、布局、键盘大小，分体、悬浮', icon: $r('sys.symbol.paintpalette'), tint: '#D9418C' },
  { key: 'keys', title: '按键', summary: '长按、上滑和下滑、空格键、键上的字符和快捷键', icon: $r('sys.symbol.keyboard'), tint: '#5B6B82' },
  {
    key: 'voice', title: '语音输入', summary: '语音包、怎么开始说话、句末句号、语音写法、麦克风权限', icon: $r('sys.symbol.mic'), tint: '#E84026',
    url: VOICE_PAGE
  },
  { key: 'sound', title: '声音与振动', summary: '按键音、振动', icon: $r('sys.symbol.speaker_wave_3'), tint: '#2DA84A' },
  { key: 'clip', title: '剪贴板与表情', summary: '剪贴板历史、表情肤色', icon: $r('sys.symbol.text_clipboard'), tint: '#D99A00' },
  {
    key: 'hardware', title: '实体键盘', summary: '候选窗、快捷键、每页候选数', icon: $r('sys.symbol.keyboard_badge_gearshape'), tint: '#44546A',
    url: 'pages/HardwareKeyboard'
  },
  {
    key: 'backup', title: '备份与恢复', summary: '设置、词、学到的、短语、主题和布局存成一个文件', icon: $r('sys.symbol.archivebox'), tint: '#0098A8',
    url: 'pages/Backup'
  },
  { key: 'about', title: '关于', summary: '版本、使用说明、隐私政策、许可、诊断', icon: $r('sys.symbol.info_circle'), tint: '#7D8590', url: 'pages/About' }
];

interface RowText {
  title: string;
  summary: string;
}

// a row that opens a page
interface LinkRow extends RowText {
  id: string;
  go: () => void;
}

// [on] written as [yes], off as [no], under [key], the row's id too
interface SwitchRow extends RowText {
  key: string;
  on: boolean;
  yes: preferences.ValueType;
  no: preferences.ValueType;
}

// why the rows 整句连打 turns off are grey
const IN_SENTENCES = '开着整句连打时不起作用';

// an engine's flag, [value] as it is
interface FlagRow extends RowText {
  option: EngineOption;
  value: string;
}

// a choice of the app's, each of [choices] its value and text
interface ChoiceRow extends RowText {
  key: string;
  choices: string[][];
  value: string;
  // greyed out where it means nothing (Android's enableUiOn)
  offered: boolean;
}

// an engine's choice
interface OptionRow extends RowText {
  option: EngineOption;
  choices: string[][];
  value: string;
}

// an input method's keyboards, by its layouts' slot
interface KeyboardRow extends RowText {
  im: string;
  id: string;
}

// whether the text pack has 五笔 98, once asked: asking opens an engine
let hasWubi98: boolean | undefined = undefined;
// PackImports.packs when it was asked
let wubi98Pack: number = 0;
// the same of 辅助码's schemes it has no table for
let auxLacking: string[] | undefined = undefined;
let auxPack: number = 0;

// the engine's own bound too: past it the file is no table
const AUX_MAX_FILE = 8 * 1024 * 1024;

// a table is up to 8 MB parsed (and on import sorted and synced to disk): not on the UI thread
@Concurrent
function auxCountTask(dir: string): AuxKept {
  return auxCodeImported(dir);
}

@Concurrent
function auxImportTask(dir: string, bytes: Uint8Array): AuxImport {
  return auxCodeImport(dir, bytes);
}

@Entry
@ComponentV2
struct SettingsPage {
  private store: SettingsStore | undefined = undefined;
  @Local s: Settings = new Settings();
  // which page of the settings this is: '' the home
  @Local cat: string = '';
  // the user's layouts and what each input method may choose, and what they were read for
  private layoutsOf: string = '';
  private layoutsRead: LayoutPage | undefined = undefined;
  private readonly keyboardsRead: Map<string, KeyboardChoices | null> = new Map();
  private readonly read: ListsRead = new ListsRead();
  // 生僻字屏蔽's summary, and the file it counts
  @Local rare: string = '';
  private rareCounted: string | undefined = undefined;
  @Local fuzzyOpen: boolean = false;
  @Local correctionsOpen: boolean = false;
  // 辅助码's imported table: how many characters
  @Local auxChars: number = 0;
  @Local auxOnLuan17: boolean = false;
  @Local schemes: string[][] = [];
  @Local scheme: string = SHUANGPIN_SCHEME.values[0];
  // a count begun before an import lands may read the old table and finish after it: only the latest is kept
  private auxSeq: number = 0;
  // whether the text pack has 98's tables
  @Local wubi98: boolean = false;
  // 辅助码's schemes the text pack has no table for
  @Local auxLacking: string[] = [];
  @Local refused: number = 0;
  private readonly scroller: Scroller = new Scroller();
  private toEnd: boolean = false;
  @Local clearing: boolean = false;
  @Local clearAll: boolean = false;
  // the export not saved yet goes too
  @Local clearExport: boolean = false;

  aboutToAppear(): void {
    this.store = SettingsStore.of(this.getUIContext().getHostContext() as common.UIAbilityContext, Writer.APP);
    this.s = this.store.read();
    const asked = this.getUIContext().getRouter().getParams() as CategoryAsk | undefined;
    this.cat = asked?.cat ?? '';
    this.toEnd = asked?.toEnd === true;
  }

  // the data directory is found after the ability starts: a page shown before that counts at its next showing
  private countAux(): void {
    const dir = this.store?.foundPath('engine');
    if (dir === undefined) {
      return;
    }
    const seq = ++this.auxSeq;
    taskpool.execute(auxCountTask, dir).then((n: Object) => {
      if (seq === this.auxSeq) {
        this.auxChars = (n as AuxKept).chars;
        this.auxOnLuan17 = (n as AuxKept).onLuan17;
      }
    }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'aux codes: %{public}s', e.message));
  }

  private auxSaid(): string {
    if (this.auxChars === 0) {
      return '还没有导入：选一个文本文件，每行一个字和它的码（「字=码」，或用制表符、空格隔开），替换上次导入的';
    }
    const count = `已导入 ${this.auxChars} 个字；再导入一个文件就替换`;
    // only one using 乱序17 is told why it has no 形 with the table
    return this.auxOnLuan17 || optionIn(this.s.options, SHUANGPIN_SCHEME) !== 'Luan17' ? count : `${count}\n乱序17 上用不了：这份码表的字母不是按声母编的（自然码、鹤形、墨奇的是）`;
  }

  private async importAuxCode(): Promise<void> {
    const toast = (message: string): void => this.getUIContext().getPromptAction().showToast({ message: message });
    const dir = this.store?.foundPath('engine');
    if (dir === undefined) {
      toast('没有导入：数据目录还没准备好，稍后再试');
      return;
    }
    // the app's own directory then, which the keyboard never reads
    if (this.store?.shared !== true) {
      toast('导入不了辅助码：读不到和键盘共用的数据目录');
      return;
    }
    try {
      const context = this.getUIContext().getHostContext() as common.UIAbilityContext;
      const uris = await new picker.DocumentViewPicker(context).select({ maxSelectNumber: 1 });
      if (uris.length === 0) {
        return;
      }
      const file = fileIo.openSync(uris[0], fileIo.OpenMode.READ_ONLY);
      let bytes: Uint8Array | undefined;
      try {
        bytes = readWhole(file.fd, AUX_MAX_FILE);
      } finally {
        fileIo.closeSync(file);
      }
      const done: AuxImport = bytes === undefined ?
        { failure: 'too_large', chars: 0, codes: 0, skipped: 0, onLuan17: false } : await taskpool.execute(auxImportTask, dir, bytes) as AuxImport;
      if (done.failure === undefined || done.failure === null) {
        this.auxSeq++;
        this.auxChars = done.chars;
        this.auxOnLuan17 = done.onLuan17;
      }
      toast(done.failure === undefined || done.failure === null ? `导入了 ${done.chars} 个字（${done.codes} 个码），${done.skipped} 行读不懂跳过了` :
        done.failure === 'too_large' ? '没有导入：文件太大' : done.failure === 'too_many' ? '没有导入：编码太多' :
        done.failure === 'empty' ? '没有导入：没有一行是一个字和它的码（「字=码」或「字 码」）' :
          done.failure === 'not_text' ? '没有导入：不是 UTF-8 文本文件' : '没有导入：存不下');
    } catch (e) {
      toast(`没能导入：${(e as Error).message}`);
    }
  }

  private uncounted(e?: Error): void {
    if (e !== undefined) {
      hilog.warn(DOMAIN, TAG, 'rare characters: %{public}s', e.message);
    }
    this.rare = '';
    this.rareCounted = undefined;
  }

  // 「关」 or how many are held, counted off this thread
  private countRare(s: Settings): void {
    if (!s.rareCharsOk) {
      this.uncounted();
      return;
    }
    if (s.rareChars === this.rareCounted) {
      return;
    }
    this.rareCounted = s.rareChars;
    const said = (summary: string): void => {
      if (this.rareCounted === s.rareChars) {
        this.rare = summary;
      }
    };
    // none kept is off, with nothing to count
    if (s.rareChars.length === 0) {
      said('关');
      return;
    }
    try {
      rareCharsOf(this.getUIContext().getHostContext() as common.UIAbilityContext, s.rareChars).then((page: RareChars | null) => {
        const state = page?.state();
        said(state === undefined ? '' : state.on && !state.newer ? rareHeld(state.held) : '关');
      }).catch((e: Error) => this.uncounted(e));
    } catch (e) {
      this.uncounted(e as Error);
    }
  }

  // back from the keyboard: what it wrote meanwhile (a clear done, the word lists); and the lists asked for again, so
  // the counts follow the typing (the keyboard lists them only when asked). Only what this category shows is counted.
  onPageShow(): void {
    if (this.store === undefined) {
      return;
    }
    this.layoutsOf = '';
    this.s = this.store.read();
    if (this.cat === 'words') {
      if (this.store.shared && this.s.appOk) {
        this.put(WORDS_ASKED, `${Date.now()}`);
      }
      this.countRare(this.s);
    } else if (this.cat === 'typing') {
      this.countAux();
      if (auxLacking === undefined || auxPack !== APP_IMPORTS.packs) {
        auxPack = APP_IMPORTS.packs;
        try {
          auxLacking = withEngine(this.getUIContext().getHostContext() as common.UIAbilityContext, (e: Engine) => e.auxCodesLacking());
        } catch (e) {
          hilog.error(DOMAIN, TAG, 'aux codes: %{public}s', (e as Error).message);
        }
      }
      this.auxLacking = auxLacking ?? [];
    } else if (this.cat === 'methods') {
      if (wubi98Pack !== APP_IMPORTS.packs) {
        wubi98Pack = APP_IMPORTS.packs;
        hasWubi98 = undefined;
      }
      if (hasWubi98 === undefined && (this.s.methods.includes(WUBI) || this.s.methods.includes(WUBI_PINYIN))) {
        try {
          hasWubi98 = withEngine(this.getUIContext().getHostContext() as common.UIAbilityContext, (e: Engine) => e.hasWubi98());
        } catch (e) {
          hilog.error(DOMAIN, TAG, '98: %{public}s', (e as Error).message);
        }
      }
      this.wubi98 = hasWubi98 ?? false;
      this.readSchemes();
    }
  }

  onBackPress(): boolean {
    if (this.clearing) {
      this.clearing = false;
      return true;
    }
    return false;
  }

  // several keys of one choice at once, as put
  private putAll(puts: [string, preferences.ValueType][]): void {
    const store = this.store;
    if (store === undefined) {
      return;
    }
    if (!this.s.appOk) {
      this.s = store.read();
      if (!this.s.appOk) {
        this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
        return;
      }
    }
    const flushed = store.change(puts, []);
    this.s = store.read();
    flushed.catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s', e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  // read back at once, before the flush: a second change made meanwhile builds on this one
  // true once written
  private put(key: string, value: preferences.ValueType): Promise<boolean> {
    const store = this.store;
    if (store === undefined) {
      return Promise.resolve(false);
    }
    // a value built from one that did not read (the fuzzy pairs) would write defaults over the file: read it again,
    // and refuse while it still does not read (as the phrase and word pages)
    if (!this.s.appOk) {
      this.s = store.read();
      if (!this.s.appOk) {
        this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没保存，稍后再试' });
        return Promise.resolve(false);
      }
    }
    const flushed = store.put(key, value);
    this.s = store.read();
    return flushed.then(() => true).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'settings %{public}s: %{public}s', key, e.message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
      return false;
    });
  }

  private askRestart(): void {
    this.getUIContext().showAlertDialog({
      message: '原来的设置会丢掉：主题、模糊音等回到默认，「用我的输入习惯」先关着，排着的改动不做了。自定义短语、常用词、生僻字屏蔽、学到的词和没存走的导出留着；自己的布局也留着，要重新选。',
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '重置', action: () => {
          const store = this.store;
          store?.restart().then(() => {
            this.s = store.read();
          }).catch((e: Error) => {
            hilog.error(DOMAIN, TAG, 'settings restart: %{public}s', e.message);
            this.getUIContext().getPromptAction().showToast({ message: `没能重置：${e.message}` });
          });
        }
      }
    });
  }

  private fuzzySummary(): string {
    if (this.s.fuzzy.length === 0) {
      return '未开启';
    }
    return FUZZY_PAIRS.filter((p: string[]) => this.s.fuzzy.includes(p[0])).map((p: string[]) => p[1]).join('，');
  }

  private toggleFuzzy(name: string, on: boolean): void {
    const ticked = fuzzyToggled(this.s.fuzzy, name, on);
    if (ticked !== undefined) {
      this.put(FUZZY, JSON.stringify(ticked));
    }
  }

  // read anew where the settings it goes by change, and each time the page shows; undefined where the layouts do not list
  private layouts(): LayoutPage | undefined {
    const of = JSON.stringify([layoutSettings(this.s), this.s.scheme]);
    if (of !== this.layoutsOf) {
      this.layoutsOf = of;
      this.keyboardsRead.clear();
      this.layoutsRead = undefined;
      try {
        this.layoutsRead = this.store === undefined ? undefined : layoutPageOf(this.store.dataFiles.home(), this.s);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', (e as Error).message);
        this.layoutsOf = '';
      }
    }
    return this.layoutsRead;
  }

  private keyboardsOf(im: string): KeyboardChoices | null {
    const page = this.layouts();
    const read = this.keyboardsRead.get(im);
    if (read !== undefined) {
      return read;
    }
    const all = page?.keyboards(im) ?? null;
    this.keyboardsRead.set(im, all);
    return all;
  }

  // 双拼方案's choices, and which is typed with where the one chosen does not read
  private readSchemes(): void {
    const stored = optionIn(this.s.options, SHUANGPIN_SCHEME);
    this.scheme = schemeRead(this.store, stored).stored;
    this.schemes = schemesOf(this.store, stored).filter((r: SchemeRow) => r.reads).map((r: SchemeRow) => [r.stored, r.name]);
  }

  // a user's layout may have a long name
  @Builder
  keyboards(r: KeyboardRow) {
    pickRow({
      title: r.title, summary: r.summary, choices: this.keyboardRows(r.im), value: this.keyboardsOf(r.im)?.now ?? '',
      said: this.keyboardsOf(r.im) === null ? '读不出布局' : '',
      id: `settings-${r.id}-keyboard`, offered: this.keyboardsOf(r.im) !== null, wide: this.long(this.keyboardRows(r.im)),
      pick: (i: number) => this.pickKeyboard(r.im, i)
    })
  }

  private keyboardRows(im: string): string[][] {
    return (this.keyboardsOf(im)?.choices ?? []).map((k: KeyboardChoice) => [k.value, k.name]);
  }

  private pickKeyboard(im: string, i: number): void {
    const all = this.keyboardsOf(im);
    if (all !== null && all.choices[i].value !== all.now) {
      (this.layouts()?.choose(im, all.choices[i].value) ?? []).forEach((w: LayoutPut) => this.put(w.key, w.value));
    }
  }

  private long(choices: string[][]): boolean {
    return longChoices(this.getUIContext(), choices);
  }

  // as the keyboard last listed them
  private listed(count: (lists: WordLists) => number): string {
    if (this.store !== undefined && !this.store.shared) {
      return '读不到键盘里的词';
    }
    const lists = this.read.of(this.s.words);
    return lists.at === 0 ? '用键盘打一次字后显示' : `${count(lists)} 个`;
  }

  private openClear(): void {
    if (this.store !== undefined) {
      this.s = this.store.read();
    }
    this.clearAll = false;
    this.clearExport = false;
    this.clearing = true;
  }

  // read again as the user confirms: a clear asked over files that do not read would be asked over defaults
  private clear(): void {
    this.clearing = false;
    const store = this.store;
    if (store === undefined) {
      return;
    }
    // as the dialog showed it: an export that failed since still keeps the keyboard from clearing
    const dropExport = exportFailed(this.s) || (exportReady(this.s) && this.clearExport);
    const dropUnsaved = exportUnsaved(this.s) !== undefined && this.clearExport;
    this.s = store.read();
    const asks = clearAsk(this.s, this.clearAll, Date.now(), Math.random(), dropExport, dropUnsaved);
    if (asks.length === 0) {
      this.getUIContext().getPromptAction().showToast({ message: '没能读出设置，这次没清，稍后再试' });
      return;
    }
    // one write: the keyboard must not see the clear without the export's drop or the queue's reset it goes with
    store.change(asks, []).then(() => {
      this.s = store.read();
      if (store.shared) {
        new Restores(this.getUIContext().getHostContext() as common.Context).dropUndo()
          .catch((e: Error) => hilog.error(0x5970, 'youmo', 'undo not dropped: %{public}s', e.message));
      }
      if (this.s.appOk && this.s.imeOk) {
        sweepFiles(store.mailFiles, this.s, working);
      }
    }).catch((e: Error) => {
      hilog.error(DOMAIN, TAG, 'clear: %{public}s', e.message);
      this.s = store.read();
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${e.message}` });
    });
  }

  // Android's dialog: what goes and what stays, and 「全部清空」 with how many blocked words it brings back
  @Builder
  clearForm() {
    Column({ space: 12 }) {
      Text('清空学到的').fontSize(20).fontWeight(FontWeight.Medium)
      Text(clearMessage(this.clearAll)).fontSize(15).id('clear-message')
      ForEach(clearNotes(this.s, this.clearAll), (n: string) => {
        Text(n).fontSize(13).fontColor(HINT_TEXT)
      }, (n: string) => n)
      if (exportUnsaved(this.s) !== undefined) {
        Row() {
          Checkbox({ name: 'clear-export' })
            .select(this.clearExport)
            .onChange((on: boolean) => this.clearExport = on)
            .id('clear-export')
          Text('还有一份导出没存走，里面有你常打的字：一起删掉').fontSize(15).layoutWeight(1)
        }
      }
      Row() {
        Checkbox({ name: 'clear-all' })
          .select(this.clearAll)
          .onChange((on: boolean) => this.clearAll = on)
          .enabled(this.s.imeOk && this.s.wordsGen > 0)
          .id('clear-all')
        Column({ space: 2 }) {
          Text('全部清空（回到刚装好）').fontSize(15)
          if (!this.s.imeOk) {
            Text('没能读出键盘列的词，稍后再试').fontSize(13).fontColor(GREY)
          } else if (this.s.wordsGen === 0) {
            Text('还没用键盘打过字：打几个字再回来').fontSize(13).fontColor(GREY)
          } else if (this.read.of(this.s.words).blockedThatReturn() > 0) {
            Text(`屏蔽的 ${this.read.of(this.s.words).blockedThatReturn()} 个词会重新出现`).fontSize(13).fontColor(GREY)
          }
        }
        .alignItems(HorizontalAlign.Start)
      }
      Row({ space: 12 }) {
        Blank()
        Button('取消').buttonStyle(ButtonStyleMode.NORMAL).onClick(() => this.clearing = false).id('clear-cancel')
        Button('清空').role(ButtonRole.ERROR).onClick(() => this.clear()).id('clear-ok')
      }
      .width('100%')
    }
    .alignItems(HorizontalAlign.Start)
    .padding(24)
    .width('100%')
  }

  @Builder
  section(title: string) {
    Text(title).fontSize(14).fontColor(GREY).fontWeight(FontWeight.Medium).margin({ left: 16, top: 20, bottom: 8 })
  }

  // one object literal for these builders too (Look.ets's pickRow says why): [value] and [on] follow the settings
  @Builder
  row(r: RowText) {
    Column({ space: 2 }) {
      Text(r.title).fontSize(16)
      if (r.summary.length > 0) {
        Text(r.summary).fontSize(13).fontColor(GREY)
      }
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
  }

  @Builder
  switchRow(r: SwitchRow) {
    SwitchLine({
      title: r.title, summary: r.summary, on: r.on, name: `settings-${r.key}`, put: (now: boolean) => this.put(r.key, now ? r.yes : r.no)
    })
  }

  // 滑动方向: the four switches as one row, left and right greyed while 滑行输入 takes them
  @Builder
  waysRow() {
    Column({ space: 4 }) {
      // in a Row as every row(): its layoutWeight straight in this Column took the scroll's whole height
      Row() {
        this.row({ title: '滑动方向', summary: this.s.drawing === DRAWS_GLIDE ? '在键上划选了滑行输入时不能左右滑' : '' })
      }
      .width('100%')
      // wraps where four do not fit: a narrow fold or large text cut 右滑 off
      Flex({ wrap: FlexWrap.Wrap }) {
        ForEach(SWIPE_WAYS, (w: [string, string, string, string], i: number) => {
          Row() {
            Checkbox({ name: w[0] })
              .select([this.s.swipeUp, this.s.swipeDown, this.s.swipeLeft, this.s.swipeRight][i])
              .enabled(i < 2 || this.s.drawing !== DRAWS_GLIDE)
              .onChange((on: boolean) => this.put(w[0], on))
              // the box is named by its way, not left to the text beside it
              .accessibilityText(w[1])
              .id(`settings-${w[0]}`)
            Text(w[1]).fontColor(i < 2 || this.s.drawing !== DRAWS_GLIDE ? undefined : GREY)
              .accessibilityLevel('no')
          }
          .margin({ right: 16 })
        }, (w: [string, string, string, string]) => w[0])
      }
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .padding({ top: 8, bottom: 8 })
    .id('settings-swipe-ways')
  }

  @Builder
  choiceRow(r: ChoiceRow) {
    pickRow({
      title: r.title, summary: r.summary, choices: r.choices, value: r.value, said: '', id: `settings-${r.key}`, offered: r.offered,
      wide: this.long(r.choices), pick: (i: number) => this.put(r.key, r.choices[i][0])
    })
  }

  // the display's short and long side, vp
  private screenVp(): number[] {
    const d = display.getDefaultDisplaySync();
    const w = Math.floor(d.width / d.densityPixels + 1e-6);
    const h = Math.floor(d.height / d.densityPixels + 1e-6);
    return [Math.min(w, h), Math.max(w, h)];
  }

  private storedStyle(landscape: boolean): StoredStyle {
    const st = this.s.style;
    return { style: st.text(styleKey(landscape)), under: st.text(underKey(landscape)) };
  }

  private styleShown(landscape: boolean): string {
    try {
      const vp = this.screenVp();
      return keyboardStyleRow(this.storedStyle(landscape), landscape, vp[0], vp[1]);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'display: %{public}s', (e as Error).message);
      return STYLES[0][0];
    }
  }

  private pickStyle(landscape: boolean, to: string): void {
    try {
      const vp = this.screenVp();
      const now = keyboardStylePicked(this.storedStyle(landscape), landscape, vp[0], vp[1], to);
      this.put(underKey(landscape), now.under);
      this.put(styleKey(landscape), now.style);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'style: %{public}s', (e as Error).message);
      this.getUIContext().getPromptAction().showToast({ message: `没能保存：${(e as Error).message}` });
    }
  }

  @Builder
  styleRow(title: string, landscape: boolean) {
    pickRow({
      title: title, summary: '', choices: STYLES, value: this.styleShown(landscape), said: '', id: `settings-${styleKey(landscape)}`, offered: true,
      wide: this.long(STYLES), pick: (i: number) => this.pickStyle(landscape, STYLES[i][0])
    })
  }

  // Android's KeyboardStyles.splitDockOffered: either shape of this screen splits by its stored style
  private splitDockOffered(): boolean {
    try {
      const vp = this.screenVp();
      return splitDockOffered(this.storedStyle(false), this.storedStyle(true), vp[0], vp[1], this.s.style.text(BOARD_STYLES),
        (this.layouts()?.splitting() ?? []).join('\n'));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'display: %{public}s', (e as Error).message);
      return false;
    }
  }

  @Builder
  optionSwitch(r: FlagRow) {
    this.switchRow({ title: r.title, summary: r.summary, key: storedAs(r.option), on: r.value === 'True', yes: 'True', no: 'False' })
  }

  // 顶字 kept as it was shown before AutoSelect changes, so it no longer follows it
  @Builder
  autoSelectSwitch(t: TableSettings, options: string[][]) {
    SwitchLine({
      title: '打满码只有一个字时直接上屏', summary: inSentences(options, t) ? IN_SENTENCES : '关掉后不自动上屏，等打下一码时再上屏',
      on: !inSentences(options, t) && optionIn(options, t.autoSelect) === 'True', offered: !inSentences(options, t), name: `settings-${storedAs(t.autoSelect)}`,
      // the page's options, not [options]: a builder's argument stays as it was when the page was built
      put: (now: boolean) => autoSelectPuts(this.s.options, t, now).forEach((p: string[]) => this.put(p[0], p[1]))
    })
  }

  @Builder
  topOnNextSwitch(t: TableSettings, options: string[][]) {
    SwitchLine({
      title: '再按接不上的键时顶第一个上屏', summary: inSentences(options, t) ? IN_SENTENCES : '编码打满或下一个键接不上时，先把第一个候选上屏（顶字）',
      on: !inSentences(options, t) && topOnNextIn(options, t) === 'True', offered: !inSentences(options, t), name: `settings-${storedAs(t.topOnNext)}`,
      put: (now: boolean) => this.put(storedAs(t.topOnNext), now ? 'True' : 'False')
    })
  }

  @Builder
  optionRow(r: OptionRow, id: string = `settings-${storedAs(r.option)}`) {
    pickRow({
      title: r.title, summary: r.summary, choices: r.choices, value: r.value, said: '', id: id, offered: true,
      wide: this.long(r.choices), pick: (i: number) => this.pickOption(r.option, r.choices[i][0])
    })
  }

  private pickOption(o: EngineOption, value: string): void {
    if (o === WUBI_VERSION && value === '98' && !this.wubi98) {
      this.getUIContext().getPromptAction().showToast({ message: '98 版需要文字包 v2' });
      // the row made anew, as the choice is kept
      this.refused++;
      return;
    }
    if (o === AUX_CODE && this.auxLacking.includes(value)) {
      this.getUIContext().getPromptAction().showToast({ message: '这份码表需要文字包 v5' });
      this.refused++;
      return;
    }
    this.put(storedAs(o), value);
    if (o === SHUANGPIN_SCHEME) {
      this.keepKeyboard();
      this.readSchemes();
    }
  }

  // the scheme chosen may not offer 双拼's keyboard
  private keepKeyboard(): void {
    try {
      schemeChosen(this.store, this.s)
        .forEach((w: LayoutWrite) => this.put(w[0], w[1]));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'scheme: %{public}s', (e as Error).message);
    }
  }

  // InputMethodSettings' rows of a table
  @Builder
  tableRows(t: TableSettings, options: string[][]) {
    this.section(nameOf(t.im))
    Column() {
      this.keyboards({ title: '键盘', summary: '屏幕上打这个码表用的键盘。实体键盘仍按全键盘打。', im: t.im, id: t.im })
      if (t.im === WUBI || t.im === WUBI_PINYIN) {
        this.optionRow({
          title: '版本', summary: '五笔和五笔拼音共用。两个版本学到的顺序和按码屏蔽各记各的，换回来还在；你的词两个版本都能打', option: WUBI_VERSION, choices: this.wubiVersions(),
          value: optionIn(options, WUBI_VERSION)
        }, t.im === WUBI ? 'settings-engine/WubiVersion' : 'settings-wubipinyin-version')
        if (t.labels !== undefined) {
          this.optionRow({
            title: '按键显示', summary: '显示所选版本的键名或每个键的全部字根；显示全部字根时，长按键看大图', option: t.labels, choices: KEY_LABELS,
            value: optionIn(options, t.labels)
          })
        }
      } else if (t.labels !== undefined) {
        this.switchRow({
          title: '字根键盘', summary: '字母键和输入的码显示字根（日月金…），字母在角上', key: storedAs(t.labels), on: optionIn(options, t.labels) !== 'None',
          yes: 'Names', no: 'None'
        })
      }
      this.autoSelectSwitch(t, options)
      this.topOnNextSwitch(t, options)
      if (t.sentence !== undefined) {
        this.optionSwitch({ title: '整句连打', summary: '一路打下去，自己断字，空格上屏整句；打满四码不自动上屏。打开时直接学你打出的词，关着时由引擎猜词来学', option: t.sentence, value: optionIn(options, t.sentence) })
      }
      this.optionSwitch({ title: '显示编码提示', summary: '在每个候选旁显示还要按的键', option: t.hint, value: optionIn(options, t.hint) })
    }
    .attributeModifier(CARD)
  }

  // Android's modelLevelLabel: Auto says the level it runs at here
  private modelLevels(): string[][] {
    const here = ['LOW', 'MEDIUM', 'HIGH'].indexOf(autoModelLevel());
    return [['Auto', `自动：根据 CPU 性能推荐（本机：${['低', '中', '高'][here] ?? '引擎加载失败'}）`]].concat(MODEL_LEVELS);
  }

  // Android's Unless: with 简拼 on, two such keys read as two initials, so the row is off and says why
  @Builder
  unpairedSlips() {
    SwitchLine({
      title: '按偏到键中间也纠',
      summary: optionIn(this.s.options, ABBREVIATIONS) === 'True' ? '先在 通用输入 → 拼音 里关掉简拼才能开：开着简拼时，这样的两个键按两个声母读' :
        '两个键按原样拼不成音节时，点在旁边那个键的正中也按旁边的键读（小鹤 xoxp → 谢谢）。通用输入 → 纠错 里的「错拼和按偏的键」开着时才起作用',
      on: optionIn(this.s.options, ABBREVIATIONS) !== 'True' && optionIn(this.s.options, SHUANGPIN_UNPAIRED_SLIPS) === 'True',
      offered: optionIn(this.s.options, ABBREVIATIONS) !== 'True', name: `settings-${storedAs(SHUANGPIN_UNPAIRED_SLIPS)}`,
      put: (now: boolean) => this.put(storedAs(SHUANGPIN_UNPAIRED_SLIPS), now ? 'True' : 'False')
    })
  }

  private auxCodes(): string[][] {
    return AUX_CODES.map((c: string[]) => this.auxLacking.includes(c[0]) ? [c[0], `${c[1]}（需要文字包 v5）`] : c);
  }

  // 98's tables come with text pack v2
  private wubiVersions(): string[][] {
    return [['86', '86 版'], ['98', this.wubi98 ? '98 版' : '98 版（需要文字包 v2）']];
  }

  private themes(): string {
    const store = this.store;
    const shelf = new ThemeShelf(new SystemThemes(() => store), false);
    const names = (this.s.followDark ? [this.s.lightTheme, this.s.darkTheme] : [this.s.normalTheme]).map((c: ThemeChoice) => shelf.label(c));
    return names[0] === names[names.length - 1] ? names[0] : names.join('，');
  }

  // with its ›
  @Builder
  link(r: LinkRow) {
    Row() {
      this.row({ title: r.title, summary: r.summary })
      Chevron()
    }
    .width('100%')
    .constraintSize({ minHeight: 48 })
    .padding({ top: 8, bottom: 8 })
    .onClick(() => r.go())
    .id(r.id)
  }

  private open(url: string, params?: Object): void {
    this.getUIContext().getRouter().pushUrl({ url: url, params: params });
  }

  build() {
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    Stack() {
      Column() {
        PageBar({
          title: this.titleOf(), onBack: () => this.onBackPress(), scroller: this.scroller, end: () => {
            this.searchButton()
          }
        })
        Scroll(this.scroller) {
          Column() {
            this.page()
          }
          .onAppear(() => {
            if (this.toEnd) {
              // laid out by then
              setTimeout((): void => this.scroller.scrollEdge(Edge.Bottom), 0);
            }
          })
          .alignItems(HorizontalAlign.Start)
          .padding({ left: 16, right: 16, bottom: 24 + INSETS.bottom })
          .width('100%')
        }
        .width('100%')
        .layoutWeight(1)
        .align(Alignment.Top)
        .scrollBar(BarState.Auto)
        .edgeEffect(EdgeEffect.Spring)
      }
      .width('100%')
      .height('100%')
      .constraintSize({ maxWidth: MAX_WIDTH })
      if (this.clearing) {
        Scroll() {
          this.clearForm()
        }
        .width('100%')
        .height('100%')
        .align(Alignment.Top)
        .padding({ top: INSETS.top })
        .backgroundColor($r('sys.color.background_primary'))
      }
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right })
    .backgroundColor(PAGE)
  }

  // on the home alone, as Android's
  @Builder
  searchButton() {
    if (this.titleOf() === HOME_TITLE) {
      Button({ type: ButtonType.Circle, stateEffect: true }) {
        SymbolGlyph($r('sys.symbol.magnifyingglass')).fontSize(24).fontColor([TEXT])
      }
      .width(40)
      .height(40)
      .backgroundColor(Color.Transparent)
      .accessibilityText('搜索设置')
      .onClick(() => this.open('pages/SettingsSearch'))
      .id('settings-search')
    }
  }

  private titleOf(): string {
    return CATEGORIES.find((c: Category) => c.key === this.cat)?.title ?? HOME_TITLE;
  }

  @Builder
  page() {
    if (this.store !== undefined && !this.store.shared) {
      Text(NO_SHARED_DATA)
        .attributeModifier(HINT)
        .margin({ top: 8 })
        .id('settings-no-group')
    }
    if (!this.s.appOk) {
      Text('没能读出设置，这里先不能改，免得盖掉原来的；「用我的输入习惯」先关着。关掉应用重新打开再看，还是这样就点这里重置。')
        .attributeModifier(HINT)
        .margin({ top: 8 })
        .onClick(() => this.askRestart())
        .id('settings-unread')
    }
    if (this.cat === 'methods') {
      this.methods()
    } else if (this.cat === 'typing') {
      this.typing()
    } else if (this.cat === 'words') {
      this.words()
    } else if (this.cat === 'look') {
      this.look()
    } else if (this.cat === 'keys') {
      this.keys()
    } else if (this.cat === 'sound') {
      this.sound()
    } else if (this.cat === 'clip') {
      this.clipPage()
    } else {
      this.home()
    }
  }

  // Android's home: one row a category, a line under each of what is in it
  @Builder
  home() {
    Column() {
      ForEach(CATEGORIES, (c: Category, i: number) => {
        Row({ space: 14 }) {
          Stack() {
            SymbolGlyph(c.icon).fontSize(18).fontColor([Color.White])
          }
          .width(32)
          .height(32)
          .borderRadius(9)
          .backgroundColor(c.tint)
          .accessibilityLevel('no')
          this.row({ title: c.title, summary: c.summary })
          Chevron()
        }
        .width('100%')
        .constraintSize({ minHeight: 64 })
        .padding({ top: 10, bottom: 10 })
        .border(i === 0 ? {} : { width: { top: 0.5 }, color: LINE })
        .onClick(() => c.url !== undefined ? this.open(c.url) : this.open(SETTINGS_PAGE, { cat: c.key } as CategoryAsk))
        .id(c.url !== undefined ? `settings-${c.key}` : `settings-cat-${c.key}`)
      }, (c: Category) => c.key)
    }
    .attributeModifier(CARD)
    .margin({ top: 8 })
  }

  private nineOf(ims: string[]): boolean {
    return ims.some((im: string) => this.keyboardsOf(im)?.nine === true);
  }

  // 输入法: the list, then each input method's own rows as Android's InputMethodSettings
  @Builder
  methods() {
    Column() {
      this.link({
        title: '输入法', summary: this.s.methods.map((m: string) => nameOf(m)).join('、'), id: 'settings-methods',
        go: () => this.open(METHODS_PAGE)
      })
    }
    .attributeModifier(CARD)
    .margin({ top: 8 })

    this.section('拼音')
    Column() {
      this.keyboards({ title: '拼音键盘', summary: '', im: PINYIN, id: 'pinyin' })
    }
    .attributeModifier(CARD)

    if (this.nineOf([PINYIN, ENGLISH].concat(TABLE_IMS.filter((im: string) => this.s.methods.includes(im))))) {
      this.section('九键')
      Column() {
        // a key of a table's code pressed again is its next one
        if (this.nineOf([PINYIN, ENGLISH])) {
          this.choiceRow({
            title: '连按选字母', summary: '快速连按同一个键就是它的第几个字母（按两下是第二个），只有这一种读法；按一下仍由输入法判断；关着时每按一次都是一个键', key: T9_MULTI_TAP, choices: MULTI_TAPS,
            value: this.s.multiTap, offered: true
          })
        }
        if (this.nineOf([ENGLISH])) {
          this.choiceRow({
            title: '九键英文打法', summary: '预测：每个键可以是它的任一个字母，由输入法猜出整个词（4663 是 good、home、gone）；连按：快速再按同一个键是它的下一个字母。网址、邮箱框里总是连按', key: T9_ENGLISH,
            choices: T9_ENGLISH_TYPINGS, value: this.s.ninePredicts ? 'Predictive' : 'MultiTap', offered: true
          })
        }
        this.link({
          title: '按键字母', summary: '自定义每个数字键打出哪些字母，每键最多五个，可以重复', id: 'settings-t9-letters', go: () => this.open('pages/NineLetters')
        })
      }
      .attributeModifier(CARD)
    }

    if (this.s.methods.includes(SHUANGPIN)) {
      this.section('双拼')
      Column() {
        // 乱序17 has its own keyboard alone
        if (this.keyboardsOf(SHUANGPIN) !== null) {
          this.keyboards({
            title: '双拼键盘', summary: '屏幕上打双拼用的键盘。微软没有 14 键。九键上重码很多，要多选几次。实体键盘仍按全键盘打。', im: SHUANGPIN, id: 'shuangpin'
          })
        }
        this.optionRow({
          title: '双拼方案', summary: '', option: SHUANGPIN_SCHEME, choices: this.schemes, value: this.scheme
        })
        this.link({
          title: '我的双拼方案', summary: '导入、修改、分享方案，看每个方案的键位', id: 'settings-schemes', go: () => this.open('pages/Schemes')
        })
        this.optionSwitch({
          title: '编码行显示双拼按键', summary: '编码行显示按下的双拼字母（小鹤 ni hc），不显示完整拼音（ni hao）', option: SHUANGPIN_KEYS_SHOWN,
          value: optionIn(this.s.options, SHUANGPIN_KEYS_SHOWN)
        })
        this.unpairedSlips()
      }
      .attributeModifier(CARD)
    }
    ForEach(TABLE_SETTINGS.filter((t: TableSettings) => this.s.methods.includes(t.im)), (t: TableSettings) => {
      this.tableRows(t, this.s.options)
    }, (t: TableSettings) => `${t.im} ${this.refused} ${this.wubi98} ${JSON.stringify(this.s.options)}`)
    this.section('英文')
    Column() {
      this.keyboards({ title: '英文键盘', summary: '', im: ENGLISH, id: 'english' })
      if (this.s.methods.includes(ENGLISH)) {
        this.optionSwitch({
          title: '单词提示', summary: '显示以已打字母开头的单词，以及拼错时的改正；关闭后按键直接上屏', option: ENGLISH_SUGGEST,
          value: optionIn(this.s.options, ENGLISH_SUGGEST)
        })
        this.optionSwitch({
          title: '自动加空格', summary: '从候选栏选词、打完词接标点时，自动在后面加一个空格；关掉后不加，空格自己按', option: ENGLISH_AUTO_SPACE,
          value: optionIn(this.s.options, ENGLISH_AUTO_SPACE)
        })
        this.switchRow({
          title: '句首自动大写', summary: '在句子开头自动打开 Shift（密码、网址、邮箱框除外）', key: ENGLISH_AUTO_CAPS, on: this.s.englishAutoCaps, yes: true,
          no: false
        })
        this.link({
          title: '英文词库', summary: '打过或添加的英文词，打的时候会给出；添加的词和改回过一次的词不再自动改，点一个能恢复自动改', id: 'settings-english-words',
          go: () => this.open('pages/EnglishWords')
        })
      }
    }
    .attributeModifier(CARD)
  }

  @Builder
  typing() {
    this.section('所有输入法')
    Column() {
      pickRow({
        title: '在键上划', summary: '不适用：笔画。', choices: KEY_DRAWINGS, value: this.s.drawing, said: '', id: 'settings-key-drawing', offered: true,
        wide: this.long(KEY_DRAWINGS), pick: (i: number) => this.put(KEY_DRAWING, KEY_DRAWINGS[i][0])
      })
      if (this.s.drawing === DRAWS_STROKES) {
        pickRow({
          title: '筛选灵敏度',
          summary: '手指划多远才算一笔（笔画或声调）、不算点按这个键，按按下的那个键的高度算。高：短的一笔也能认出；低：点按时手指滑一点也还是点按。滑行输入不用这一项。不适用：笔画。',
          choices: STROKE_LIFTS, value: this.s.strokeLift, said: '', id: 'settings-stroke-lift', offered: true, wide: this.long(STROKE_LIFTS),
          pick: (i: number) => this.put(STROKE_LIFT, STROKE_LIFTS[i][0])
        })
        this.switchRow({
          title: '只从没有下滑命令的键起笔', summary: '开了以后，a、c、x、v、z、y 这类设了下滑、左滑或右滑命令的键上不画笔画、声调，只用它的命令；从其他键起笔。不适用：笔画。', key: STROKE_PLAIN_KEYS,
          on: this.s.strokePlainKeys, yes: true, no: false
        })
      }
      // always shown: 展开候选's bar's stroke filter orders by it too, as the schema has it
      this.optionRow({
        title: '首页至少几个单字', summary: '画笔画、声调或打辅助码后，紧跟在第一个候选后面放几个单字', option: STROKE_SINGLES, choices: STROKE_SINGLE_COUNTS,
        value: optionIn(this.s.options, STROKE_SINGLES)
      })
      // always shown: 展开候选's bar filters by strokes with no 笔画/声调筛选 chosen
      this.optionRow({
        title: '笔画筛选方式', summary: '画的笔画给哪个字。例：逐字画「丿丶」，第一个字丿起笔、第二个字丶起笔', option: STROKE_MODE, choices: FILTER_WAYS,
        value: optionIn(this.s.options, STROKE_MODE)
      })
      this.optionRow({
        title: '声调筛选方式', summary: '选的声调给哪个字。例：任意字选「ˊ」，有一个字是二声就留下', option: TONE_MODE, choices: FILTER_WAYS,
        value: optionIn(this.s.options, TONE_MODE)
      })
      this.switchRow({ title: '括号和引号成对输入，光标停在中间', summary: '', key: AUTO_PAIRS, on: this.s.autoPairs, yes: true, no: false })
      this.switchRow({ title: '回车键直接发送', summary: '聊天时点回车直接发送。支持 QQ 和微信。长按回车换行', key: ENTER_SENDS, on: this.s.enterSends, yes: true, no: false })
      this.link({ title: '网址和邮箱', summary: '网址框、邮箱框里候选栏给的建议', id: 'settings-addresses', go: () => this.open('pages/Addresses') })
    }
    .attributeModifier(CARD)

    this.section('手写')
    Column() {
      pickRow({
        title: '停笔多久算写完一个字', summary: '停笔超过这个时间，就算写完一个字、开始写下一个：写得快可以调短；写一个字中间常停顿的，调长',
        choices: PAUSES, value: PAUSES[this.s.pause][0], said: '', id: 'settings-pause', offered: true, wide: this.long(PAUSES),
        pick: (i: number) => this.put(HANDWRITING_PAUSE, PAUSES[i][0])
      })
    }
    .attributeModifier(CARD)

    this.section('中文输入法')
    Column() {
      this.optionSwitch({
        title: '联想下一个词', summary: '打完一个词，接着给出可能要打的下一个词', option: PREDICTION, value: optionIn(this.s.options, PREDICTION)
      })
      this.optionSwitch({
        title: '空格上屏联想词', summary: '联想词显示时，按空格上屏第一个联想词。码表自动上屏后紧接的空格、刚上屏后马上按的空格，仍是空格', option: SPACE_PICKS_PREDICTION,
        value: optionIn(this.s.options, SPACE_PICKS_PREDICTION)
      })
      pickRow({
        title: '连按两下空格打出', summary: '很快地连按两下空格，打出选的标点；第一下打出的空格换成它。英文一直是句号',
        choices: DOUBLE_SPACES, value: this.s.doubleSpace, said: '关', id: 'settings-double-space', offered: true, wide: this.long(DOUBLE_SPACES),
        pick: (i: number) => this.put(DOUBLE_SPACE, DOUBLE_SPACES[i][0])
      })
      this.optionSwitch({
        title: '表情候选', summary: '打的词有对应的表情时，一并给出：哈哈 😄、点赞 👍；手写写的字没有', option: EMOJI, value: optionIn(this.s.options, EMOJI)
      })
      this.optionSwitch({
        title: '符号候选', summary: '打出符号的名称时，一并给出这个符号：加号 +、摄氏度 ℃、平方 ²、约等于 ≈；手写写的字没有', option: SYMBOLS,
        value: optionIn(this.s.options, SYMBOLS)
      })
      this.optionSwitch({
        title: '自带的日期时间', summary: '日期、时间、星期这几个词后面给出今天的日期、现在的时间、星期几；全拼里打 rq、sj、xq 也行；手写写的字没有', option: BUILT_IN_PHRASES,
        value: optionIn(this.s.options, BUILT_IN_PHRASES)
      })
      this.optionRow({
        title: '性能档位', summary: '档位越高越准，也越费电', option: MODEL_LEVEL, choices: this.modelLevels(),
        value: optionIn(this.s.options, MODEL_LEVEL)
      })
      this.optionRow({
        title: '候选词注音', summary: '在候选词的每个字上标出读音和声调；候选栏会变高、候选词变宽', option: CANDIDATE_READING, choices: READING_STYLES,
        value: optionIn(this.s.options, CANDIDATE_READING)
      })
    }
    .attributeModifier(CARD)

    this.section('拼音（全拼、双拼、九键）')
    Column() {
      Row() {
        this.row({ title: '纠错', summary: correctionsSaid(this.s.options) })
        Text(this.correctionsOpen ? '收起' : '选择').fontSize(14).fontColor(BLUE)
      }
      .width('100%')
      .padding({ top: 8, bottom: 8 })
      .onClick(() => this.correctionsOpen = !this.correctionsOpen)
      .id('settings-corrections')
      if (this.correctionsOpen) {
        ForEach(CORRECTIONS, (c: Correction) => {
          Column() {
            this.optionSwitch({ title: c.title, summary: c.summary, option: c.option, value: optionIn(this.s.options, c.option) })
          }
          .padding({ left: 8 })
        }, (c: Correction) => c.option.key)
      }
      this.optionSwitch({
        title: '中英混输', summary: `全拼和双拼里直接打英文单词，比如 iphone 出 iPhone；九键、14 键、18 键上也能打${NOT_ZHUYIN}`, option: LATIN_WORDS,
        value: optionIn(this.s.options, LATIN_WORDS)
      })
      this.optionSwitch({
        title: '拆字', summary: `不会读的字按它的几个部分打：长按带 U 的键选 U（全键盘全拼直接打 u，双拼按 ⇧U），再打各部分的拼音：U niu niu niu 犇。关掉后双拼 U 后的笔画查字也关${NOT_ZHUYIN}`,
        option: CHAIZI, value: optionIn(this.s.options, CHAIZI)
      })
      this.optionSwitch({
        title: '简拼', summary: '只打声母出词：zg 中国、wsm 为什么。关掉后只按完整拼音和最后没打完的拼音出词，双拼、九键、注音也一样', option: ABBREVIATIONS,
        value: optionIn(this.s.options, ABBREVIATIONS)
      })
      // made anew where a scheme was refused, as the choice is kept
      ForEach([this.refused], () => {
        this.optionRow({
          title: '辅助码', summary: '打完拼音点候选栏的「形」（实体键盘按 `）再打一两个字母，只留辅助码对得上的候选。全拼、双拼的 26 键、14 键、18 键、九键，和乱序17（照候选上方写的键按）。虎码首末和五笔在乱序17 上用不了', option: AUX_CODE,
          choices: this.auxCodes(), value: optionIn(this.s.options, AUX_CODE)
        })
      }, (n: number) => `${n} ${this.auxLacking.length} ${optionIn(this.s.options, AUX_CODE)}`)
      if (optionIn(this.s.options, AUX_CODE) !== AUX_CODE.values[0]) {
        this.optionSwitch({ title: '候选栏显示「形」', summary: '所有能用辅助码的键盘都管；关掉后实体键盘的 ` 只打标点', option: AUX_BUTTON, value: optionIn(this.s.options, AUX_BUTTON) })
        this.optionRow({
          title: '辅助码方式', summary: '打的字母给哪个字。例：逐字打「jb」，j 给第一个字、b 给第二个字，留下「镇定」', option: AUX_MODE, choices: FILTER_WAYS,
          value: optionIn(this.s.options, AUX_MODE)
        })
        this.optionSwitch({
          title: '双拼直接接着打', summary: '双拼 26 键打完拼音，接着打一两个字母，就是最后一个字的辅助码，不用点「形」。其他键盘和乱序17 仍用「形」；「辅助码方式」只管「形」',
          option: AUX_DIRECT, value: optionIn(this.s.options, AUX_DIRECT)
        })
      }
      if (optionIn(this.s.options, AUX_CODE) === AUX_IMPORTED) {
        Row() {
          this.row({ title: '导入辅助码码表', summary: this.auxSaid() })
          Text('导入').fontSize(14).fontColor(BLUE)
        }
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.importAuxCode())
        .id('settings-aux-import')
      }
      Row() {
        this.row({ title: '模糊音', summary: this.fuzzySummary() })
        Text(this.fuzzyOpen ? '收起' : '选择').fontSize(14).fontColor(BLUE)
      }
      .width('100%')
      .padding({ top: 8, bottom: 8 })
      .onClick(() => this.fuzzyOpen = !this.fuzzyOpen)
      .id('settings-fuzzy')
      if (this.fuzzyOpen) {
        ForEach(FUZZY_PAIRS, (p: string[]) => {
          Row() {
            Checkbox({ name: p[0] })
              .select(this.s.fuzzy.includes(p[0]))
              .onChange((on: boolean) => this.toggleFuzzy(p[0], on))
              .id(`settings-fuzzy-${p[0]}`)
            Text(p[1]).fontSize(15)
          }
          .width('100%')
          .padding({ left: 8 })
        }, (p: string[]) => p[0])
      }
      if (this.s.fuzzy.length > 0) {
        this.optionSwitch({
          title: '模糊音和精确的一起排', summary: '模糊读出的字词不再排在后面', option: FUZZY_EVEN,
          value: optionIn(this.s.options, FUZZY_EVEN)
        })
      }
    }
    .attributeModifier(CARD)
  }

  // 词库与短语: Android's order, the user's words first
  @Builder
  words() {
    this.section('用户词库')
    Column() {
      ForEach(WORD_KINDS, (k: string[]) => {
        this.link({
          title: k[1], summary: this.listed((l: WordLists) => l.of(k[0]).length), id: `settings-words-${k[0]}`,
          go: () => this.open('pages/WordList', { kind: k[0] } as WordListParams)
        })
      }, (k: string[]) => k[0])
      // a table's blocks only once there are some
      ForEach(ITEM_LISTS.filter((k: string[]) => k[0] !== TABLE_BLOCKS || this.read.of(this.s.words).tableBlocks.length > 0),
        (k: string[]) => {
          this.link({
            title: k[1], summary: this.listed((l: WordLists) => l.items(k[0]).length), id: `settings-items-${k[0]}`,
            go: () => this.open('pages/LearnedItems', { list: k[0] } as LearnedItemsParams)
          })
        }, (k: string[]) => k[0])
      // the page the English settings open too
      this.link({
        title: '英文词库', summary: this.listed((l: WordLists) => l.english.length), id: 'settings-words-english',
        go: () => this.open('pages/EnglishWords')
      })
    }
    .attributeModifier(CARD)

    this.section('短语')
    Column() {
      this.link({
        title: '自定义短语', summary: '打拼音时打一个缩写出一段话，比如 dz 出你的地址；长的、多行的、偶尔用的，存到「快速输入」', id: 'settings-custom-phrases',
        go: () => this.open('pages/CustomPhrases')
      })
      this.link({
        title: '快速输入', summary: '点键盘栏上的「快速输入」，打关键词的开头挑一段存好的文字；什么都不打时列出全部', id: 'settings-quick-phrases', go: () => this.open(PHRASES_PAGE)
      })
      this.link({
        title: '常用词', summary: '打一个词的拼音或首字母，先出你定的替换项，比如 mzp 出「米」「糸」', id: 'settings-common-words', go: () => this.open('pages/CommonWords')
      })
    }
    .attributeModifier(CARD)

    this.section('词库')
    Column() {
      this.link({ title: '生僻字屏蔽', summary: this.rare, id: 'settings-rare-chars', go: () => this.open('pages/RareChars') })
      if (this.store?.shared ?? true) {
        this.link({
          title: '基础词库', summary: '内置词库和你并入的词库：大而杂的词库并到这里，可开关、删除', id: 'settings-base-dictionaries',
          go: () => this.open('pages/BaseDictionaries')
        })
        this.link({
          title: '导入和导出词库', summary: '支持 .txt、.dict 和搜狗 .scel 文件；整个用户词库可以存成一个文件', id: 'settings-word-files',
          go: () => this.open('pages/WordFiles')
        })
      }
    }
    .attributeModifier(CARD)

    this.section('学习')
    Column() {
      SwitchLine({
        title: '用我的输入习惯', summary: '关掉时键盘像刚装好：不学，也不用你的任何记录，只有屏蔽照常。借手机时用',
        on: this.s.useHabits, name: 'settings-use-habits', put: (on: boolean) => this.put(USE_HABITS, on)
      })
      if (this.store?.shared ?? true) {
        Row() {
          this.row({ title: '清空学到的', summary: clearStatus(this.s, true) })
        }
        .width('100%')
        .constraintSize({ minHeight: 48 })
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.openClear())
        .id('settings-clear-learned')
      }
      // the engine makes the backups, so the keyboard tells it at its next field
      SwitchLine({
        title: '自动备份', summary: '每 7 个打字日存一份，只留最近 2 份；存在输入法自己的目录，别的 App 拿不到，卸载输入法就没了',
        on: this.s.autoBackup, name: 'settings-auto-backup', put: (on: boolean) => this.put(AUTO_BACKUP, on)
      })
      if (this.store?.shared ?? true) {
        this.link({ title: '学习备份', summary: '恢复学到的词，或退回恢复前', id: 'settings-kept-backups', go: () => this.open('pages/KeptBackups') })
      }
    }
    .attributeModifier(CARD)
  }

  @Builder
  look() {
    Column() {
      SwitchLine({
        title: '跟随系统深色模式', summary: '系统切换深色模式时自动换浅色、深色两个主题',
        on: this.s.followDark, name: 'settings-follow-dark', put: (on: boolean) => this.put(FOLLOW_DARK, on)
      })
      this.link({ title: '主题', summary: this.themes(), id: 'settings-themes', go: () => this.open('pages/Themes') })
      this.link({
        title: '大小与样式', summary: '键盘高度、边距、编码行、候选字号、按键边框、间距和圆角、动画', id: 'settings-size-style', go: () => this.open('pages/SizeStyle')
      })
      this.link({
        title: '布局', summary: '按键怎么排：导入在网页上做的布局，用在拼音、双拼、英文、五笔等码表、数字键盘或符号面板上', id: 'settings-layouts', go: () => this.open('pages/Layouts')
      })
    }
    .attributeModifier(CARD)
    .margin({ top: 8 })

    this.section('分体和悬浮')
    Column() {
      this.styleRow('竖屏键盘样式', false)
      this.styleRow('横屏键盘样式', true)
      this.link({ title: '每个键盘单独设置', summary: '26 键、九键这些各选普通或分体，不跟总的样式', id: 'settings-board-styles', go: () => this.open('pages/BoardStyles') })
      this.choiceRow({
        title: '分体时其他面板', summary: '', key: SPLIT_DOCK, choices: [['Right', '靠右'], ['Left', '靠左'], ['Full', '铺满']],
        value: this.s.style.dock(), offered: this.splitDockOffered()
      })
      this.choiceRow({
        title: '宽屏时窄键盘旁边', summary: '', key: WIDE_SIDE, choices: [['Pad', '数字侧区'], ['Columns', '两侧符号栏（键盘居中）'], ['None', '空着']],
        value: this.s.style.wideSide, offered: this.splitDockOffered() && this.s.style.dock() !== 'Full'
      })
      this.choiceRow({
        title: '悬浮键盘拖动条', summary: '', key: FLOATING_HANDLE, choices: [['Bottom', '下面'], ['Top', '上面']],
        value: this.s.style.handleTop ? 'Top' : 'Bottom', offered: true
      })
      this.switchRow({ title: '始终显示悬浮条', summary: '', key: ALWAYS_HANDLE, on: this.s.style.alwaysHandle, yes: true, no: false })
    }
    .attributeModifier(CARD)
  }

  // 按键: Android's two pages, then its three groups
  @Builder
  keys() {
    Column() {
      this.link({
        title: '按键字符和快捷键', summary: '长按弹出的字符，各方向滑动做什么：长按首选、快捷键（全选、复制、粘贴）、一段文字', id: 'settings-key-swipes',
        go: () => this.open('pages/KeySwipes')
      })
      this.link({ title: '工具栏按钮', summary: '直接在栏上拖按钮，或点一下选放哪：一直在栏上、展开后显示、「⋯」面板里，或藏起来', id: 'settings-toolbar', go: () => this.open('pages/ToolbarButtons') })
      this.link({ title: '手势', summary: '两指在字母键上一起滑：每个方向做什么', id: 'settings-gestures', go: () => this.open('pages/Gestures') })
    }
    .attributeModifier(CARD)
    .margin({ top: 8 })

    this.section('键面')
    Column() {
      this.switchRow({ title: '按键时弹出显示字符', summary: '', key: POPUP_ON_KEY_PRESS, on: this.s.popupOnKeyPress, yes: true, no: false })
      this.choiceRow({ title: '中文键盘字母大小写', summary: '', key: LETTER_CASE, choices: LETTER_CASES, value: this.s.letterCase, offered: true })
    }
    .attributeModifier(CARD)

    this.section('长按和滑动')
    Column() {
      pickRow({
        title: '长按延迟', summary: '', choices: LONG_PRESS_CHOICES, value: `${this.s.longPressMs}`, said: `${this.s.longPressMs} 毫秒`,
        id: 'settings-long-press', offered: true, wide: this.long(LONG_PRESS_CHOICES),
        pick: (i: number) => this.put(LONG_PRESS_DELAY, LONG_PRESS_LEVELS[i][0])
      })
      this.waysRow()
      this.link({ title: '滑动图标位置', summary: '每个方向的小图标画在键的哪里', id: 'settings-swipe-places', go: () => this.open('pages/SwipeMarkPlaces') })
      this.switchRow({
        title: '打字时不触发编辑类滑动', summary: '打着字时（编码还没上屏），字母键和九键数字键上的全选、复制、剪切、粘贴、撤销、重做、删除、移光标、编辑菜单和打字、短语这类滑动不触发；开了笔画/声调筛选时这一划当笔画或声调。切换输入法、收键盘、打开面板、长按首选照常',
        key: SWIPE_GUARD_TYPING, on: this.s.swipeGuardTyping, yes: true, no: false
      })
    }
    .attributeModifier(CARD)

    this.section('空格和语言键')
    Column() {
      this.choiceRow({ title: '长按空格', summary: '', key: SPACE_LONG_PRESS, choices: SPACE_HOLDS, value: this.s.spaceHold, offered: true })
      this.switchRow({ title: '滑动空格移动光标', summary: '', key: SPACE_MOVES, on: this.s.spaceMoves, yes: true, no: false })
      this.switchRow({ title: '显示语言切换键', summary: '', key: LANG_KEY, on: this.s.langKey, yes: true, no: false })
    }
    .attributeModifier(CARD)
  }

  @Builder
  sound() {
    Column() {
      pickRow({
        title: '按键时振动', summary: '', choices: FEEDBACK_MODES, value: this.s.haptic, said: '', id: 'settings-haptic', offered: true,
        wide: this.long(FEEDBACK_MODES), pick: (i: number) => this.put(HAPTIC, FEEDBACK_MODES[i][0])
      })
      pickRow({
        title: '振动强度', summary: '', choices: BUZZ_CHOICES, value: `${Math.max(0, nearestLevel(this.s.fx.buzz, BUZZ_LEVELS))}`, said: '',
        id: 'settings-vibration_strength_level', offered: this.s.haptic !== DISABLED, wide: this.long(BUZZ_CHOICES),
        pick: (i: number) => this.putAll(BUZZ_KEYS.map((k: string, j: number): [string, preferences.ValueType] => [k, BUZZ_LEVELS[i][j]]))
      })
      pickRow({
        title: '按键音', summary: '', choices: FEEDBACK_MODES, value: this.s.sound, said: '', id: 'settings-sound', offered: true,
        wide: this.long(FEEDBACK_MODES), pick: (i: number) => this.put(SOUND, FEEDBACK_MODES[i][0])
      })
      Row() {
        this.row({ title: '按键音音量', summary: this.s.fx.soundPercent === 0 ? '系统默认' : `${this.s.fx.soundPercent}%` })
        Slider({ value: this.s.fx.soundPercent, min: 0, max: 100, step: 1 })
          .width(160)
          .enabled(this.s.sound !== DISABLED)
          .onChange((v: number, mode: SliderChangeMode) => {
            this.s.fx.soundPercent = Math.round(v);
            if (mode === SliderChangeMode.End) {
              this.put(SOUND_VOLUME, Math.round(v));
            }
          })
          .id('settings-button-sound-volume')
      }
      .width('100%')
      .padding({ top: 8, bottom: 8 })
      pickRow({
        title: '按键音音色', summary: '', choices: KEY_SOUND_SOURCES, value: this.s.fx.soundFromTheme ? FOLLOW_THEME : 'System', said: '',
        id: 'settings-key-sound-source', offered: this.s.sound !== DISABLED, wide: this.long(KEY_SOUND_SOURCES),
        pick: (i: number) => this.put(KEY_SOUND_SOURCE, KEY_SOUND_SOURCES[i][0])
      })
    }
    .attributeModifier(CARD)
    .margin({ top: 8 })
  }

  @Builder
  clipPage() {
    this.section('剪贴板')
    Column() {
      this.link({ title: '剪贴板', summary: '记录剪贴板历史、上限、粘贴后回到键盘', id: 'settings-clipboard', go: () => this.open(CLIPBOARD_PAGE) })
    }
    .attributeModifier(CARD)
    this.section('表情')
    Column() {
      pickRow({
        title: '默认表情肤色', summary: '', choices: EMOJI_TONES, value: EMOJI_TONES[this.s.emojiTone][0], said: '', id: 'settings-emoji-tone',
        offered: true, wide: this.long(EMOJI_TONES), pick: (i: number) => this.put(EMOJI_TONE, EMOJI_TONES[i][0])
      })
    }
    .attributeModifier(CARD)
  }
}
