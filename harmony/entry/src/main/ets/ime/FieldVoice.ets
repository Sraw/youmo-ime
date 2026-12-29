// A voice talk in the field: its preview, its text put in, the field it owns, and 改错后问要不要记住 after it. What it does to
// the field and the engine goes through Typing's doors.
import { inputMethodEngine } from '@kit.IMEKit';
import { Engine, KeyReply, VoiceAskNow, VoicePreviewWatch, VoiceRemembered, voiceRestOf } from 'libyoumo_ohos.so';
import { Wrote } from '../common/ClipTake';
import { Settings, VOICE_ASK_HINTED, VOICE_ASK_SHOWN, VOICE_ASK_TAKEN } from '../common/Settings';
import { Field } from './Field';
import { FIELD_READ } from './FieldWord';
import { Clock } from './Touches';
import { CHANGED_MS } from './VoiceWait';

// EngineNotices.ONCE_MS
export const ONCE_MS = 8000;
// a preview put this short before another field starts may have gone into that one
const STRAY_MS = 300;
// the field's text read lags what was put by some 20 ms (measured)
const STRAY_READ_MS = 50;
// a word typed back over voice's to the field read for 记住: past the key, the app done with it
const ASK_READ_MS = 100;

/** A talk's: what it is told of the field while it is on. */
export interface VoiceHooks {
  // the field the talk began in, as Typing tells one from another
  field: string;
  // [owns]: the preview in the field is still the talk's; [started]: not only its attributes changed
  restarted: (same: boolean, owns: boolean, started: boolean) => void;
  taken: (gone: boolean) => void;
  // something it said may be in the field yet
  asideWaits?: () => boolean;
}

/** What a talk asks of the typing; what the field or the engine throws is caught by [edit]. */
export interface FieldVoiceDoors {
  client: () => Field | undefined;
  engine: () => Engine | undefined;
  settings: () => Settings;
  // the field's, as last told
  identity: () => string;
  returnKey: () => number;
  terminal: () => boolean;
  stopping: () => boolean;
  // not learned from
  sensitive: () => boolean;
  composing: () => boolean;
  selecting: () => boolean;
  before: (client: Field, codePoints: number) => string | null;
  after: (client: Field, units: number) => string | null;
  edit: (f: () => void) => boolean;
  run: (reply: KeyReply) => void;
  // typed as it is, of the talk [talk]
  put: (text: string, talk: number) => Wrote;
  turnedAway: (text: string) => boolean;
  dropAside: () => void;
  endPreview: (client: Field) => void;
  tell: (said: string, undo?: () => void, act?: string, ms?: number) => void;
  // the timer of what is said now, and the end of it
  saying: () => number;
  unsaid: () => void;
  leftOf: (key: string, value: string | number | boolean) => void;
}

export class FieldVoice {
  // which voice talk, its stretches repeated as one
  private count: number = 0;
  previewed: boolean = false;
  private previewAt: number = -1;
  private previewText: string = '';
  private previewPut: number = 0;
  talk: VoiceHooks | undefined = undefined;
  // 记住's read of the field, waiting for the key's end
  private asking: number = -1;
  // the notice that asks, or says it was done, by its timer (saying)
  private notice: number | undefined = undefined;
  // what the selection says of the preview, decided in Rust; made at the first talk
  watch: VoicePreviewWatch | undefined = undefined;
  // a selection made with no preview up was told the talk
  private selected: boolean = false;
  // the Return key of the talk's field, and whether another started since that only its own tells apart
  private returnKey: number = inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED;
  private apart: boolean = false;

  private readonly doors: FieldVoiceDoors;

  constructor(doors: FieldVoiceDoors) {
    this.doors = doors;
  }

  /** A talk began in this field: told, while it is on, of the field starting again and of its preview taken. */
  began(hooks: VoiceHooks): void {
    hooks.field = this.doors.identity();
    this.talk = hooks;
    this.count++;
    this.selected = false;
    this.returnKey = this.doors.returnKey();
    this.apart = false;
    this.doors.dropAside();
    this.doors.edit(() => this.doors.engine()?.voiceTalkBegan());
    this.watch = this.watch ?? new VoicePreviewWatch();
    this.watch.begin(hooks.field);
  }

  /** The field about to be let go: the keyboard's preview off it, what showed typed in its place when [types] (not
   *  when the talk went with the field), and nothing of the talk after. */
  leave(types: boolean): void {
    const client = this.doors.client();
    if (client !== undefined && this.previewed) {
      const text = this.previewText;
      const owns = this.owns();
      this.preview(client, '');
      if (types && owns) {
        this.saidText(text);
      }
    }
    this.talk = undefined;
  }

  // a talk's text goes into the field it began in alone: a late turn never reaches the next field or app
  private owns(): boolean {
    return this.talk !== undefined && !this.apart && (this.watch?.owns(this.doors.identity()) ?? false);
  }

  /** What of the talk shows in the field as its preview. */
  shows(): string {
    return this.previewed ? this.previewText : '';
  }

  /** What of [text], which the field did not take, it has not either: its preview, [shown] last, stays as text where the
   *  field went first, and only a field that can be read says it does not. */
  rest(text: string, shown: string): string {
    const client = this.doors.client();
    const now = client !== undefined && this.owns() ? this.doors.before(client, shown.length) : null;
    return now === null || now.endsWith(shown) ? voiceRestOf(text, shown) : text;
  }

  ended(): void {
    this.talk = undefined;
    this.doors.edit(() => {
      this.told(this.doors.engine()?.voiceTalkEnded() ?? null);
    });
  }

  /** 改错后问要不要记住's field, as it is now: a number's, a phone's, a date's and a one-time code's ask as little as a
   *  password's, their keys going past the engine. */
  askNow(): VoiceAskNow {
    return {
      on: this.doors.settings().voiceAsk,
      sensitive: this.doors.sensitive(),
      started: this.doors.client() !== undefined && !this.doors.stopping()
    };
  }

  asks(): boolean {
    const now = this.askNow();
    return now.on && !now.sensitive;
  }

  // a talk's [text], all of it in: the engine follows it from here, where the field asks
  private told(text: string | null): void {
    const client = this.doors.client();
    if (text === null || client === undefined || this.doors.stopping()) {
      return;
    }
    const before = this.asks() ? this.doors.before(client, FIELD_READ) : null;
    this.doors.edit(() => this.doors.engine()?.voiceTold(text, before, this.doors.settings().voiceAskHinted, this.askNow()));
  }

  // [text] not of the talk's own went in: what the engine has to ask of it is asked once the key is done
  askPut(text: string): void {
    const engine = this.doors.engine();
    if (engine === undefined) {
      return;
    }
    this.doors.edit(() => {
      const window = engine.voiceAskPut(text, this.askNow());
      if (window !== null) {
        Clock.stop(this.asking);
        this.asking = Clock.later(() => this.askVoiceWord(window), ASK_READ_MS);
      }
    });
  }

  private askVoiceWord(window: number): void {
    const client = this.doors.client();
    const engine = this.doors.engine();
    // not over a letter just typed: 记住 would drop it
    if (client === undefined || engine === undefined || !this.asks() || this.doors.composing()) {
      return;
    }
    const before = this.doors.before(client, FIELD_READ);
    const after = this.doors.after(client, FIELD_READ * 2);
    this.doors.edit(() => {
      const ask = engine.voiceAsks(window, before, after, this.doors.settings().voiceAskHinted, this.askNow());
      if (ask === null) {
        return;
      }
      if (ask.hint) {
        this.doors.settings().voiceAskHinted = true;
        this.doors.leftOf(VOICE_ASK_HINTED, true);
        this.doors.tell(ask.said, undefined, undefined, ONCE_MS);
        return;
      }
      this.doors.settings().voiceAskShown++;
      this.doors.leftOf(VOICE_ASK_SHOWN, this.doors.settings().voiceAskShown);
      this.doors.tell(ask.said, () => this.rememberVoiceWord(ask.id), ask.action);
      this.notice = this.doors.saying();
    });
  }

  private rememberVoiceWord(id: number): void {
    const engine = this.doors.engine();
    if (engine === undefined || this.doors.client() === undefined) {
      return;
    }
    let done: VoiceRemembered | null = null;
    this.doors.edit(() => {
      done = engine.voiceRemember(id);
    });
    const d = done as VoiceRemembered | null;
    if (d === null) {
      return;
    }
    this.doors.run(d.reply);
    if (!d.undo) {
      this.doors.tell(d.said);
      return;
    }
    this.taken(1);
    this.doors.tell(d.said, () => {
      this.taken(-1);
      this.doors.edit(() => engine.voiceForget(id));
    });
    this.notice = this.doors.saying();
  }

  private taken(by: number): void {
    this.doors.settings().voiceAskTaken = Math.max(0, this.doors.settings().voiceAskTaken + by);
    this.doors.leftOf(VOICE_ASK_TAKEN, this.doors.settings().voiceAskTaken);
  }

  // input ended, or the field became one that does not ask: nothing of what voice typed is kept
  askReset(): void {
    Clock.stop(this.asking);
    this.asking = -1;
    // its word, over a password now
    if (this.notice === this.doors.saying()) {
      this.doors.unsaid();
    }
    this.notice = undefined;
    this.doors.edit(() => this.doors.engine()?.voiceAskReset());
  }

  // [started]: the field started again, which ends its preview; else its attributes changed
  restarted(started: boolean): void {
    const talk = this.talk;
    if (started) {
      this.apart = this.apart || this.doors.returnKey() !== this.returnKey;
      this.selected = false;
      const client = this.doors.client();
      // the system turns to the next field some ms before it tells: what was put then is in this one
      if (client !== undefined && this.previewed && !this.owns() && Clock.now() - this.previewPut < STRAY_MS) {
        const text = this.previewText;
        Clock.later(() => this.takeStray(client, text), STRAY_READ_MS);
      }
      this.previewed = false;
      this.previewAt = -1;
    }
    if (talk !== undefined) {
      const said = this.watch?.restarted(this.doors.identity(), started) ?? [false, false];
      const same = said[0] && !this.apart;
      const composes = same && !this.selected && !this.doors.terminal();
      if (!started) {
        // the field's own once no other started right after it
        Clock.later(() => {
          this.returnKey = talk === this.talk ? this.doors.returnKey() : this.returnKey;
        }, CHANGED_MS);
      }
      // changed alone, it may compose there though nothing does now (a chat box emptied as it sent)
      talk.restarted(same, started ? said[1] && this.previewed : composes, started);
    }
  }

  // only if it is there: an empty preview would replace what the field has selected
  private takeStray(client: Field, text: string): void {
    if (client === this.doors.client() && (this.doors.before(client, text.length) ?? '').endsWith(text)) {
      this.doors.endPreview(client);
    }
  }

  // the selection's news of the preview, decided by Rust's PreviewWatch: the field read for whether it is empty
  moved(client: Field, begin: number, end: number, talk: VoiceHooks): void {
    // selected while nothing of the talk shows in the field: from here the layer alone does, and the end types over it
    if (!this.previewed) {
      this.tellSelected(begin !== end, talk);
    }
    const again = this.watch?.bounced(begin, end, Clock.now()) ?? [];
    if (again.length === 2) {
      this.doors.edit(() => client.selectByRangeSync({ start: again[0], end: again[1] }));
    }
    if (again.length > 0) {
      return;
    }
    let empty = false;
    this.doors.edit(() => {
      empty = client.getForwardSync(1).length === 0 && client.getBackwardSync(1).length === 0;
    });
    const taken = this.watch?.moved(begin, end, empty) ?? '';
    if (taken.length > 0) {
      this.preview(client, '');
      const to = this.watch?.putBack(Clock.now()) ?? [];
      if (to.length === 2) {
        this.doors.edit(() => client.selectByRangeSync({ start: to[0], end: to[1] }));
      }
      talk.taken(taken === 'gone');
      this.tellSelected(begin !== end, talk);
    }
  }

  private tellSelected(selected: boolean, talk: VoiceHooks): void {
    if (selected || this.selected) {
      this.selected = selected;
      const same = this.owns();
      talk.restarted(same, same && !selected && !this.doors.terminal(), false);
    }
  }

  /** A talk's text: [typed] goes in as typed, never paired as keys are (Android's voice text), then [composing] shows
   *  in the field's preview after it. False: the field took nothing of [typed]. */
  compose(typed: string, composing: string): boolean {
    this.doors.dropAside();
    const client = this.doors.client();
    if (client === undefined || !this.owns()) {
      return false;
    }
    let wrote: Wrote = 'all';
    // over a selection just made, the talk not told of it yet: the preview would take its place
    const over = typed.length === 0 && !this.previewed && this.doors.selecting();
    if (typed.length > 0) {
      const at = this.previewed ? this.previewAt : -1;
      // the preview's text would otherwise stay in the field beside what is typed in its place
      this.preview(client, '');
      wrote = this.saidText(typed);
      this.typed(client, wrote === 'all' ? at : -1, typed.length);
      this.wrote(client);
    }
    if (!over && !this.doors.terminal()) {
      this.preview(client, composing);
    }
    return wrote !== 'none';
  }

  // the keyboard's own preview comes off whatever the field became; only text waits on the field being the talk's.
  // False: the field took nothing of [text]
  commit(text: string): boolean {
    this.doors.dropAside();
    const client = this.doors.client();
    if (client === undefined) {
      return false;
    }
    let wrote: Wrote = 'none';
    const at = this.previewed ? this.previewAt : -1;
    this.preview(client, '');
    if (text.length > 0 && this.owns()) {
      wrote = this.saidText(text);
      this.typed(client, wrote === 'all' ? at : -1, text.length);
      this.wrote(client);
    }
    return wrote !== 'none';
  }

  // what the field takes nothing of, the talk itself offers
  private saidText(text: string): Wrote {
    this.doors.dropAside();
    const engine = this.doors.engine();
    let talk = 0;
    this.doors.edit(() => {
      talk = engine?.voicePosting() ?? 0;
    });
    let wrote = this.doors.put(text, this.count);
    if (wrote === 'none' && !this.doors.turnedAway(text)) {
      wrote = 'all';
    }
    this.doors.edit(() => {
      this.told(engine?.voiceLanded(talk, wrote === 'all' ? text : null) ?? null);
    });
    return wrote;
  }

  // a talk's text typed in the place of the preview that was at [at] (-1: none, or the field did not take it all)
  private typed(client: Field, at: number, len: number): void {
    this.doors.edit(() => this.watch?.typed(at, len, client.getTextIndexAtCursorSync()));
  }

  // the cursor the keyboard's own write left, whose selection change comes back later
  private wrote(client: Field): void {
    this.doors.edit(() => {
      const cursor = client.getTextIndexAtCursorSync();
      this.watch?.wrote(this.previewAt, this.previewed ? this.previewText.length : 0, cursor);
    });
  }

  private preview(client: Field, text: string): void {
    if (text.length === 0) {
      if (this.previewed) {
        this.previewed = false;
        this.doors.endPreview(client);
        this.wrote(client);
        this.previewAt = -1;
        this.previewText = '';
      }
      return;
    }
    this.doors.edit(() => {
      if (!this.previewed) {
        const read = client.getTextIndexAtCursorSync();
        this.previewAt = this.watch?.startsAt(read) ?? read;
      }
      client.setPreviewTextSync(text, { start: -1, end: -1 });
      this.previewText = text;
      this.previewPut = Clock.now();
      this.previewed = true;
    });
    this.wrote(client);
  }
}
