// The keyboard's side of typing: keys to the Rust engine (libyoumo_ohos.so), its reply applied to the field. The
// engine is made on this thread at the first key and used on it alone (the binding refuses other threads).
import { pasteboard } from '@kit.BasicServicesKit';
import { inputMethod, InputMethodExtensionContext, inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { common } from '@kit.AbilityKit';
import { Editing, Engine, FieldEdit, InputMethods, KeyReply, KeyTap, LearnedItem, learningFree, LentFile, MenuDone, MenuLine, OfferedWord, Opener, packState, readLayout, TableBoard,
  UserWord } from 'libyoumo_ohos.so';
import { ENGLISH, isTable, HOME_PAGE, METHODS_PAGE, NINE, optionIn, PINYIN, rememberedText, SHUANGPIN_SCHEME } from '../common/InputMethods';
import { ChosenLayouts } from '../common/Layouts';
import { OpenPack, PackGate, SystemPacks } from '../common/Packs';
import { Settings, settingsAfter, SettingsStore, Writer } from '../common/Settings';
import { DoneNotes, Mailbox, SettleDoors, SettleHost, Settler } from '../common/Settle';
import { Exported, ImportCounts, Imports } from '../common/WordFiles';
import { ImportBatch, ItemRow, WordPut, WordRow } from '../common/Words';
import { KeyFeedback } from './KeyFeedback';
import { applied, fieldAmong, FieldRead, mayChange, ReplyWrites, typedText } from './FieldWord';
import { capsWanted, oneCharacter } from './KeyRules';
import { PackSession, SessionHost } from './PackSession';
import { prefsOf, SymbolStore } from './Symbols';
import { SystemTimers } from './Touches';
import { Offered, WordOffers } from './WordOffers';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// the engine's default, as iOS's
const MODEL_LEVEL = 'HIGH';
// Action.Context.HOST_CHARS
const FIELD_READ = 64;
// NoticeState.UNDO_MS
const UNDO_MS = 3000;
// the learning directory is another engine's for now
const NOT_KEPT = '没存下，过一会儿再试一次';
// back to a sentence's end, at the cursor
const CAPS_READ = 64;
// a table's 拼
const LOOK_UP = String.fromCodePoint(0xF0104);
// what Android's APK holds rather than the text pack (EngineDataPlugin's assets), under the names the engine asks
const APP_ASSETS = ['engine/emoji.data', 'engine/chaizi.data', 'engine/charinfo.data', 'engine/charlevels.data',
  'engine/opencc-s2tw.data'];

@ObservedV2
export class Shown {
  @Trace preedit: string = '';
  @Trace candidates: string[] = [];
  // beside each candidate (a table's keys still to press), as many or none at all
  @Trace hints: string[] = [];
  @Trace predicting: boolean = false;
  @Trace hasPreviousPage: boolean = false;
  @Trace hasNextPage: boolean = false;
  // why typing is plain letters: the pack does not read yet, or did not open
  @Trace status: string = '';
  // over the whole keyboard: no pack it can type with
  @Trace gate: PackGate | undefined = undefined;
  // the field takes keys as they are (，。 are , .)
  @Trace plain: boolean = true;
  // the field's action on Return (ReturnFace's names) and its kind as the scene's `field` names it
  @Trace action: string = 'enter';
  @Trace field: string = 'text';
  // the theme's variant drawn: the system's dark mode while the settings follow it
  @Trace dark: boolean = false;
  // a field started (its count) and whether it is a number's, a phone's or a date's: the keyboard opens on the
  // number pad there and on the letters elsewhere, as Android's KeyboardWindow.onStartInput
  @Trace fieldStarts: number = 0;
  // a field ended (its count): what a finger held there is let go
  @Trace fieldStops: number = 0;
  // the engine opened (its count): the keys' marks are the engine's from then on
  @Trace opens: number = 0;
  numberField: boolean = false;
  // the nine keys' syllables for what is typed, and the list's id a pick names
  @Trace syllables: string[] = [];
  syllablesId: number = 0;
  // the built-in theme drawn, rawfile/scene/<theme>.xml
  @Trace theme: string = 'pixel';
  // the input method typed with, by Android's name
  @Trace im: string = PINYIN;
  // 双拼's scheme, by the engine's name
  @Trace scheme: string = SHUANGPIN_SCHEME.values[0];
  // the table typed with, told anew as tables counts
  table: TableBoard | undefined = undefined;
  @Trace tables: number = 0;
  // words to remember, tapped; or the one just remembered and how it is told, with 撤销
  @Trace offers: Offered[] = [];
  // what a tap in a candidate's menu did, and whether 撤销 is beside it
  @Trace said: string = '';
  @Trace undoable: boolean = false;
  @Trace remembered: OfferedWord | undefined = undefined;
  @Trace rememberedSaid: string = '';
  // whether the field wants a capital here (TextUtils.getCapsMode), told anew as capsTold counts
  wantsCaps: boolean = false;
  @Trace capsTold: number = 0;
  // pinyin by the nine keys (the settings' 拼音 键盘)
  @Trace nine: boolean = false;
  // counts the times another layout of the user's is drawn (Typing.layouts)
  @Trace layouts: number = 0;
}

// fields whose keys type themselves, as Android's url/email/number scenes and its password fields: an address or a
// number has no use for pinyin or Chinese marks, and a password must not be learned
const PASSWORD_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PASSWORD_SCREEN_LOCK, inputMethodEngine.PATTERN_NEW_PASSWORD
];
// EditorTraits.number's classes: TYPE_CLASS_NUMBER (a number password too), PHONE and DATETIME
const NUMBER_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_DATETIME
];
const PLAIN_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PASSWORD_SCREEN_LOCK, inputMethodEngine.PATTERN_NEW_PASSWORD,
  inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_NUMBER,
  inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_DATETIME,
  inputMethodEngine.PATTERN_ONE_TIME_CODE
];

// in what the keyboard reads of them
function attributesSame(a: inputMethodEngine.EditorAttribute | undefined, b: inputMethodEngine.EditorAttribute): boolean {
  return a !== undefined && a.inputPattern === b.inputPattern && a.enterKeyType === b.enterKeyType &&
    a.capitalizeMode === b.capitalizeMode;
}

function actionOf(type: number): string {
  switch (type) {
    case inputMethodEngine.ENTER_KEY_TYPE_GO: return 'go';
    case inputMethodEngine.ENTER_KEY_TYPE_SEARCH: return 'search';
    case inputMethodEngine.ENTER_KEY_TYPE_SEND: return 'send';
    case inputMethodEngine.ENTER_KEY_TYPE_NEXT: return 'next';
    case inputMethodEngine.ENTER_KEY_TYPE_PREVIOUS: return 'previous';
    case inputMethodEngine.ENTER_KEY_TYPE_DONE: return 'done';
    default: return 'enter';
  }
}

// SceneTyping.field: an address's and an email's keys (/ and @) where they are wanted
function fieldOf(pattern: number): string {
  switch (pattern) {
    case inputMethodEngine.PATTERN_URI: return 'url';
    case inputMethodEngine.PATTERN_EMAIL: return 'email';
    default: return 'text';
  }
}

function messageOf(e: Object): string {
  return e instanceof Error ? e.message : JSON.stringify(e);
}

function offsetNow(): number {
  return -new Date().getTimezoneOffset() * 60000;
}

export class Typing {
  static readonly shown: Shown = new Shown();
  private static engine: Engine | undefined = undefined;
  private static client: inputMethodEngine.InputClient | undefined = undefined;
  private static filesDir: string = '';
  private static resources: resourceManager.ResourceManager | undefined = undefined;
  // the field's as last told
  private static attribute: inputMethodEngine.EditorAttribute | undefined = undefined;
  // the field's, safe until it says otherwise
  private static plainField: boolean = true;
  // a password's: what is picked there is not kept among the recently used (CapabilityFlag.PasswordOrSensitive)
  private static passwordField: boolean = false;
  private static readonly methods: InputMethods = new InputMethods();
  private static capsMode: number = 0;
  // the engine is to be told the text before the cursor: not put there by it (undefined: it is not; true: a field started)
  private static untold: boolean | undefined = undefined;
  private static undo: number = -1;
  private static saying: number = -1;
  // of the menu's last act (MenuDone.undo)
  private static undoToken: number = 0;
  private static readonly offers: WordOffers = new WordOffers(new SystemTimers(), {
    before: () => Typing.client === undefined || Typing.composing() ? null : Typing.before(Typing.client, FIELD_READ),
    show: (words: Offered[]) => {
      Typing.shown.offers = words;
    },
    seen: (id: number) => Typing.engineCall((e: Engine) => e.offerShown(id))
  });
  private static down: boolean = false;
  /** A held candidate's menu is shown: its lines are this engine's. */
  static menuOpen: boolean = false;
  // pinyin by the nine keys
  private static nine: boolean = false;
  private static enterKeyType: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  private static session: PackSession | undefined = undefined;
  // the learning directory of the engine last opened
  private static learning: string = '';
  // what is written into the field, and where that leaves its cursor
  private static readonly editing: Editing = new Editing();
  private static store: SettingsStore | undefined = undefined;
  static readonly layouts: ChosenLayouts = new ChosenLayouts(readLayout);
  private static settings: Settings = new Settings();
  private static systemDark: boolean = false;
  // the open engine's
  private static settler: Settler | undefined = undefined;
  private static mailbox: Mailbox | undefined = undefined;
  private static readonly imports: Imports = new Imports();
  private static context: common.Context | undefined = undefined;
  // the input method the engine types with
  private static engineIm: string = PINYIN;
  // the engine's punctuation keys, the app's table every engine reads alike
  private static marks: Record<string, string> | undefined = undefined;

  static setFiles(filesDir: string, resources: resourceManager.ResourceManager): void {
    Typing.filesDir = filesDir;
    Typing.resources = resources;
    Typing.setSystemDark(resources.getConfigurationSync().colorMode === resourceManager.ColorMode.DARK);
  }

  static setStore(context: common.Context): void {
    Typing.context = context;
    Typing.store = SettingsStore.of(context, Writer.KEYBOARD);
    Typing.session = Typing.sessionOf(Typing.store, new SystemPacks(Typing.store, context.resourceManager));
    Typing.mailbox = new Mailbox(Typing.store, new DoneNotes(Typing.store.dataFiles));
    KeyFeedback.setContext(context);
    Typing.trySettings();
    // the layouts are files of the data directory, which is found only now
    Typing.store.migrate().then(() => Typing.chooseLayouts())
      .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'layouts: %{public}s', e.message));
  }

  private static chooseLayouts(): void {
    const s = Typing.settings;
    if (Typing.store === undefined || !s.appOk) {
      return;
    }
    if (Typing.layouts.choose(s, s.layoutsGen, Typing.store.dataFiles)) {
      Typing.shown.layouts++;
    }
    Typing.setNine(Typing.layouts.nine);
  }

  static setSystemDark(dark: boolean): void {
    Typing.systemDark = dark;
    const theme = Typing.settings.themeFor(dark);
    Typing.shown.theme = theme.name;
    Typing.shown.dark = theme.dark;
  }

  // a keyboard or a field without them still types
  private static trySettings(): void {
    try {
      Typing.readSettings();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'settings: %{public}s', messageOf(e));
    }
  }

  // what the app's settings page wrote since the last field
  private static readSettings(): void {
    if (Typing.store !== undefined) {
      Typing.settings = settingsAfter(Typing.settings, Typing.store.read());
    }
    KeyFeedback.set(Typing.settings.haptic, Typing.settings.sound);
    // unread settings have the default list: the one last read stays
    if (Typing.settings.appOk) {
      Typing.shown.scheme = optionIn(Typing.settings.options, SHUANGPIN_SCHEME);
      Typing.methods.setListed(Typing.settings.methods);
      Typing.useMethod();
    }
    Typing.chooseLayouts();
    Typing.setSystemDark(Typing.systemDark);
  }

  static habits(): boolean {
    return Typing.settings.useHabits;
  }

  private static learns(): boolean {
    return Typing.settler?.learns ?? false;
  }

  private static settlerOf(engine: Engine): Settler {
    const host: SettleHost = {
      live: () => Typing.engine === engine,
      settings: () => Typing.settings,
      dropTyped: () => Typing.clear(),
      reopen: () => {
        Typing.close();
        Typing.opened(true);
      },
      clearSymbols: () => {
        if (Typing.context !== undefined) {
          SymbolStore.clear(prefsOf(Typing.context));
        }
      }
    };
    return new Settler(new EngineDoors(engine), host, Typing.imports);
  }

  static inPassword(): boolean {
    return Typing.passwordField;
  }

  static filesOf(): string {
    return Typing.filesDir;
  }

  // the keyboard page reads the scene's theme, layout and icons from the same rawfile as the pack
  static resourcesOf(): resourceManager.ResourceManager | undefined {
    return Typing.resources;
  }

  static attach(client: inputMethodEngine.InputClient): void {
    Typing.client = client;
    Typing.hush();
    Typing.edit(() => Typing.editing.start());
    // before a setting changes the input method, which would put what was typed for the last field into this one
    Typing.clear();
    let attribute: inputMethodEngine.EditorAttribute | undefined = undefined;
    try {
      attribute = client.getEditorAttributeSync();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'no editor attribute: %{public}s', messageOf(e));
    }
    // before the settings, whose change of input method reads the field: not a password
    Typing.attributes(attribute);
    Typing.trySettings();
    Typing.session?.start();
    if (Typing.engine !== undefined) {
      const engine = Typing.engine;
      Typing.edit(() => engine.setOffset(offsetNow()));
      Typing.settler?.settle(Typing.mailbox);
      // its labels and 五笔's version may be set otherwise
      Typing.tellTable();
    } else if (!Typing.plainField) {
      // here rather than at the first key, which would wait for it
      Typing.opened(true);
    }
    Typing.tellCaps();
    Typing.tellField(true);
  }

  private static engineCall(call: (engine: Engine) => void): void {
    const engine = Typing.engine;
    if (engine !== undefined && !Typing.plainField) {
      try {
        call(engine);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'engine: %{private}s', messageOf(e));
      }
    }
  }

  // the field's text told to the engine once it is the field's: not while a write made here is on its way, nor mid-word
  private static tellField(started: boolean | undefined): void {
    if (started !== undefined) {
      Typing.untold = started || Typing.untold === true;
    }
    const client = Typing.client;
    if (Typing.untold === undefined || client === undefined || Typing.engine === undefined || Typing.plainField ||
      Typing.composing() || !Typing.editing.settled()) {
      return;
    }
    const before = Typing.before(client, FIELD_READ);
    if (before !== null) {
      const first = Typing.untold;
      Typing.untold = undefined;
      Typing.engineCall((e: Engine) => e.field(before, first, Typing.learns()));
    }
  }

  /** Whether a finger is on the keys. */
  static touched(down: boolean): void {
    Typing.down = down;
    Typing.offers.touched(down);
  }

  /** An offered word tapped: the engine checks it is still what the field ends in. */
  static remember(o: Offered): void {
    const client = Typing.client;
    const before = client === undefined ? null : Typing.before(client, FIELD_READ);
    const engine = Typing.engine;
    if (engine !== undefined && before !== null) {
      Typing.run('', () => engine.remember(o.id, o.index, before));
    }
  }

  static unremember(): void {
    const word = Typing.shown.remembered;
    const engine = Typing.engine;
    Typing.forgetRemembered();
    if (word !== undefined && engine !== undefined) {
      Typing.run('', () => engine.unremember(word.text, word.code));
    }
  }

  /** A held candidate's menu: index on the page shown if paged, else of the whole list. Empty for none. */
  static menu(index: number, text: string, paged: boolean): MenuLine[] {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    if (engine === undefined) {
      return [];
    }
    try {
      return engine.menu(index, text, paged, Typing.learns());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'menu: %{private}s', messageOf(e));
      return [];
    }
  }

  static menuAct(id: number): void {
    Typing.acted((e: Engine) => e.menuAct(id));
  }

  static undoAct(): void {
    const token = Typing.undoToken;
    Typing.hush();
    Typing.acted((e: Engine) => e.undoAct(token));
  }

  private static acted(act: (engine: Engine) => MenuDone): void {
    const engine = Typing.plainField || Typing.client === undefined ? undefined : Typing.engine;
    if (engine === undefined) {
      return;
    }
    let done: MenuDone | undefined = undefined;
    Typing.run('', () => {
      done = act(engine);
      return done.reply;
    });
    const d = done as MenuDone | undefined;
    if (d === undefined || d.said.length === 0) {
      return;
    }
    const copy = d.copy;
    if (copy !== undefined && copy !== null && !Typing.edit(() => pasteboard.getSystemPasteboard()
      .setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, copy)))) {
      return;
    }
    if (typeof copy !== 'string' && !Typing.keeps()) {
      // done in memory all the same
      Typing.say(NOT_KEPT, d.undo);
    } else {
      Typing.say(d.said, d.undo);
    }
  }

  private static say(said: string, undo: number): void {
    Typing.hush();
    Typing.undoToken = undo;
    Typing.shown.undoable = undo !== 0;
    Typing.shown.said = said;
    Typing.saying = setTimeout(() => Typing.hush(), UNDO_MS);
  }

  private static keeps(): boolean {
    let keeps = false;
    Typing.edit(() => {
      keeps = Typing.engine?.keeps() ?? false;
    });
    return keeps;
  }

  private static hush(): void {
    clearTimeout(Typing.saying);
    Typing.shown.said = '';
  }

  private static forgetRemembered(): void {
    clearTimeout(Typing.undo);
    Typing.shown.remembered = undefined;
  }

  // what the table's keyboard shows, where it changed
  private static tellTable(): void {
    let board: TableBoard | undefined = undefined;
    if (isTable(Typing.methods.current())) {
      Typing.edit(() => {
        board = Typing.engine?.tableBoard() ?? undefined;
      });
    }
    if (JSON.stringify(board) !== JSON.stringify(Typing.shown.table)) {
      Typing.shown.table = board;
      Typing.shown.tables++;
    }
  }

  // the field's attributes changed under the keyboard (another kind of field): what is typed is dropped. The system tells
  // them at a tap and after a selection too, unchanged, which is no change: the selection told says if the cursor moved
  static attributesChanged(attribute: inputMethodEngine.EditorAttribute): void {
    if (attributesSame(Typing.attribute, attribute)) {
      return;
    }
    Typing.attributes(attribute);
    Typing.clear();
    Typing.tellCaps();
    Typing.tellField(false);
  }

  private static attributes(attribute: inputMethodEngine.EditorAttribute | undefined): void {
    Typing.attribute = attribute;
    Typing.plainField = fieldAmong(attribute?.inputPattern, PLAIN_PATTERNS);
    Typing.passwordField = fieldAmong(attribute?.inputPattern, PASSWORD_PATTERNS);
    Typing.enterKeyType = attribute === undefined ? inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED :
      attribute.enterKeyType;
    Typing.capsMode = attribute?.capitalizeMode ?? 0;
    Typing.shown.plain = Typing.plainField;
    Typing.shown.numberField = attribute !== undefined && NUMBER_PATTERNS.includes(attribute.inputPattern);
    Typing.shown.field = attribute === undefined ? 'text' : fieldOf(attribute.inputPattern);
    Typing.shown.action = actionOf(Typing.enterKeyType);
    Typing.shown.fieldStarts++;
    hilog.debug(DOMAIN, TAG, 'field: pattern %{public}d, enter %{public}d', attribute?.inputPattern ?? -1,
      Typing.enterKeyType);
  }

  // the cursor or selection moved: what is typed is dropped unless the keyboard's own commit put it there
  static selectionChanged(newBegin: number, newEnd: number): void {
    let moved = true;
    Typing.edit(() => {
      moved = Typing.editing.moved(newBegin, newEnd);
    });
    // with nothing shown too: the engine may hold what it put in (English's space, an emoji's word) to take back
    if (moved) {
      Typing.clear();
    }
    Typing.tellCaps();
    Typing.tellField(moved ? false : undefined);
  }

  // KeyboardWindow.updateAutoCaps
  private static tellCaps(): void {
    const client = Typing.client;
    if (client === undefined || Typing.composing()) {
      return;
    }
    let wants = false;
    if (Typing.english() && !Typing.plainField && Typing.settings.englishAutoCaps && Typing.capsMode > 0) {
      // the field's text is from before a write it has not told
      const before = Typing.editing.settled() ? Typing.before(client, CAPS_READ) : null;
      if (before === null) {
        return;
      }
      wants = capsWanted(Typing.capsMode, before);
    }
    Typing.shown.wantsCaps = wants;
    Typing.shown.capsTold++;
  }

  // the field went away: what is typed is dropped, as on a cursor move
  static detach(): void {
    Typing.clear();
    Typing.forgetRemembered();
    Typing.hush();
    Typing.client = undefined;
    Typing.shown.fieldStops++;
  }

  static close(): void {
    const engine = Typing.engine;
    Typing.offers.forget();
    Typing.engine = undefined;
    Typing.settler = undefined;
    if (engine !== undefined) {
      try {
        engine.close(2000);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'close: %{public}s', messageOf(e));
      }
    }
  }

  // [settingsRead]: just now
  private static opened(settingsRead: boolean = false): Engine | undefined {
    Typing.session?.open(settingsRead && Typing.settings.appOk);
    // without an engine the keys type themselves (, .), so they say so
    Typing.shown.plain = Typing.plainField || Typing.engine === undefined;
    return Typing.engine;
  }

  private static sessionOf(store: SettingsStore, packs: SystemPacks): PackSession {
    const host: SessionHost = {
      packs: packs,
      engine: () => Typing.engine,
      find: () => store.migrate(),
      openInField: () => {
        if (Typing.client !== undefined && !Typing.plainField) {
          Typing.opened();
          Typing.tellCaps();
          Typing.tellField(true);
        }
      },
      check: (pack: OpenPack) => packState(pack.path),
      readSettings: () => Typing.readSettings(),
      open: (pack: OpenPack) => Typing.open(pack),
      idle: () => !Typing.composing() && !Typing.down && !Typing.menuOpen,
      later: (f: () => void, ms: number) => {
        setTimeout(f, ms);
      },
      close: () => {
        // its candidates and 撤销 go with it
        if (Typing.engine !== undefined) {
          Typing.clear();
          Typing.hush();
          Typing.forgetRemembered();
        }
        Typing.close();
      },
      learningFree: () => learningFree(Typing.learning),
      show: (status: string, gate: PackGate | undefined) => {
        Typing.shown.status = status;
        Typing.shown.gate = gate;
      }
    };
    return new PackSession(host);
  }

  private static open(pack: OpenPack): boolean {
    const resources = Typing.resources;
    const store = Typing.store;
    if (resources === undefined || store === undefined) {
      return false;
    }
    const lent: LentFile[] = [];
    let engine: Engine | null = null;
    const started = Date.now();
    try {
      for (const name of APP_ASSETS) {
        try {
          const r = resources.getRawFdSync(name);
          lent.push({ name: name, fd: r.fd, offset: r.offset, length: r.length });
        } catch (e) {
          hilog.warn(DOMAIN, TAG, 'no %{public}s in the HAP: %{public}s', name, messageOf(e));
        }
      }
      Typing.learning = store.dataFiles.path('engine');
      // a new one each time: it would not try a pack again that did not open, and when to is PackSession's to say
      engine = new Opener().within(pack.fd, pack.offset, pack.length, lent, Typing.learning, offsetNow());
      hilog.info(DOMAIN, TAG, 'engine: opened in %{public}d ms', Date.now() - started);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine did not open: %{public}s', messageOf(e));
    } finally {
      for (const l of lent) {
        try {
          resources.closeRawFdSync(l.name);
        } catch (e) {
          hilog.warn(DOMAIN, TAG, 'rawfile: %{public}s', messageOf(e));
        }
      }
    }
    if (engine === null) {
      return false;
    }
    Typing.engine = engine;
    Typing.engineIm = PINYIN;
    Typing.shown.opens++;
    try {
      // first: the engine has the habits on until it is told
      Typing.settler = Typing.settlerOf(engine);
      Typing.settler.settle(Typing.mailbox);
      Typing.methods.setAvailable(engine.methods());
      Typing.useMethod();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine: %{public}s', messageOf(e));
    }
    return true;
  }

  /** name as the engine takes it; plain what it types without one; tap where the finger touched it. */
  static key(name: string, plain: string = name, tap?: KeyTap): void {
    // between fields: the engine would learn what no field takes
    if (Typing.client === undefined) {
      return;
    }
    Typing.hush();
    const engine = Typing.plainField ? undefined : Typing.opened();
    if (engine === undefined) {
      Typing.plain(plain);
      return;
    }
    const client = Typing.client;
    const read = Typing.english() && mayChange(name, Typing.composing()) ? Typing.read(client) : undefined;
    if (read !== undefined && !Typing.editing.sure(read.before, read.cursor)) {
      // it would learn from a correction the field does not get
      Typing.forget();
      Typing.plain(plain, read);
      return;
    }
    // a plain field never reaches the engine
    if (!Typing.run(name, () => engine.key(name, Typing.learns(), tap), plain, read)) {
      Typing.plain(plain);
    }
    if (name === LOOK_UP) {
      Typing.tellTable();
    }
  }

  static pick(index: number): void {
    Typing.hush();
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined) {
      Typing.run('', () => engine.pick(index, Typing.learns()));
    }
  }

  /** The whole list's candidates from the from-th (the expanded grid); none without an engine. */
  static candidatesFrom(from: number, count: number): string[] {
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine === undefined) {
      return [];
    }
    try {
      return engine.candidates(from, count);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'candidates: %{public}s', messageOf(e));
      return [];
    }
  }

  static pickAt(index: number): void {
    Typing.hush();
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined) {
      Typing.run('', () => engine.pickAt(index, Typing.learns()));
    }
  }

  // false if the engine failed: what it showed is dropped, as Android's KeyRouter.call resets it, and the key is
  // left to type itself. plain as key's; read the field as read before the call
  private static run(name: string, call: () => KeyReply, plain: string = name, read?: FieldRead): boolean {
    let reply: KeyReply;
    try {
      reply = call();
    } catch (e) {
      // what failed can quote what was typed; the engine's own messages went to hilog from Rust
      hilog.error(DOMAIN, TAG, 'engine: %{private}s', messageOf(e));
      Typing.clear();
      return false;
    }
    const client = Typing.client;
    if (client !== undefined) {
      const word = Typing.english() ? reply.preedit : '';
      // a session reset under the key has no word: the field's stays
      if (reply.handedBack && reply.deleteBefore === 0 && reply.commit.length + word.length === 0) {
        Typing.edit(() => Typing.editing.leave());
      }
      const deletes = Typing.editing.deletes(reply.commit, reply.deleteBefore, word);
      const field = deletes > 0 ? read ?? Typing.read(client) : undefined;
      const writes: ReplyWrites = {
        make: () => Typing.write(client, () => Typing.editing.reply(reply.commit, reply.deleteBefore, word, typedText(plain),
          field?.before ?? null, field?.cursor ?? null)),
        holds: () => Typing.editing.holds(),
        forget: () => Typing.forget()
      };
      if (reply.deleteBefore > 0 || reply.commit.length > 0) {
        // the engine knows what it put in: the field told now would have it forget that
        Typing.untold = undefined;
      }
      if (!applied(writes)) {
        return true;
      }
      if (reply.handedBack) {
        Typing.plain(plain, deletes === 0 && reply.commit.length === 0 ? read : undefined);
      }
    }
    Typing.show(reply);
    Typing.offers.told(reply.wordOffer ?? undefined);
    const word = reply.remembered;
    if (word !== undefined && word !== null && !Typing.keeps()) {
      Typing.say(NOT_KEPT, 0);
    } else if (word !== undefined && word !== null) {
      Typing.forgetRemembered();
      Typing.shown.remembered = word;
      Typing.shown.rememberedSaid = rememberedText(Typing.methods.current(), word.text, word.code);
      Typing.undo = setTimeout(() => Typing.forgetRemembered(), UNDO_MS);
    }
    return true;
  }

  private static read(client: inputMethodEngine.InputClient): FieldRead {
    return { before: Typing.before(client, FIELD_READ), cursor: Typing.cursor(client) };
  }

  private static cursor(client: inputMethodEngine.InputClient): number | null {
    let at: number | null = null;
    Typing.edit(() => {
      at = client.getTextIndexAtCursorSync();
    });
    return at;
  }

  // the engine's state emptied, and the field's text told it again once known
  private static forget(): void {
    Typing.clear();
    Typing.tellField(false);
  }

  // the engine's state and the bar emptied; English's word stays in the field
  private static clear(): void {
    Typing.edit(() => Typing.editing.leave());
    const engine = Typing.engine;
    if (engine !== undefined) {
      try {
        engine.reset();
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'reset: %{public}s', messageOf(e));
      }
    }
    Typing.offers.told(undefined);
    Typing.show(undefined);
  }

  private static show(reply: KeyReply | undefined): void {
    Typing.shown.preedit = reply === undefined ? '' : reply.preedit;
    Typing.shown.candidates = reply === undefined ? [] : reply.candidates;
    Typing.shown.hints = reply === undefined ? [] : reply.hints;
    Typing.shown.predicting = reply !== undefined && reply.predicting;
    Typing.shown.hasPreviousPage = reply !== undefined && reply.hasPreviousPage;
    Typing.shown.hasNextPage = reply !== undefined && reply.hasNextPage;
    Typing.shown.syllables = reply === undefined ? [] : reply.syllables;
    Typing.shown.syllablesId = reply === undefined ? 0 : reply.syllablesId;
  }

  /** Each punctuation key's mark as a key typed now commits it: none where keys type themselves. */
  static punctuation(): Record<string, string> {
    const engine = Typing.engine;
    if (Typing.plainField || Typing.english() || engine === undefined) {
      return {};
    }
    if (Typing.marks === undefined) {
      try {
        Typing.marks = engine.punctuationKeys();
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'punctuation: %{public}s', messageOf(e));
        return {};
      }
    }
    return Typing.marks;
  }

  private static english(): boolean {
    return Typing.methods.current() === ENGLISH;
  }

  /** 🌐: the next input method; false with no other. */
  static nextMethod(): boolean {
    const next = Typing.methods.next();
    Typing.useMethod();
    return next;
  }

  /** Those the picker offers, the enabled ones by Android's names. */
  static enabledMethods(): string[] {
    return Typing.methods.enabled();
  }

  static chooseMethod(im: string): void {
    Typing.methods.choose(im);
    Typing.useMethod();
  }

  /** The gate tapped: the pack may have been imported in this very field; else the app opened on its home page. */
  static passGate(): void {
    Typing.session?.look();
    if (Typing.shown.gate === undefined && (Typing.plainField || Typing.opened() !== undefined)) {
      Typing.tellCaps();
      Typing.tellField(true);
      return;
    }
    Typing.openApp(HOME_PAGE);
  }

  /** The system's default input method, else another one that is on. */
  static switchAway(): void {
    try {
      const own = Typing.context?.applicationInfo.name;
      const others = [inputMethod.getDefaultInputMethod()].concat(inputMethod.getSetting().getInputMethodsSync(true))
        .filter((m: inputMethod.InputMethodProperty) => m.name !== own);
      if (others.length > 0) {
        inputMethod.switchInputMethod(others[0])
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'switch: %{public}s', e.message));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'switch: %{public}s', messageOf(e));
    }
  }

  /** The app opened on its 输入法 page. */
  static openMethods(): void {
    Typing.openApp(METHODS_PAGE);
  }

  private static openApp(page: string): void {
    const context = Typing.context as InputMethodExtensionContext | undefined;
    context?.startAbility({
      bundleName: context.applicationInfo.name, abilityName: 'EntryAbility', parameters: { 'page': page }
    }).catch((e: Error) => hilog.error(DOMAIN, TAG, 'app: %{public}s', e.message));
  }

  // the engine and the keyboard on the input method chosen; what was typed goes in as Return commits it
  private static useMethod(): void {
    Typing.hush();
    let im = Typing.methods.current();
    const engine = Typing.engine;
    if (engine !== undefined) {
      let left: KeyReply | null = null;
      const name = im === PINYIN && Typing.nine ? NINE : im;
      let set = Typing.edit(() => {
        left = engine.setMethod(name, Typing.learns());
      });
      // its data does not open: the engine still types with the last one, and so does the keyboard
      if (!set) {
        // the one left failed and the switch is made: what was typed is lost but for what the field has
        set = engine.method() === name;
        if (set) {
          Typing.clear();
        }
      }
      if (set) {
        Typing.engineIm = im;
      } else {
        im = Typing.engineIm;
        Typing.methods.choose(im);
      }
      const reply = left as KeyReply | null;
      if (reply !== null) {
        Typing.run('', () => reply);
        // the one before's, whose engine let go of them
        Typing.offers.forget();
        Typing.forgetRemembered();
        Typing.tellField(false);
      }
    }
    Typing.tellTable();
    if (im !== Typing.shown.im) {
      Typing.shown.im = im;
      Typing.tellCaps();
    }
  }

  /** Pinyin by the nine keys or by letters. */
  static setNine(on: boolean): void {
    if (on === Typing.nine) {
      return;
    }
    Typing.nine = on;
    Typing.shown.nine = on;
    Typing.useMethod();
  }

  /** 重输: what is typed dropped. */
  static retype(): void {
    Typing.clear();
  }

  /** Whether the engine has something typed (the nine keys' 1 and 0 then go into it). */
  static composing(): boolean {
    return Typing.shown.preedit.length > 0;
  }

  // what a key does in the field by itself: without the engine, in a plain field, or the engine left it. read the field
  // as read since the last write
  private static plain(name: string, read?: FieldRead): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    if (name === 'enter') {
      const type = Typing.enterKeyType;
      // a new-line field gets its action, since ArkWeb drops an inserted '\n'
      Typing.write(client, () => Typing.editing.enter(type === inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED ? null : type));
      return;
    }
    if (name !== 'space' && name !== 'backspace' && !oneCharacter(name)) {
      return;
    }
    Typing.write(client, () => name === 'backspace' ? Typing.editing.backspace(read === undefined ? Typing.before(client, 1) : read.before) :
      Typing.editing.write(name === 'space' ? ' ' : name));
  }

  // typed as it is: a symbol picked on the panel, the number board's keys (a digit would pick a candidate)
  static text(text: string): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    Typing.hush();
    // PendingInputPolicy: what is typed goes in as its first candidate first, the rest dropped
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.composing()) {
      Typing.run('', () => engine.commitFirst(Typing.learns()));
    }
    Typing.write(client, () => Typing.editing.write(text));
    // what the engine last put in is no longer before the cursor: English's next mark would take this for its space
    if (engine !== undefined) {
      Typing.clear();
      Typing.tellField(false);
    }
  }

  // IME Kit's "forward" is before the cursor (deleteBackward deletes what follows it); asked for generously, whatever
  // unit getForwardSync counts in, so a sequence the deletion ends in is seen whole. A password is not read
  private static before(client: inputMethodEngine.InputClient, codePoints: number): string | null {
    if (Typing.passwordField) {
      return null;
    }
    try {
      return client.getForwardSync(codePoints * 2 + 16);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'before the cursor: %{public}s', messageOf(e));
      return null;
    }
  }

  // the writes [made] gives, made in order; false where one broke off
  private static write(client: inputMethodEngine.InputClient, made: () => FieldEdit[]): boolean {
    Typing.edit(() => {
      if (!Typing.editing.placed()) {
        Typing.editing.place(client.getTextIndexAtCursorSync());
      }
    });
    const written = Typing.edit(() => {
      for (const e of made()) {
        if (e.kind === 'insert') {
          client.insertTextSync(e.text);
        } else if (e.kind === 'delete') {
          client.deleteForwardSync(e.count);
        } else {
          client.sendKeyFunction(e.count).catch((e: Object) => {
            hilog.warn(DOMAIN, TAG, 'enter: %{public}s', messageOf(e));
          });
        }
      }
    });
    if (!written) {
      // where that left the cursor is read again
      Typing.edit(() => Typing.editing.start());
    }
    return written;
  }

  // false where it threw: the field may be gone by the time a key lands
  private static edit(f: () => void): boolean {
    try {
      f();
      return true;
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'field: %{public}s', messageOf(e));
      return false;
    }
  }
}

// the engine's doors for Settle.ets
class EngineDoors implements SettleDoors {
  private readonly engine: Engine;

  constructor(engine: Engine) {
    this.engine = engine;
  }

  setOptions(options: string[][]): void {
    const given: Record<string, string> = {};
    options.forEach((o: string[]) => given[o[0]] = o[1]);
    this.engine.setOptions(MODEL_LEVEL, given);
  }

  setAdditions(phrases: string, commonWords: string, rareChars: string): void {
    this.engine.setAdditions(phrases, commonWords, rareChars);
  }

  setUseHabits(on: boolean): void {
    this.engine.setUseHabits(on);
  }

  clearLearned(all: boolean): boolean {
    return this.engine.clearLearned(all);
  }

  keeps(): boolean {
    return this.engine.keeps();
  }

  putWord(text: string, pinyin: string, block: boolean): WordPut {
    const put = this.engine.putWord(text, pinyin, block);
    const out: WordPut = { outcome: put.outcome, pinyin: put.pinyin };
    return out;
  }

  removeWords(kind: string, rows: WordRow[]): number {
    return this.engine.removeWords(kind, rows as UserWord[]);
  }

  userWords(kind: string): WordRow[] {
    return this.engine.userWords(kind);
  }

  listItems(list: string): ItemRow[] {
    return this.engine.listItems(list);
  }

  removeItems(list: string, items: ItemRow[]): number {
    return this.engine.removeItems(list, items as LearnedItem[]);
  }

  importBatches(): ImportBatch[] {
    return this.engine.importBatches();
  }

  dropImport(batch: ImportBatch): number {
    return this.engine.dropImport(batch);
  }

  exportWords(to: string): Exported {
    return this.engine.exportWords(to);
  }

  importPrepared(from: string, name: string, words: number | undefined): ImportCounts {
    return this.engine.importPrepared(from, name, words);
  }
}
