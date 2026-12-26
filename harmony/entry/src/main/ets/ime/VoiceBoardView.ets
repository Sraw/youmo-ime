// 悬浮语音键盘's two rows, as Android's VoiceBoardView: the slots, the bar that drags it, 换回平常的键盘 and 收起键盘; the
// 说话 key and the ordinary space, ⌫ and Return, drawn as the theme's keys. It decides nothing (VoiceBoard.ets).
import { deviceInfo } from '@kit.BasicServicesKit';
import { LengthMetricsUnit } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { KeyTouches, keyStyle, SceneLayout, TouchAct, TouchPoint, voiceBoardIcon } from 'libyoumo_ohos.so';
import { commandName } from '../common/CommandNames';
import { BarIcon } from './CandidateBar';
import { Env, KeyboardActs } from './KeyboardActs';
import { KeyFeedback, pressFeel } from './KeyFeedback';
import { nowTyped } from './KeyResolvings';
import { returnFace } from './KeyRules';
import { KeyboardStyle, STYLE } from './KeyboardStyle';
import { Shown, Typing } from './Typing';
import { BACKSPACE, ENTER, HIDE, KEYBOARD, SPACE, VOICE_BOARD, VoiceBoard } from './VoiceBoard';
import { VOICE_SHOWN, VoiceShown } from './Voice';
import { Clock, KeyFingers } from './Touches';
import { KeyNode, Scene } from './scene/SceneBytes';
import { css, IconData, NoAssets, PaintAssets, ScenePainter } from './scene/ScenePainter';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const PAD = 6;
const TOP_SHARE = 42;
const KEYS_SHARE = 50;
const CELL = 43;
const BAR = 58;
const TALK = 252;
const ROW = 292;
const BEFORE_BAR = 3;
const ICON = 22;
const MARK = 22;
const WORD = 15;
const LONG_WORD = 11;
const WORD_MAX = 4;
const LINE = 16;
const TWO_LINES = 14;
const HINT = 11;
const RED = '#CF222E';
const WHITE = '#FFFFFF';
const ENDING = 0.7;
const GRIP_WIDTH = 36;
const GRIP_HEIGHT = 4;

function layoutOf(id: string, columns: number, keys: string): string {
  return `<keyboard xmlns="https://youmo-ime/layout/1" id="${id}" name="悬浮语音键盘" family="symbols" columns="${columns}" ` +
    `preview="off" popups="off"><row>${keys}</row></keyboard>`;
}

// in fours of vp: a layout has at most 100 columns
export const ROW_KEYS = layoutOf('voice-board-row', ROW / 4,
  '<key id="space" role="space" kind="space" face="special" width="26" label="空格" text-size="15" a11y="a11y_key_space" sound="space" send="sym:space" swipe-axis="both"/>' +
  '<key id="backspace" role="backspace" kind="function" width="23.5" icon="backspace" a11y="a11y_key_backspace" sound="delete" send="sym:BackSpace" repeat="true" swipe-axis="both"/>' +
  '<key id="enter" role="enter" kind="enter" face="special" width="23.5" icon="{return-icon}" a11y="{return}" sound="return" send="sym:Return"/>');
const KEYS_OF: Map<string, number> = new Map([['space', SPACE], ['backspace', BACKSPACE], ['enter', ENTER]]);

export function talkKey(kind: string): string {
  return layoutOf(`voice-board-${kind}`, 1, `<key id="talk" kind="${kind}" width="1" label=" " send="sym:space"/>`);
}

class DragActions implements AttributeModifier<StackAttribute> {
  applyNormalAttribute(instance: StackAttribute): void {
    if (deviceInfo.sdkApiVersion >= 26) {
      const step = (name: string, dx: number, dy: number): AccessibilityCustomAction =>
        ({ name: name, onAction: () => VOICE_BOARD.step(dx, dy) });
      instance.accessibilityCustomActions([step('往上挪', 0, -1), step('往下挪', 0, 1), step('往左挪', -1, 0), step('往右挪', 1, 0),
        step('放回默认位置', 0, 0)]);
    }
  }
}

@ComponentV2
export struct VoiceBoardView {
  @Param @Require acts: KeyboardActs;
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Param assets: PaintAssets = new NoAssets();
  // counts the themes drawn
  @Param themes: string = '';
  @Local board: VoiceBoard = VOICE_BOARD;
  @Local shown: Shown = Typing.shown;
  @Local voice: VoiceShown = VOICE_SHOWN;
  @Local style: KeyboardStyle = STYLE;
  @Local down: number = -1;
  private readonly rowCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private readonly talkCtx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private readonly rowLayout: SceneLayout = new SceneLayout(ROW_KEYS, {});
  private readonly talkLayouts: SceneLayout[] = [new SceneLayout(talkKey('letter'), {}), new SceneLayout(talkKey('enter'), {})];
  private row: Scene | undefined = undefined;
  // as it is, and accented while it hears
  private talks: (Scene | undefined)[] = [];
  private fingers: KeyFingers<KeyNode> | undefined = undefined;
  private pressed: KeyNode | undefined = undefined;
  // vp
  private rowAt: number[] = [0, 0];
  private talkAt: number[] = [0, 0];
  private finger: number = -1;
  private downY: number = 0;

  aboutToAppear(): void {
    this.board.page = {
      command: (name: string) => this.acts.command(name),
      types: (text: string, variables: boolean) => Typing.text(variables ? nowTyped(text, text) : text),
      row: (key: number) => {
        const k = this.row?.keys.find((r: KeyNode) => KEYS_OF.get(r.id) === key);
        if (k !== undefined) {
          this.acts.act(k, k.actions.get('send') ?? '');
        }
      }
    };
    try {
      this.fingers = new KeyFingers<KeyNode>(new KeyTouches(this.density()), Clock.current, {
        live: () => this.acts.live(),
        act: (key: KeyNode, act: TouchAct) => this.rowAct(key, act),
        board: () => {},
        field: () => this.acts.fieldNow(),
        failed: (e: Object) => hilog.error(DOMAIN, TAG, 'touch: %{private}s', (e as Error).message),
        done: () => this.drawRow()
      });
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'touch: %{public}s', (e as Error).message);
    }
  }

  // the system took the keyboard, or the ordinary one is back, under a finger
  aboutToDisappear(): void {
    this.fingers?.cancel();
    if (this.finger >= 0) {
      this.finger = -1;
      this.board.told('letGo');
    }
    if (this.pressed !== undefined) {
      this.pressed = undefined;
      this.acts.sideDown.clear();
      this.acts.tellTouched();
    }
  }

  private density(): number {
    return this.getUIContext().vp2px(1);
  }

  private envOf(w: number, h: number): Env {
    const env = new Env(w, h, this.density(), this.shown.dark, 'none', '', false, undefined);
    const face = returnFace(this.shown.action, false);
    env.texts.returnIcon = face.icon;
    env.texts.returnLabel = face.label;
    const size = Typing.keySettings().size;
    const own = keyStyle(size.keyBorder, size.keyHSpacing, size.keyVSpacing, size.keyRadius);
    env.keyStyle = own === null ? undefined : JSON.parse(own) as Object;
    return env;
  }

  @Monitor('themes', 'shown.action', 'shown.fieldStarts')
  rebuild(): void {
    this.buildRow();
    this.buildTalk();
  }

  private px(at: number[]): number[] {
    return at.map((v: number) => Math.round(this.getUIContext().vp2px(v)));
  }

  private buildRow(): void {
    const at = this.px(this.rowAt);
    if (at[0] <= 0 || at[1] <= 0) {
      return;
    }
    this.row = this.acts.areaScene('voice-board-row', this.rowLayout, () => this.envOf(at[0], at[1]));
    const keys = this.row?.keys ?? [];
    this.fingers?.keys(keys, keys.map((k: KeyNode) => this.acts.touchKey(k, k.id === 'enter' ? '' : k.id, undefined)));
    this.drawRow();
  }

  private buildTalk(): void {
    const at = this.px(this.talkAt);
    if (at[0] <= 0 || at[1] <= 0) {
      return;
    }
    this.talks = this.talkLayouts.map((l: SceneLayout) => this.acts.areaScene('voice-board-talk', l, () => this.envOf(at[0], at[1])));
    this.drawTalk();
  }

  private painter(ctx: CanvasRenderingContext2D, at: number[]): ScenePainter {
    const painter = new ScenePainter(ctx, this.icons, this.density());
    painter.assets = this.assets;
    painter.width = at[0];
    painter.height = at[1];
    ctx.clearRect(0, 0, at[0], at[1]);
    return painter;
  }

  private drawRow(): void {
    const painter = this.painter(this.rowCtx, this.px(this.rowAt));
    this.row?.keys.forEach((k: KeyNode) => painter.drawAll(k.ops(k === this.pressed)));
  }

  @Monitor('board.state')
  drawTalk(): void {
    const painter = this.painter(this.talkCtx, this.px(this.talkAt));
    const idle = this.board.state === 'idle';
    this.talks[idle ? 0 : 1]?.keys.forEach((k: KeyNode) => {
      painter.drawAll(k.ops(this.finger >= 0));
      if (this.board.state === 'cancel') {
        const b = k.shape.bounds;
        const r = k.shape.radii?.[0] ?? 0;
        this.talkCtx.beginPath();
        this.talkCtx.fillStyle = RED;
        this.talkCtx.roundRect(b.left, b.top, b.right - b.left, b.bottom - b.top, r);
        this.talkCtx.fill();
      }
    });
  }

  private rowAct(key: KeyNode, act: TouchAct): void {
    const n = KEYS_OF.get(key.id) ?? SPACE;
    // while a talk goes on any of them is first the end of it
    const idle = this.board.state === 'idle';
    switch (act.kind) {
      case 'pressed':
        this.pressed = act.n === 1 ? key : undefined;
        this.acts.pressedOn(this.acts.sideDown, act);
        break;
      case 'feel':
        KeyFeedback.press(key.sound, key.kind, key.ownSound);
        break;
      case 'click':
        this.board.key(n);
        break;
      case 'cursor':
      case 'lines':
        if (idle) {
          this.acts.inTurn('other', () => Typing.moveCursor(act.kind === 'lines', act.n));
        }
        break;
      default:
        if (idle) {
          this.acts.selectAct(act);
        }
    }
  }

  private rowTouched(e: TouchEvent): void {
    const px = (v: number): number => this.getUIContext().vp2px(v);
    const time = e.timestamp / 1e6;
    if (e.type === TouchType.Down) {
      const all = e.touches.map((t: TouchObject) => t.id);
      e.changedTouches.forEach((t: TouchObject) => this.fingers?.down({ id: t.id, x: px(t.x), y: px(t.y) }, time, all));
    } else if (e.type === TouchType.Move) {
      this.fingers?.moved(e.touches.map((t: TouchObject) => ({ id: t.id, x: px(t.x), y: px(t.y) } as TouchPoint)), [], time);
    } else if (e.type === TouchType.Up) {
      e.changedTouches.forEach((t: TouchObject) => this.fingers?.up({ id: t.id, x: px(t.x), y: px(t.y) }, time));
    } else {
      this.fingers?.cancel();
    }
  }

  private talkTouched(e: TouchEvent): void {
    const mine = e.changedTouches.find((t: TouchObject) => t.id === this.finger);
    if (e.type === TouchType.Down && this.finger < 0 && e.changedTouches.length > 0) {
      this.finger = e.changedTouches[0].id;
      this.downY = e.changedTouches[0].displayY;
      this.board.told('down');
    } else if (e.type === TouchType.Move && mine !== undefined) {
      this.board.told('moved', mine.displayY - this.downY);
      return;
    } else if (this.finger >= 0 && (e.type === TouchType.Cancel || e.type === TouchType.Up && mine !== undefined)) {
      this.finger = -1;
      this.board.told(e.type === TouchType.Up ? 'up' : 'letGo');
    }
    this.drawTalk();
  }

  private color(name: string): string {
    return css(this.colors[name] ?? 0);
  }

  private talkColor(): string {
    return this.board.state === 'cancel' ? WHITE : this.color(this.board.state === 'idle' ? 'keyText' : 'accentKeyText');
  }

  private slotSaid(slot: string): string {
    const what = slot.substring(1);
    return !slot.startsWith('c') ? what : commandName(what) === what ? '这个版本不认识' : commandName(what);
  }

  private word(slot: string): string {
    const all = Array.from(slot.substring(1));
    return all.length > WORD_MAX ? `${all.slice(0, WORD_MAX - 1).join('')}…` : all.join('');
  }

  private wordSize(slot: string): number {
    const n = Array.from(slot.substring(1)).length;
    return n === 1 ? MARK : n === 2 ? WORD : LONG_WORD;
  }

  @Builder
  cell(key: number, icon: string, said: string, slot: string = '') {
    Stack() {
      if (icon.length > 0 && this.icons.has(icon)) {
        BarIcon({ icon: this.icons.get(icon), color: this.color('keyText'), side: ICON })
      } else {
        Text(slot.startsWith('c') ? '?' : this.word(slot)).fontSize(`${this.wordSize(slot)}vp`).fontColor(this.color('keyText')).maxLines(1)
      }
    }
    .width('100%')
    .height('100%')
    .borderRadius(PAD)
    .backgroundColor(this.down === key ? this.color('keyPressHighlight') : Color.Transparent)
    .accessibilityGroup(true)
    .accessibilityText(said)
    .id(`voice-board-${key}`)
    .onTouch((e: TouchEvent) => {
      pressFeel(e);
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down ? key : -1;
      }
    })
    .onClick(() => this.board.key(key))
  }

  @Builder
  slotCell(at: number) {
    this.cell(at, (this.board.slots[at] ?? '').startsWith('c') ? voiceBoardIcon(this.board.slots[at].substring(1)) : '',
      this.slotSaid(this.board.slots[at] ?? ''), this.board.slots[at] ?? '')
  }

  @Builder
  talkWords() {
    Row({ space: PAD }) {
      if (this.board.hears()) {
        Row({ space: 2 }) {
          ForEach([0.5, 1, 0.7], (k: number, i: number) => {
            Column().width(4).height(4 + 18 * k * Math.min(1, this.voice.level)).borderRadius(2).backgroundColor(this.talkColor())
          }, (k: number, i: number) => `${i}`)
        }
        .height(ICON)
      } else if (this.board.state !== 'cancel') {
        BarIcon({ icon: this.icons.get('voice'), color: this.talkColor(), side: ICON })
      }
      Column() {
        // its end is what was just said
        ForEach(this.board.lines(), (line: string, i: number) => {
          Text(line).fontSize(`${i > 0 ? HINT : this.board.lines().length > 1 ? TWO_LINES : LINE}vp`).fontColor(this.talkColor()).maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis }).ellipsisMode(EllipsisMode.START)
        }, (line: string, i: number) => `${i}:${this.board.lines().length}:${line}`)
      }
      .alignItems(HorizontalAlign.Start)
      .flexShrink(1)
    }
    .padding({ left: PAD * 2, right: PAD * 2 })
    .hitTestBehavior(HitTestMode.None)
  }

  build() {
    Column() {
      Row() {
        ForEach([0, 1, 2], (at: number) => {
          Stack() {
            this.slotCell(at)
          }.layoutWeight(CELL).height('100%')
        }, (at: number) => `${at}`)
        Stack() {
          Row()
            .width(this.style.look?.gripWidthDp ?? GRIP_WIDTH)
            .height(this.style.look?.gripHeightDp ?? GRIP_HEIGHT)
            .borderRadius((this.style.look?.gripHeightDp ?? GRIP_HEIGHT) / 2)
            .backgroundColor(this.style.look !== undefined ? css(this.style.look.gripColor) : this.color('altKeyText'))
            .hitTestBehavior(HitTestMode.None)
        }
        .layoutWeight(BAR)
        .height('100%')
        .accessibilityText('拖动键盘')
        .attributeModifier(new DragActions())
        .id('voice-board-bar')
        .gesture(PanGesture({ distance: 1 })
          .onActionStart((e: GestureEvent) => {
            if (!this.board.held()) {
              STYLE.dragStart(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0);
            }
          })
          .onActionUpdate((e: GestureEvent) => STYLE.dragTo(e.fingerList[0]?.globalDisplayX ?? 0, e.fingerList[0]?.globalDisplayY ?? 0))
          .onActionEnd(() => STYLE.dragEnd(true))
          .onActionCancel(() => STYLE.dragEnd(false)))
        Stack() {
          this.slotCell(BEFORE_BAR)
        }.layoutWeight(CELL).height('100%')
        Stack() {
          this.cell(KEYBOARD, 'choose-keyboard', '换回平常的键盘')
        }.layoutWeight(CELL).height('100%')
        Stack() {
          this.cell(HIDE, 'hide-keyboard', '收起键盘')
        }.layoutWeight(CELL).height('100%')
      }
      .width('100%')
      .layoutWeight(TOP_SHARE)
      Row() {
        Stack() {
          Canvas(this.talkCtx)
            .width('100%')
            .height('100%')
            .onReady(() => this.buildTalk())
            .onAreaChange((_old: Area, now: Area) => {
              this.talkAt = [now.width as number, now.height as number];
              this.buildTalk();
            })
          this.talkWords()
        }
        .layoutWeight(TALK)
        .height('100%')
        .opacity(this.board.state === 'ending' ? ENDING : 1)
        .accessibilityGroup(true)
        .accessibilityText(this.board.state === 'idle' ? '说话，双击开始' : this.board.state === 'tapped' ? '正在听，双击结束' : this.board.lines()[0])
        .id('voice-board-talk')
        .onTouch((e: TouchEvent) => this.talkTouched(e))
        Canvas(this.rowCtx)
          .layoutWeight(ROW)
          .height('100%')
          .onReady(() => this.buildRow())
          .onAreaChange((_old: Area, now: Area) => {
            this.rowAt = [now.width as number, now.height as number];
            this.buildRow();
          })
          .onTouch((e: TouchEvent) => this.rowTouched(e))
          .id('voice-board-row')
      }
      .width('100%')
      .layoutWeight(KEYS_SHARE)
    }
    .width('100%')
    .height('100%')
    .padding(PAD)
    .backgroundColor(this.color('keyboard'))
    .id('voice-board')
  }
}
