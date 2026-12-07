// The keyboard's side of typing: keys to the Rust engine (libyoumo_ohos.so), its reply applied to the field. The
// engine is made on this thread at the first key and used on it alone (the binding refuses other threads).
import { inputMethodEngine } from '@kit.IMEKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Engine, KeyReply, Opener } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// in the HAP's rawfile: the input method's sandbox is not the app's, so a pack the app imported is out of its sight
const PACK_NAME = 'text.youmopack';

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
  @Trace enterLabel: string = '换行';
}

// fields whose keys type themselves, as Android's url/email/number scenes and its password fields: an address or a
// number has no use for pinyin or Chinese marks, and a password must not be learned
const PLAIN_PATTERNS: number[] = [
  inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_PASSWORD_NUMBER,
  inputMethodEngine.PATTERN_PASSWORD_SCREEN_LOCK, inputMethodEngine.PATTERN_NEW_PASSWORD,
  inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_NUMBER,
  inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_DATETIME,
  inputMethodEngine.PATTERN_ONE_TIME_CODE
];

function enterLabel(type: number): string {
  switch (type) {
    case inputMethodEngine.ENTER_KEY_TYPE_GO: return '前往';
    case inputMethodEngine.ENTER_KEY_TYPE_SEARCH: return '搜索';
    case inputMethodEngine.ENTER_KEY_TYPE_SEND: return '发送';
    case inputMethodEngine.ENTER_KEY_TYPE_NEXT: return '下一项';
    case inputMethodEngine.ENTER_KEY_TYPE_PREVIOUS: return '上一项';
    case inputMethodEngine.ENTER_KEY_TYPE_DONE: return '完成';
    default: return '换行';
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
  private static enterKeyType: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  // a pack that failed is not tried again (it is in the HAP and does not change); the learning directory (el2, not
  // writable before the first unlock) is the engine's to wait for
  private static readonly opener: Opener = new Opener();
  // where the cursor is after the keyboard's own last edit; -1 unknown
  private static expected: number = -1;

  static setFiles(filesDir: string, resources: resourceManager.ResourceManager): void {
    Typing.filesDir = filesDir;
    Typing.resources = resources;
  }

  static attach(client: inputMethodEngine.InputClient): void {
    Typing.client = client;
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
    Typing.enterKeyType = attribute === undefined ? inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED :
      attribute.enterKeyType;
    Typing.shown.plain = Typing.plainField;
    Typing.shown.enterLabel = enterLabel(Typing.enterKeyType);
    hilog.debug(DOMAIN, TAG, 'field: pattern %{public}d, enter %{public}d', attribute?.inputPattern ?? -1,
      Typing.enterKeyType);
  }

  // the cursor or selection moved: what is typed is dropped unless the keyboard's own commit put it there
  static selectionChanged(newBegin: number, newEnd: number): void {
    if (newBegin === newEnd && newBegin === Typing.expected) {
      return;
    }
    Typing.expected = -1;
    if (Typing.shown.preedit.length > 0 || Typing.shown.candidates.length > 0) {
      Typing.clear();
    }
  }

  // the field went away: what is typed is dropped, as on a cursor move
  static detach(): void {
    Typing.clear();
    Typing.client = undefined;
  }

  static close(): void {
    const engine = Typing.engine;
    Typing.engine = undefined;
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
        const engine = Typing.opener.within(raw.fd, raw.offset, raw.length, `${Typing.filesDir}/engine`, offsetNow());
        if (engine !== null) {
          Typing.engine = engine;
          Typing.shown.status = '';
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
    const engine = Typing.plainField ? undefined : Typing.opened();
    if (engine === undefined) {
      Typing.plain(name);
      return;
    }
    // learning: a plain field never reaches the engine
    if (!Typing.run(name, () => engine.key(name, true))) {
      Typing.plain(name);
    }
  }

  static pick(index: number): void {
    const engine = Typing.plainField ? undefined : Typing.engine;
    if (engine !== undefined && Typing.client !== undefined) {
      Typing.run('', () => engine.pick(index, true));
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
          if (reply.deleteBefore > 0) {
            // IME Kit's "forward" is before the cursor: deleteBackward deletes what follows it
            client.deleteForwardSync(reply.deleteBefore);
          }
          if (reply.commit.length > 0) {
            client.insertTextSync(reply.commit);
          }
        });
        Typing.edited(client);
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
  }

  // what a key does in the field by itself: without the engine, in a plain field, or the engine left it
  private static plain(name: string): void {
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
      if (name === 'space') {
        client.insertTextSync(' ');
      } else if (name === 'backspace') {
        client.deleteForwardSync(1);
      } else {
        client.insertTextSync(name);
      }
    });
    Typing.edited(client);
  }

  // the field may be gone by the time a key lands
  private static edit(f: () => void): void {
    try {
      f();
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'field: %{public}s', messageOf(e));
    }
  }

  private static edited(client: inputMethodEngine.InputClient): void {
    try {
      Typing.expected = client.getTextIndexAtCursorSync();
    } catch (e) {
      Typing.expected = -1;
    }
  }

  // a field with no action (unspecified) gets a new line, as Android's Enter key event gives a multi-line field; a
  // new-line field gets its action, since ArkWeb drops an inserted '\n'
  private static enter(client: inputMethodEngine.InputClient): void {
    if (Typing.enterKeyType === inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED) {
      Typing.edit(() => client.insertTextSync('\n'));
      Typing.edited(client);
      return;
    }
    Typing.edit(() => {
      client.sendKeyFunction(Typing.enterKeyType).catch((e: Object) => {
        hilog.warn(DOMAIN, TAG, 'enter: %{public}s', messageOf(e));
      });
    });
  }
}
