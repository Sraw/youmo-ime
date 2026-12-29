// 悬浮语音键盘, as Android's input/voice/VoiceBoard and VoiceBoardTalk: whether it is in the ordinary keyboard's place, its
// 说话 key's finger to a talk, the keys pressed beside one, 撤销, its slots and its spot. The rules are board's voice_board;
// ime/VoiceBoardView.ets draws it.
import { FloatSpot, VoiceBoardRules, voiceBoardShown, voiceBoardSize, voiceBoardSlots, voiceBoardSpot, voiceBoardStepped } from 'libyoumo_ohos.so';
import { VOICE_BOARD_ON, voiceSpotKeys } from '../common/StyleSettings';
import { Clock } from './Touches';
import { KeyFeedback } from './KeyFeedback';
import { SmallBoard, STYLE } from './KeyboardStyle';
import { Typing } from './Typing';
import { BoardTalk, BoardVoice, VOICE, VOICE_SHOWN } from './Voice';

const TAP_MS = 300;
const SLOTS = 4;
// after the slots' 0 to 3
export const SPACE = 4;
export const BACKSPACE = 5;
export const ENTER = 6;
export const KEYBOARD = 7;
export const HIDE = 8;
// voice_board::Act's numbers
const START = 1;
const INTO_ZONE = 3;
const OUT_OF_ZONE = 4;
const KEYS_FROM = 100;
const TAIL = 8;
const HEARING = '正在听…';

/** What the page does for it. */
export interface BoardPage {
  command: (name: string) => void;
  /** A slot's text, filled in where it has variables. */
  types: (text: string, variables: boolean) => void;
  /** SPACE, BACKSPACE or ENTER, as on the ordinary keyboard. */
  row: (key: number) => void;
}

@ObservedV2
export class VoiceBoard implements SmallBoard, BoardTalk {
  @Trace shown: boolean = false;
  // voice_board::State's name
  @Trace state: string = 'idle';
  @Trace slots: string[] = [];
  voice: BoardVoice = VOICE;
  page: BoardPage | undefined = undefined;
  private rules: VoiceBoardRules | undefined = undefined;
  // the ordinary keyboard is up for a panel
  private aside: boolean = false;
  private panel: boolean = false;
  private landed: boolean = false;
  private ticking: number = -1;
  // the text cursor's top and bottom as last told, px of the screen
  private caret: number[] = [];
  // never dragged, it moves off the cursor once as it is told, never after under the finger
  private placed: boolean = false;

  private made(): VoiceBoardRules {
    this.rules = this.rules ?? new VoiceBoardRules();
    return this.rules;
  }

  open(): void {
    if (Typing.inPassword() || Typing.shown.numberField) {
      Typing.tell('密码框和数字框里不用悬浮语音键盘');
      return;
    }
    if (!this.voice.boardOpens()) {
      return;
    }
    // no candidates on it
    if (Typing.composing()) {
      Typing.commitFirst();
    }
    Typing.putStyle(VOICE_BOARD_ON, true);
    this.aside = false;
    this.update();
  }

  private update(): void {
    this.slots = voiceBoardSlots(Typing.settingsNow().voiceBoardSlots);
    const show = voiceBoardShown({
      on: Typing.styleSettings().flag(VOICE_BOARD_ON), aside: this.aside, voicePack: this.voice.ready,
      textPack: Typing.shown.gate === undefined, onScreen: true, password: Typing.inPassword(), number: Typing.shown.numberField
    });
    if (show === this.shown) {
      return;
    }
    this.shown = show;
    this.placed = false;
    Typing.hush();
    STYLE.small = show ? this : undefined;
    STYLE.settleNow();
  }

  /** A field starts, its settings read; or what it is changed. */
  inputStarted(): void {
    if (!this.panel) {
      this.aside = false;
    }
    this.update();
  }

  /** The field goes, its talk's text in it. */
  inputStopped(): void {
    this.aside = false;
    this.caret = [];
    this.made().forget();
  }

  /** Something other than the keys is open on the ordinary keyboard, or gone. */
  panelChanged(up: boolean): void {
    this.panel = up;
    if (up && this.shown) {
      this.aside = true;
    } else if (!up) {
      this.aside = false;
    }
    this.update();
  }

  /** The ordinary keyboard is up for a panel alone, and the board after it. */
  waits(): boolean {
    return this.aside;
  }

  // the finger's

  /** A finger is talking: the other keys and the bar do nothing. */
  held(): boolean {
    return this.state === 'pressed' || this.state === 'held' || this.state === 'cancel';
  }

  told(event: string, dy: number = 0, key: number = 0): void {
    const acts = this.made().told(event, Clock.now(), dy, key);
    this.state = this.made().state();
    acts.forEach((a: number) => this.does(a));
  }

  private does(act: number): void {
    if (act >= KEYS_FROM) {
      this.run(act - KEYS_FROM);
    } else if (act === START) {
      this.start();
    } else {
      this.voice.boardDoes(act);
      if (act === INTO_ZONE || act === OUT_OF_ZONE) {
        KeyFeedback.tick();
      }
    }
  }

  private start(): void {
    Typing.hush();
    this.made().began('');
    this.landed = false;
    if (!this.voice.beginPressed(this)) {
      this.told('ended');
      return;
    }
    KeyFeedback.buzz(true);
    Clock.stop(this.ticking);
    this.ticking = Clock.later(() => this.told('tick'), TAP_MS);
  }

  // BoardTalk, the voice's

  lands(): void {
    // read as its first words go in: selected at the press, it may no longer be
    if (!this.landed) {
      this.landed = true;
      this.made().began(Typing.voice.shows().length > 0 ? '' : Typing.selectedNow());
    }
  }

  wrote(text: string): void {
    this.made().wrote(text);
  }

  interrupted(): void {
    this.told('interrupted');
  }

  /** The talk stopped listening by itself: it is ending, and nothing more is to be told it. */
  stopped(): void {
    this.made().told('quiet', Clock.now(), 0, 0);
    this.state = this.made().state();
  }

  drops(): boolean {
    return this.made().told('left', Clock.now(), 0, 0).length > 0;
  }

  over(said: string): void {
    Clock.stop(this.ticking);
    const waited = this.made().told('ended', Clock.now(), 0, 0);
    this.state = this.made().state();
    waited.forEach((a: number) => this.does(a));
    if (waited.length === 0 && said.length === 0) {
      this.offerUndo();
    }
  }

  // the other keys'

  key(key: number): void {
    if (key === HIDE) {
      if (!this.held()) {
        Typing.hideKeyboard();
      }
      return;
    }
    this.told('key', 0, key);
  }

  // in its turn after a talk
  private run(key: number): void {
    if (key === KEYBOARD) {
      Typing.putStyle(VOICE_BOARD_ON, false);
      this.update();
      return;
    }
    if (key < SLOTS) {
      this.slot(this.slots[key] ?? '');
    } else {
      this.page?.row(key);
    }
    this.made().forget();
  }

  private slot(slot: string): void {
    const what = slot.substring(1);
    if (slot.startsWith('c')) {
      this.page?.command(what);
    } else if (slot.startsWith('t') && this.overMark(what)) {
      Typing.putBefore(1, what);
    } else {
      this.page?.types(what, slot.startsWith('v'));
    }
  }

  private overMark(mark: string): boolean {
    const rules = this.made();
    return rules.count() >= 0 && rules.mark(mark, Typing.textBefore(rules.units()));
  }

  private offerUndo(): void {
    const count = this.made().count();
    if (count > 0 && this.shown && Typing.shown.showing && Typing.settingsNow().voiceBoardUndo) {
      Typing.tell(`打出了 ${count} 个字`, () => this.undo());
    }
  }

  private undo(): void {
    const rules = this.made();
    const undone = rules.undo(Typing.textBefore(rules.units()));
    if (undone === null) {
      Typing.tell('没有可恢复的内容');
    } else {
      Typing.putBefore(undone.delete, undone.put);
    }
  }

  // the 说话 key's words

  /** The first line, and the second where there is one. */
  lines(): string[] {
    const heard = VOICE_SHOWN.heard;
    // what the field shows of it is not said twice
    const tail = heard.length === 0 || Typing.voice.shows().length > 0 ? '' : heard.length > TAIL ? `…${heard.substring(heard.length - TAIL)}` : heard;
    const status = VOICE_SHOWN.status === HEARING ? '' : VOICE_SHOWN.status;
    switch (this.state) {
      case 'cancel':
        return ['松开手指，取消'];
      case 'ending':
        return ['识别中…'];
      case 'pressed':
      case 'held':
        return status.length > 0 ? [status] : tail.length > 0 ? [tail, '松开上屏'] : ['松开上屏', '上滑取消'];
      case 'tapped':
        return [status.length > 0 ? status : tail.length > 0 ? tail : HEARING, '再点一下结束'];
      default:
        return ['按住说话'];
    }
  }

  /** Heard, and so its wave is drawn. */
  hears(): boolean {
    return VOICE_SHOWN.status === HEARING && (this.state === 'pressed' || this.state === 'held' || this.state === 'tapped');
  }

  // SmallBoard, its place

  sizeVp(wide: number): number[] {
    const size = voiceBoardSize(wide);
    return [size.width, size.height];
  }

  spot(landscape: boolean, size: number[], room: number[], top: number, density: number): FloatSpot {
    const at = voiceBoardSpot(this.kept(landscape), size, room, density, this.caret.map((y: number) => y - top));
    return { x: at[0], y: at[1] };
  }

  private kept(landscape: boolean): number[] {
    return voiceSpotKeys(landscape).map((k: string) => Typing.styleSettings().number(k));
  }

  keep(landscape: boolean, spot: FloatSpot): void {
    const keys = voiceSpotKeys(landscape);
    Typing.putStyle(keys[0], spot.x);
    Typing.putStyle(keys[1], spot.y);
  }

  /** A screen reader's, -1, 0 or 1 each way; both 0, back to the first place. */
  step(dx: number, dy: number): void {
    const now = STYLE.smallSpot();
    const landscape = STYLE.landscape();
    const to = dx === 0 && dy === 0 ? [-1, -1] : voiceBoardStepped(now.x, now.y, dx, dy);
    this.keep(landscape, { x: to[0], y: to[1] });
    STYLE.place();
  }

  /** px of the screen. */
  cursorAt(top: number, bottom: number): void {
    this.caret = [top, bottom];
    if (this.shown && !this.placed) {
      this.placed = true;
      STYLE.place();
    }
  }
}

export const VOICE_BOARD: VoiceBoard = new VoiceBoard();
