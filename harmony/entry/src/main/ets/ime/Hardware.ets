// A hardware keyboard, as Android's: each key through the engine as itself (what it leaves is the app's), Shift or
// Ctrl+Space for 中/英 and Ctrl+Shift for the next input method; while it types, the touch keyboard gives way to a small
// window at the cursor (the panel as FLAG_CANDIDATE, HardwarePage) until its keyboard icon is tapped.
import { inputMethodEngine } from '@kit.IMEKit';
import { KeyEvent as InputKeyEvent } from '@kit.InputKit';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { HardwareKeys, HardwarePlace, WindowSpot } from 'libyoumo_ohos.so';
import { WINDOW_OFF } from '../common/HardwareSettings';
import { FORWARD_DELETE, hardRoute, HardRoute, KeyFacts, typedHere, typesCharacter } from './HardwareRoutes';
import { nameOf } from '../common/InputMethods';
import { PANEL_ROOM } from './PanelRoom';
import { READING_LINE } from './Readings';
import { STYLE } from './KeyboardStyle';
import { Typing } from './Typing';

// hardware_door.rs's Next (Ctrl+Shift); 1 is Toggle
const NEXT_ACTION = 2;
const DOMAIN = 0x5970;
const TAG = 'youmo';
// HardwareKeys' bits
const CTRL = 1;
const SHIFT = 2;
const ALT = 4;
const META = 8;
const CAPS = 16;
const NUM = 32;
const UP = 64;
// the system's key actions
const KEY_DOWN = 1;
const KEY_UP = 2;
// in vp: the lone keyboard button's side, its gap after the cursor, the margin with no cursor, the window's widths
const BUTTON = 44;
const BESIDE = 4;
const EDGE = 8;
const WIDE = 420;
const NARROW = 200;
const BACKSPACE = 2055;
// Space, Return and the number pad's: with no character of their own, in turn behind keys that wait for the engine
const SPACE = 2050;
const RETURNS = [2054, 2119];
const WAITS_BEHIND = [SPACE].concat(RETURNS);

// a key taken to wait for an engine that did not open: the app's by then, typed for it
function unheard(k: KeyFacts): void {
  if (RETURNS.includes(k.code)) {
    Typing.key('enter');
  } else {
    Typing.text(k.code === SPACE ? ' ' : String.fromCodePoint(k.unicodeChar));
  }
}
// the most of the screen's height the system lets a panel have: a higher one is refused
const MOST_HIGH = 0.7;
// a held candidate's menu, its lines scrolled past it
const MENU_HIGH = 260;
const MENU_WIDE = 320;
// the code row's font in fp, the window's padding in vp; how long a switch's name shows
const CODE_FONT = 15;
const PADDING = 8;
const SAID_MS = 1000;

// a candidate's line, of the text size
const LINE = 1.5;
// vp over it where only hints' readings show (Readings' HINT_FLOOR at its line height), kept for every candidate so that
// the window keeps one height
const HINT_ROOM = 9.4;

/** 候选词注音, as the settings hold it. */
export function readingStyle(): string {
  return PANEL_ROOM.text.reading;
}

/** px of a candidate's line, its text [px] high: room above for pinyin, or for a rare character's reading. */
export function candidateHigh(px: number, density: number): number {
  const style = readingStyle();
  return style === 'Pinyin' ? px * (LINE + READING_LINE) : style === 'Off' ? Math.max(px * LINE, 1.06 * px + 2 * HINT_ROOM * density) : px * LINE;
}

/** px of the candidates' lines and of the menu under them, [lines] and [menu] high with room for both: else each has its share. */
export function windowShares(room: number, lines: number, menu: number): number[] {
  const under = Math.min(menu, Math.max(room - lines, room / 2));
  return [Math.min(lines, room - under), under];
}

@ObservedV2
export class HardShown {
  // the window is up in place of the touch keyboard
  @Trace on: boolean = false;
  // the input method just switched to, said for a moment
  @Trace said: string = '';
  // a held candidate's menu is open in it
  @Trace menu: boolean = false;
  // px of 竖排's lines, scrolled where the window has no room for them all
  @Trace listHigh: number = 0;
}

export class Hardware {
  readonly shown: HardShown = new HardShown();
  private readonly keys: HardwareKeys = new HardwareKeys();
  private panel: inputMethodEngine.Panel | undefined = undefined;
  // the cursor's line in px: x, top, bottom; empty while none is told
  private cursor: number[] = [];
  private readonly where: HardwarePlace = new HardwarePlace();
  // the window's last place and size in px, and a drag's start: the finger's place and the window's
  private spot: number[] = [0, 0];
  private size: number[] = [0, 0];
  // the last size the system took
  private taken: number[] = [0, 0];
  private dragFrom: number[] = [];
  // a Shift+Delete that forgot: its repeats are taken too
  private forgetting: boolean = false;
  // the engine open whose candidates are paged (Shown.opens), -1 none
  private paged: number = -1;
  private im: string = '';
  private saidTimer: number = -1;
  // the window shown in this field, by the input method: the system shows none in candidate style
  private visible: boolean = false;

  listen(): void {
    const delegate = inputMethodEngine.getKeyboardDelegate();
    delegate.on('keyEvent', (e: InputKeyEvent): boolean => this.key(e));
    // y is the cursor's top: the window put at y covered the line typed on
    delegate.on('cursorContextChange', (x: number, y: number, high: number) => {
      this.cursor = [x, y, y + high];
      if (this.shown.on) {
        this.place();
      }
    });
  }

  setPanel(panel: inputMethodEngine.Panel): void {
    this.panel = panel;
  }

  /**
   * A field wants a keyboard with the window still in the touch keyboard's place: the hardware keyboard may be gone by now,
   * which the system does not tell, so the way back to the touch keyboard is shown before any key; 禁用 since, that itself.
   */
  wanted(): void {
    if (Typing.hardSettings().window === WINDOW_OFF) {
      this.leave();
    } else if (this.shown.on) {
      // its hide may be told after this
      this.visible = false;
      this.show();
    }
  }

  /** The system hid the panel, as another app opened does with no inputStop. */
  hidden(): void {
    this.visible = false;
  }

  /** The field gone: a key held may never be let go. */
  fieldStopped(): void {
    this.keys.forget();
    this.paged = -1;
    this.cursor = [];
    this.dragFrom = [];
    this.forgetting = false;
    this.where.newField();
    if (this.shown.on) {
      this.visible = false;
      this.panel?.hide().catch((e: Object) => hilog.error(DOMAIN, TAG, 'hardware window: %{public}s', JSON.stringify(e)));
    }
  }

  /** Whether the touch keyboard's room is for the panel: not while the window is up. */
  fixed(): boolean {
    return !this.shown.on;
  }

  /** A key of the hardware keyboard; public for the harness. True: it goes no further. */
  key(e: InputKeyEvent): boolean {
    if (e.action !== KEY_DOWN && e.action !== KEY_UP) {
      return false;
    }
    const code = e.key.code;
    const up = e.action === KEY_UP;
    const mods = (e.ctrlKey ? CTRL : 0) | (e.shiftKey ? SHIFT : 0) | (e.altKey ? ALT : 0) | (e.logoKey ? META : 0) |
      (e.capsLock ? CAPS : 0) | (e.numLock ? NUM : 0) | (up ? UP : 0);
    this.noteIm();
    // told even of a key the engine never sees: else letting go of Shift soon after would switch 中/英
    const press = this.keys.press(code, mods, Math.floor(e.actionTime / 1000), Typing.hardSettings().shortcuts);
    let took = false;
    if (code === FORWARD_DELETE && up) {
      this.forgetting = false;
    }
    if (!press.consumed) {
      const facts = new KeyFacts(code, e.unicodeChar, e.ctrlKey, e.altKey, e.logoKey, e.shiftKey);
      const route = hardRoute(facts, up, this.forgetting, () => Typing.forgetHighlighted());
      if (route === HardRoute.FORGET) {
        // as Android: taken while one is highlighted, the engine's answer too late for the key
        this.forgetting = true;
        took = true;
      } else if (route === HardRoute.APP) {
        Typing.changedPast(up);
        return false;
      } else {
        if (!up && typesCharacter(facts)) {
          this.enter();
        }
        const typed = (): boolean => {
          const engines = Typing.hardwareKey(code, mods, up);
          const own = typedHere(facts, up, engines);
          return own.length > 0 ? Typing.text(own) !== 'none' : engines;
        };
        // before the engine first opens, in turn with the screen's keys; the app's own were it not to open
        const waits = !up && (typesCharacter(facts) || Typing.holding() && WAITS_BEHIND.includes(code));
        if (!up && code === BACKSPACE && Typing.takeBackHeld()) {
          took = true;
        } else if (waits && Typing.hold(() => {
          if (!typed()) {
            unheard(facts);
          }
        }, true)) {
          took = true;
        } else {
          took = typed();
        }
      }
    }
    const taken = press.consumed || this.keys.engineTook(code, up, took);
    if (!taken) {
      Typing.changedPast(up);
    }
    if (press.action !== 0 && !Typing.hold(() => this.switchIm(press.action), false)) {
      this.switchIm(press.action);
    }
    return taken;
  }

  // the input method changed by anything else (🌐, the picker) is where Shift comes back to from English
  private noteIm(): void {
    const im = Typing.shown.im;
    if (im !== this.im) {
      this.im = im;
      this.keys.changed(im, im, Typing.enabledMethods());
    }
  }

  private switchIm(action: number): void {
    const to = this.keys.switchTo(action, Typing.shown.im, Typing.enabledMethods());
    if (to === null) {
      return;
    }
    // Ctrl+Shift as 🌐: after a pause back to the one used before
    if (action === NEXT_ACTION) {
      Typing.nextMethod();
    } else {
      Typing.chooseMethod(to);
    }
    this.noteIm();
    if (this.shown.on) {
      this.shown.said = nameOf(Typing.shown.im);
      clearTimeout(this.saidTimer);
      this.saidTimer = setTimeout(() => this.shown.said = '', SAID_MS);
    }
  }

  // the window in place of the touch keyboard, the engine's candidates a page at a time for its digits
  private enter(): void {
    // 禁用: the touch keyboard stays, its bar the whole list
    if (Typing.hardSettings().window === WINDOW_OFF) {
      this.leave();
      return;
    }
    if (this.paged !== Typing.shown.opens) {
      this.paged = Typing.shown.opens;
      Typing.hardwarePaging(true);
    }
    if (this.shown.on) {
      this.show();
      return;
    }
    if (this.panel === undefined) {
      return;
    }
    const panel = this.panel;
    this.visible = true;
    this.shown.on = true;
    PANEL_ROOM.held = true;
    try {
      panel.changeFlag(inputMethodEngine.PanelFlag.FLAG_CANDIDATE);
      STYLE.taken();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'hardware window: %{public}s', JSON.stringify(e));
      this.shown.on = false;
      PANEL_ROOM.held = false;
      this.visible = false;
      return;
    }
    panel.setUiContent('ime/HardwarePage')
      .then(() => this.place())
      .then(() => Typing.inField() ? panel.show() : undefined)
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'hardware window: %{public}s', JSON.stringify(e)));
  }

  // the window in this field, where it is not yet
  private show(): void {
    const panel = this.panel;
    if (panel === undefined || this.visible) {
      return;
    }
    this.visible = true;
    // the field may be gone by the time it is placed
    this.place().then(() => Typing.inField() ? panel.show() : undefined)
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'hardware window: %{public}s', JSON.stringify(e)));
  }

  /** The window's keyboard icon: the touch keyboard back, and the bar's whole list. */
  leave(): void {
    if (!this.shown.on || this.panel === undefined) {
      return;
    }
    const panel = this.panel;
    this.shown.on = false;
    PANEL_ROOM.held = false;
    this.visible = false;
    this.size = [0, 0];
    this.taken = [0, 0];
    this.dragFrom = [];
    this.shown.said = '';
    this.paged = -1;
    Typing.hardwarePaging(false);
    // a size refused leaves the panel at the system's: it still types, so it is shown all the same
    panel.setUiContent('ime/KeyboardPage')
      .then(() => {
        PANEL_ROOM.forget();
        return STYLE.settle(panel);
      })
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'touch keyboard: %{public}s', JSON.stringify(e)))
      // the field gone meanwhile: the system shows it at the next one
      .then(() => Typing.inField() ? panel.show() : undefined)
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'touch keyboard show: %{public}s', JSON.stringify(e)));
  }

  /** What the window shows changed: its size and place anew. */
  relayout(): void {
    if (!this.alone()) {
      // typed on mid-drag: the window follows the cursor again
      this.dragFrom = [];
    }
    if (this.shown.on && this.visible) {
      this.place();
    }
  }

  /** Nothing typed: the keyboard button alone, which a finger drags. */
  alone(): boolean {
    const s = Typing.shown;
    return s.preedit === '' && s.aux === '' && s.code === '' && s.candidates.length === 0 && s.said === '' && s.kept === '' &&
      this.shown.said === '';
  }

  /** A finger down on the lone button, at x, y in vp of the screen. */
  dragStart(x: number, y: number): void {
    this.dragFrom = this.alone() ? [vp2px(x), vp2px(y), this.spot[0], this.spot[1]] : [];
  }

  dragTo(x: number, y: number): void {
    if (this.dragFrom.length === 0 || this.panel === undefined) {
      return;
    }
    const at = this.where.dragged(this.dragFrom[2] + vp2px(x) - this.dragFrom[0], this.dragFrom[3] + vp2px(y) - this.dragFrom[1],
      this.size[0], this.size[1], this.area());
    this.moveTo(at);
  }

  dragEnd(): void {
    if (this.dragFrom.length > 0) {
      this.dragFrom = [];
      const kept = this.where.drop(this.spot[0], this.spot[1], this.area());
      if (kept !== null) {
        Typing.keepButton(kept.x, kept.y);
      }
    }
  }

  // the screen's width, height and the band the window stays in
  private area(): number[] {
    const screen = display.getDefaultDisplaySync();
    return [screen.width, screen.height, 0, screen.height];
  }

  private moveTo(at: WindowSpot): void {
    this.spot = [Math.round(at.x), Math.round(at.y)];
    this.panel?.moveTo(this.spot[0], this.spot[1])
      .catch((e: Object) => hilog.error(DOMAIN, TAG, 'hardware window move: %{public}s', JSON.stringify(e)));
  }

  /** px of the longest candidate with its hint, told by the page: 竖排's width. */
  widest: number = 0;

  /** A held candidate's menu opened or closed: nothing that waits for idle runs under it, as under the touch keyboard's. */
  menuOpened(on: boolean): void {
    this.shown.menu = on;
    Typing.menuOpen = on;
  }

  // the window's size in px for what it shows: a row of the page, or a line a candidate
  private windowSize(width: number, high: number): number[] {
    const hard = Typing.hardSettings();
    const line = candidateHigh(fp2px(hard.fontSize), vp2px(1));
    const top = fp2px(CODE_FONT) * 1.5 + vp2px(PADDING);
    const vertical = hard.vertical(Typing.shown.vertical);
    const lines = (vertical ? Math.max(1, Typing.shown.candidates.length) : 1) * line;
    const shares = windowShares(Math.floor(high * MOST_HIGH) - top, lines, this.shown.menu ? vp2px(MENU_HIGH) : 0);
    const list = shares[0];
    const menu = shares[1];
    const room = width - 2 * vp2px(EDGE);
    const narrow = vp2px(this.shown.menu ? MENU_WIDE : NARROW);
    if (vertical) {
      this.shown.listHigh = list;
      return [Math.min(room, Math.max(narrow, fp2px(hard.fontSize) * 8, this.widest + vp2px(BUTTON + 2 * PADDING))), top + list + menu];
    }
    return [Math.min(room, Math.max(vp2px(WIDE), fp2px(hard.fontSize) * 14)), top + list + menu];
  }

  private async place(): Promise<void> {
    if (this.panel === undefined || this.dragFrom.length > 0) {
      return;
    }
    const area = this.area();
    const alone = this.alone();
    this.where.kept(Typing.settingsNow().buttonX, Typing.settingsNow().buttonY);
    const size = alone ? [vp2px(BUTTON), vp2px(BUTTON)] : this.windowSize(area[0], area[1]);
    const at = alone ? this.where.alone(this.cursor, size[0], size[1], area, vp2px(BESIDE)) :
      this.where.typing(this.cursor, size[0], size[1], area, vp2px(EDGE));
    try {
      const w = Math.round(size[0]);
      const h = Math.round(size[1]);
      const resized = w !== this.size[0] || h !== this.size[1];
      if (resized) {
        const asked = [w, h];
        this.size = asked;
        try {
          await this.panel.resize(w, h);
          this.taken = asked;
        } catch (e) {
          // refused: asked for again the next time
          if (this.size === asked) {
            this.size = this.taken;
          }
          throw e as Error;
        }
      }
      // each key relays it out: where it stays, no window IPC (leave() forgets the size, so it moves back)
      if (resized || Math.round(at.x) !== this.spot[0] || Math.round(at.y) !== this.spot[1]) {
        this.moveTo(at);
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'hardware window place: %{public}s', JSON.stringify(e));
    }
  }
}

export const HARDWARE: Hardware = new Hardware();
