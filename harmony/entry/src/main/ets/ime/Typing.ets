// The keyboard's side of typing: keys to the Rust engine (libyoumo_ohos.so), its reply applied to the field. The
// engine is made on this thread at the first key and used on it alone (the binding refuses other threads).
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { common } from '@kit.AbilityKit';
import { Engine, KeyReply, LearnedItem, LentFile, Opener, readLayout, UserWord } from 'libyoumo_ohos.so';
import { PACK_NAME } from '../common/AppEngine';
import { ChosenLayouts } from '../common/Layouts';
import { Settings, settingsAfter, SettingsStore, SystemData, Writer } from '../common/Settings';
import { DoneNotes, Mailbox, SettleDoors, SettleHost, Settler } from '../common/Settle';
import { Exported, ImportCounts, Imports } from '../common/WordFiles';
import { ImportBatch, ItemRow, WordPut, WordRow } from '../common/Words';
import { KeyFeedback } from './KeyFeedback';
import { OwnEdits, deletionOf } from './OwnEdits';
import { prefsOf, SymbolStore } from './Symbols';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// what Android's APK holds rather than the text pack (EngineDataPlugin's assets), under the names the engine asks
// the engine's default, as iOS's
const MODEL_LEVEL = 'HIGH';
const APP_ASSETS = ['engine/emoji.data', 'engine/chaizi.data', 'engine/charinfo.data', 'engine/charlevels.data',
  'engine/opencc-s2tw.data'];

@ObservedV2
export class Shown {
  @Trace preedit: string = '';
  @Trace candidates: string[] = [];
  @Trace predicting: boolean = false;
  @Trace hasPreviousPage: boolean = false;
  @Trace hasNextPage: boolean = false;
  // why typing is plain letters: no pack, or the engine failed
  @Trace status: string = '';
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
  // the field's, safe until it says otherwise
  private static plainField: boolean = true;
  // a password's: what is picked there is not kept among the recently used (CapabilityFlag.PasswordOrSensitive)
  private static passwordField: boolean = false;
  // the language key's English: letters type themselves, as Android's English input method
  private static english: boolean = false;
  // pinyin by the nine keys
  private static nine: boolean = false;
  private static enterKeyType: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  // a pack that failed is not tried again (it is in the HAP and does not change); the learning directory (el2, not
  // writable before the first unlock) is the engine's to wait for
  private static readonly opener: Opener = new Opener();
  // where the cursor goes on the keyboard's own last edit
  private static readonly own: OwnEdits = new OwnEdits();
  private static store: SettingsStore | undefined = undefined;
  static readonly layouts: ChosenLayouts = new ChosenLayouts(readLayout);
  private static settings: Settings = new Settings();
  private static systemDark: boolean = false;
  // the open engine's
  private static settler: Settler | undefined = undefined;
  private static mailbox: Mailbox | undefined = undefined;
  private static readonly imports: Imports = new Imports();
  private static context: common.Context | undefined = undefined;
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
    // this sandbox's own directory, found at once
    const own = new SystemData(context);
    own.find(false);
    Typing.mailbox = new Mailbox(Typing.store, new DoneNotes(own));
    KeyFeedback.setContext(context);
    Typing.readSettings();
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

  // what the app's settings page wrote since the last field
  private static readSettings(): void {
    if (Typing.store !== undefined) {
      Typing.settings = settingsAfter(Typing.settings, Typing.store.read());
    }
    KeyFeedback.set(Typing.settings.haptic, Typing.settings.sound);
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
        Typing.opened();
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
    Typing.own.forget();
    Typing.readSettings();
    let attribute: inputMethodEngine.EditorAttribute | undefined = undefined;
    try {
      attribute = client.getEditorAttributeSync();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'no editor attribute: %{public}s', messageOf(e));
    }
    Typing.attributes(attribute);
    if (Typing.engine !== undefined && Typing.waitedFor(Typing.engine)) {
      Typing.close();
    }
    if (Typing.engine !== undefined) {
      const engine = Typing.engine;
      Typing.edit(() => engine.setOffset(offsetNow()));
      Typing.settler?.settle(Typing.mailbox);
    } else if (!Typing.plainField) {
      // here rather than at the first key, which would wait for it
      Typing.opened();
    }
    Typing.clear();
  }

  private static waitedFor(engine: Engine): boolean {
    try {
      return engine.userDirReady();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'user dir: %{public}s', messageOf(e));
      return false;
    }
  }

  // the field's attributes changed under the keyboard (another kind of field): what is typed is dropped
  static attributesChanged(attribute: inputMethodEngine.EditorAttribute): void {
    Typing.attributes(attribute);
    Typing.clear();
  }

  private static attributes(attribute: inputMethodEngine.EditorAttribute | undefined): void {
    Typing.plainField = attribute === undefined || PLAIN_PATTERNS.includes(attribute.inputPattern);
    Typing.passwordField = attribute !== undefined && PASSWORD_PATTERNS.includes(attribute.inputPattern);
    Typing.enterKeyType = attribute === undefined ? inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED :
      attribute.enterKeyType;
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
    if (Typing.own.own(newBegin, newEnd)) {
      return;
    }
    if (Typing.shown.preedit.length > 0 || Typing.shown.candidates.length > 0) {
      Typing.clear();
    }
  }

  // the field went away: what is typed is dropped, as on a cursor move
  static detach(): void {
    Typing.clear();
    Typing.client = undefined;
    Typing.shown.fieldStops++;
  }

  static close(): void {
    const engine = Typing.engine;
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

  private static opened(): Engine | undefined {
    if (Typing.engine === undefined) {
      const resources = Typing.resources;
      let raw: resourceManager.RawFileDescriptor | undefined = undefined;
      try {
        if (resources === undefined) {
          throw new Error('no resources');
        }
        raw = resources.getRawFdSync(PACK_NAME);
        const lent: LentFile[] = [];
        for (const name of APP_ASSETS) {
          try {
            const r = resources.getRawFdSync(name);
            lent.push({ name: name, fd: r.fd, offset: r.offset, length: r.length });
          } catch (e) {
            hilog.warn(DOMAIN, TAG, 'no %{public}s in the HAP: %{public}s', name, messageOf(e));
          }
        }
        let engine: Engine | null = null;
        const started = Date.now();
        try {
          engine = Typing.opener.within(raw.fd, raw.offset, raw.length, lent, `${Typing.filesDir}/engine`, offsetNow());
        } finally {
          // one that fails to close must not cost the engine opened (it would hold the learning directory)
          for (const l of lent) {
            try {
              resources.closeRawFdSync(l.name);
            } catch (e) {
              hilog.warn(DOMAIN, TAG, 'rawfile: %{public}s', messageOf(e));
            }
          }
        }
        hilog.info(DOMAIN, TAG, 'engine: opened in %{public}d ms', Date.now() - started);
        if (engine !== null) {
          Typing.engine = engine;
          Typing.shown.opens++;
          Typing.shown.status = '';
          // first: the engine has the habits on until it is told
          Typing.settler = Typing.settlerOf(engine);
          Typing.settler.settle(Typing.mailbox);
          if (Typing.nine) {
            engine.setNine(true);
          }
        }
      } catch (e) {
        const why = messageOf(e);
        Typing.shown.status = resources === undefined ? `键盘没拿到安装包的资源：${why}` :
          raw === undefined ? '这个安装包里没有文字包' : `文字包打不开：${why}`;
        hilog.error(DOMAIN, TAG, 'engine did not open: %{public}s', why);
      }
      if (raw !== undefined && resources !== undefined) {
        try {
          resources.closeRawFdSync(PACK_NAME);
        } catch (e) {
          hilog.warn(DOMAIN, TAG, 'rawfile: %{public}s', messageOf(e));
        }
      }
    }
    // without an engine the keys type themselves (, .), so they say so
    Typing.shown.plain = Typing.plainField || Typing.engine === undefined;
    return Typing.engine;
  }

  static key(name: string): void {
    // between fields: the engine would learn what no field takes
    if (Typing.client === undefined) {
      return;
    }
    const engine = Typing.plainField || Typing.english ? undefined : Typing.opened();
    if (engine === undefined) {
      Typing.plain(name);
      return;
    }
    // a plain field never reaches the engine
    if (!Typing.run(name, () => engine.key(name, Typing.learns()))) {
      Typing.plain(name);
    }
  }

  static pick(index: number): void {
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
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined) {
      Typing.run('', () => engine.pickAt(index, Typing.learns()));
    }
  }

  // false if the engine failed: what it showed is dropped, as Android's KeyRouter.call resets it, and the key is
  // left to type itself
  private static run(name: string, call: () => KeyReply): boolean {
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
      if (reply.deleteBefore > 0 || reply.commit.length > 0) {
        Typing.edit(() => {
          // IME Kit's "forward" is before the cursor (deleteBackward deletes what follows it); asked for generously,
          // whatever unit getForwardSync counts in, so a sequence the deletion ends in is seen whole
          const gone = reply.deleteBefore > 0 ?
            deletionOf(client.getForwardSync(reply.deleteBefore * 2 + 16), reply.deleteBefore) : undefined;
          Typing.own.edit(() => client.getTextIndexAtCursorSync(), gone?.length ?? 0, reply.commit.length);
          if (gone !== undefined) {
            client.deleteForwardSync(gone.count);
          }
          if (reply.commit.length > 0) {
            client.insertTextSync(reply.commit);
          }
        });
      }
      if (reply.handedBack) {
        Typing.plain(name);
      }
    }
    Typing.show(reply);
    return true;
  }

  // the engine's state and the bar emptied
  private static clear(): void {
    const engine = Typing.engine;
    if (engine !== undefined) {
      try {
        engine.reset();
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'reset: %{public}s', messageOf(e));
      }
    }
    Typing.show(undefined);
  }

  private static show(reply: KeyReply | undefined): void {
    Typing.shown.preedit = reply === undefined ? '' : reply.preedit;
    Typing.shown.candidates = reply === undefined ? [] : reply.candidates;
    Typing.shown.predicting = reply !== undefined && reply.predicting;
    Typing.shown.hasPreviousPage = reply !== undefined && reply.hasPreviousPage;
    Typing.shown.hasNextPage = reply !== undefined && reply.hasNextPage;
    Typing.shown.syllables = reply === undefined ? [] : reply.syllables;
    Typing.shown.syllablesId = reply === undefined ? 0 : reply.syllablesId;
  }

  // what a key does in the field by itself: without the engine, in a plain field, or the engine left it
  // what was being typed goes, as Android's switch of input method resets the old one
  /** Each punctuation key's mark as a key typed now commits it: none where keys type themselves. */
  static punctuation(): Record<string, string> {
    const engine = Typing.engine;
    if (Typing.plainField || Typing.english || engine === undefined) {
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

  static setEnglish(on: boolean): void {
    if (on !== Typing.english) {
      Typing.clear();
      Typing.english = on;
    }
  }

  /** Pinyin by the nine keys or by letters: what is typed goes, as on a switch of input method. */
  static setNine(on: boolean): void {
    if (on === Typing.nine) {
      return;
    }
    Typing.nine = on;
    Typing.shown.nine = on;
    const engine = Typing.engine;
    if (engine !== undefined) {
      try {
        engine.setNine(on);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'nine: %{public}s', messageOf(e));
      }
    }
    Typing.show(undefined);
  }

  /** 重输: what is typed dropped. */
  static retype(): void {
    Typing.clear();
  }

  /** Whether the engine has something typed (the nine keys' 1 and 0 then go into it). */
  static composing(): boolean {
    return Typing.shown.preedit.length > 0;
  }

  // a key that is never the engine's: the number board's digits, which would pick a candidate there
  static plain(name: string): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    if (name === 'enter') {
      Typing.enter(client);
      return;
    }
    if (name !== 'space' && name !== 'backspace' && name.length !== 1) {
      return;
    }
    Typing.edit(() => {
      const at = () => client.getTextIndexAtCursorSync();
      if (name === 'space') {
        Typing.own.edit(at, 0, 1);
        client.insertTextSync(' ');
      } else if (name === 'backspace') {
        Typing.own.edit(at, client.getForwardSync(1).length, 0);
        client.deleteForwardSync(1);
      } else {
        Typing.own.edit(at, 0, name.length);
        client.insertTextSync(name);
      }
    });
  }

  // the field may be gone by the time a key lands
  // a symbol picked on the panel, typed as it is, as the number board's keypad keys
  static text(text: string): void {
    const client = Typing.client;
    if (client === undefined) {
      return;
    }
    // PendingInputPolicy: what is typed goes in as its first candidate first, the rest dropped
    if (Typing.composing()) {
      Typing.pick(0);
      Typing.clear();
    }
    Typing.edit(() => {
      Typing.own.edit(() => client.getTextIndexAtCursorSync(), 0, text.length);
      client.insertTextSync(text);
    });
  }

  private static edit(f: () => void): void {
    try {
      f();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'field: %{public}s', messageOf(e));
    }
  }

  // a field with no action (unspecified) gets a new line, as Android's Enter key event gives a multi-line field; a
  // new-line field gets its action, since ArkWeb drops an inserted '\n'
  private static enter(client: inputMethodEngine.InputClient): void {
    if (Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED) {
      Typing.edit(() => {
        Typing.own.edit(() => client.getTextIndexAtCursorSync(), 0, 1);
        client.insertTextSync('\n');
      });
      return;
    }
    Typing.edit(() => {
      client.sendKeyFunction(Typing.enterKeyType).catch((e: Object) => {
        hilog.warn(DOMAIN, TAG, 'enter: %{public}s', messageOf(e));
      });
    });
  }
}

// the engine's doors for Settle.ets
class EngineDoors implements SettleDoors {
  private readonly engine: Engine;

  constructor(engine: Engine) {
    this.engine = engine;
  }

  setFuzzy(pairs: string[]): void {
    this.engine.setSettings(MODEL_LEVEL, pairs);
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
