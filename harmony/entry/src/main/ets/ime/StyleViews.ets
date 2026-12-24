// The floating keyboard's strip along its bottom (FloatingHandle: the whole strip drags it, its left button resizes it,
// its right one docks it) and the buttons beside one-handed keys (InputView's: move over, back to the whole width).
import { deviceInfo } from '@kit.BasicServicesKit';
import { display } from '@kit.ArkUI';
import { GripPressDoor, HandPlace } from 'libyoumo_ohos.so';
import { BAR_ICON, BarIcon, CANDIDATES, CandidateState, cornersOf, pressedOver } from './CandidateBar';
import { css, IconData } from './scene/ScenePainter';
import { DOCK_MARK_DP, FLOATING, ONE_HANDED, STRIP_BUTTON_DP, STRIP_DP, STYLE, SYSTEM_LONG_PRESS_MS } from './KeyboardStyle';
import { Typing } from './Typing';

// InputView's SIDE_BUTTON_DP (split_keyboard's least room beside the keys)
const SIDE_BUTTON = 56;
// the grip's size where the theme is not read (WindowLooks' GRIP_WIDTH_DP and GRIP_HEIGHT_DP)
const GRIP_WIDTH = 36;
const GRIP_HEIGHT = 4;
// FloatingController's: the docking zone's mark, a tint of the accent in a stronger line
const MARK_FILL = 0x33;
const MARK_LINE = 0x80;
const MARK_LINE_DP = 1.5;
const MARK_RADIUS_DP = 4;
const MARK_MS = 150;
// FloatingHandle's: the strip's edge against the bar on top; GripPress's aim, wider than the grip; the system's slop
const BAR_EDGE_DP = 6;
const GRIP_TOUCH_DP = 120;
const TOUCH_SLOP_VP = 8;

function rgba(c: number): string {
  return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255})`;
}

function colorOf(colors: Record<string, number>, name: string): string {
  return rgba(colors[name] ?? 0);
}

function withAlpha(c: number, alpha: number): string {
  return rgba(((alpha << 24) | (c & 0xffffff)) >>> 0);
}

function screenX(e: GestureEvent): number {
  return e.fingerList[0]?.globalDisplayX ?? 0;
}

function screenY(e: GestureEvent): number {
  return e.fingerList[0]?.globalDisplayY ?? 0;
}

@ComponentV2
export struct FloatingStrip {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  // docked (始终显示悬浮条): only its grip held floats the keyboard, the finger dragging it on
  private grip: GripPressDoor | undefined = undefined;
  // the screen's density for the touch going on
  private px: number = 0;
  private timer: number = -1;
  private carried: boolean = false;
  private wide: number = 0;

  build() {
    Stack() {
      Row()
        .width(STYLE.look?.gripWidthDp ?? GRIP_WIDTH)
        .height(STYLE.look?.gripHeightDp ?? GRIP_HEIGHT)
        .borderRadius((STYLE.look?.gripHeightDp ?? GRIP_HEIGHT) / 2)
        .backgroundColor(this.gripColor())
        .hitTestBehavior(HitTestMode.None)
      if (STYLE.floating) {
      Row() {
        Stack() {
          BarIcon({ icon: this.icons.get('floating-resize'), color: this.icon(), side: BAR_ICON })
        }
        // as the image is drawn, not the touches: it points the way the keyboard grows
        .scale({ x: STYLE.growsDown ? 1 : -1 })
        .width(STRIP_BUTTON_DP)
        .height('100%')
        .accessibilityText('调整悬浮键盘大小')
        .attributeModifier(new ResizeActions())
        .id('floating-resize')
        .gesture(PanGesture({ distance: 1 })
          .onActionStart((e: GestureEvent) => STYLE.resizeStart(screenX(e), screenY(e)))
          .onActionUpdate((e: GestureEvent) => STYLE.resizeTo(screenX(e), screenY(e)))
          .onActionEnd(() => STYLE.resizeEnd())
          .onActionCancel(() => STYLE.resizeEnd()))
        Blank()
        Stack() {
          BarIcon({ icon: this.icons.get('floating-dock'), color: this.icon(), side: BAR_ICON })
        }
        .width(STRIP_BUTTON_DP)
        .height('100%')
        .accessibilityText('键盘放回底部')
        .id('floating-dock')
        .onClick(() => STYLE.toggle(FLOATING))
      }
      .width('100%')
      .height('100%')
      }
    }
    .width('100%')
    .height(STRIP_DP)
    .padding({ left: `${STYLE.handLeft()}px`, right: `${STYLE.handRight()}px` })
    .accessibilityText(STYLE.floating ? '' : '悬浮键盘')
    .onAreaChange((_old: Area, now: Area) => this.wide = now.width as number)
    .onTouch((e: TouchEvent) => STYLE.floating && !this.carried ? undefined : this.docked(e))
    .backgroundColor(this.fill())
    .id('floating-strip')
    .gesture(PanGesture({ distance: 1 })
      // a drag the docked grip carried is its touch's alone
      .onActionStart((e: GestureEvent) => this.carried || this.atBarEdge(e) ? undefined : STYLE.dragStart(screenX(e), screenY(e)))
      .onActionUpdate((e: GestureEvent) => this.carried ? undefined : STYLE.dragTo(screenX(e), screenY(e)))
      .onActionEnd(() => this.carried ? undefined : STYLE.dragEnd(true))
      .onActionCancel(() => this.carried ? undefined : STYLE.dragEnd(false)))
  }

  // on top, its edge against the bar starts no drag: a swipe on the candidates a bit high moves nothing
  private atBarEdge(e: GestureEvent): boolean {
    return STYLE.handleTop && (e.fingerList[0]?.localY ?? 0) >= STRIP_DP - BAR_EDGE_DP;
  }

  // FloatingHandle's hold: a still press on the grip, timed as a long press, floats it under the finger
  private docked(e: TouchEvent): void {
    const t = e.touches[0] ?? e.changedTouches[0];
    if (t === undefined) {
      return;
    }
    const x = t.displayX;
    const y = t.displayY;
    if (this.carried) {
      if (e.type === TouchType.Move) {
        STYLE.dragTo(x, y);
      } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
        this.carried = false;
        STYLE.dragEnd(e.type === TouchType.Up && e.touches.length <= 1);
      }
      return;
    }
    // asked as a touch starts, not at each move
    if (e.type === TouchType.Down || this.px <= 0) {
      this.px = display.getDefaultDisplaySync().densityPixels;
    }
    const px = this.px;
    const grip = this.grip ?? new GripPressDoor(TOUCH_SLOP_VP * px, GRIP_TOUCH_DP * px);
    this.grip = grip;
    if (e.type === TouchType.Down && e.touches.length === 1) {
      if (grip.down(t.x * px, t.y * px, this.wide * px)) {
        clearTimeout(this.timer);
        this.timer = setTimeout(() => {
          if (grip.fire()) {
            this.carried = true;
            STYLE.detach(x, y, true);
          }
        }, SYSTEM_LONG_PRESS_MS);
      }
    } else if (e.type === TouchType.Move) {
      grip.moved(t.x * px, t.y * px);
    } else {
      grip.end();
      clearTimeout(this.timer);
    }
  }

  aboutToDisappear(): void {
    clearTimeout(this.timer);
  }

  // none: the keyboard's own ground shows
  private fill(): ResourceColor {
    const fill = STYLE.look?.handleFill;
    return fill !== undefined && fill !== null ? rgba(fill) : Color.Transparent;
  }

  private gripColor(): string {
    return STYLE.look !== undefined ? rgba(STYLE.look.gripColor) : colorOf(this.colors, 'altKeyText');
  }

  private icon(): string {
    return STYLE.look !== undefined ? rgba(STYLE.look.iconColor) : colorOf(this.colors, 'altKeyText');
  }
}

// the screen reader's 放大 and 缩小 on the resize button: custom actions are HarmonyOS 6.1's (API 26), so set only there
class ResizeActions implements AttributeModifier<StackAttribute> {
  applyNormalAttribute(instance: StackAttribute): void {
    if (deviceInfo.sdkApiVersion >= 26) {
      instance.accessibilityCustomActions([
        { name: '放大', onAction: () => STYLE.resizeStep(true) },
        { name: '缩小', onAction: () => STYLE.resizeStep(false) }
      ]);
    }
  }
}

/** Across the screen's bottom under the floating keyboard while a drag let go would dock it (as Gboard's). */
@ComponentV2
export struct DockMark {
  @Param accent: number = 0;
  @Param above: number = 0;

  build() {
    Column()
      .width(`${display.getDefaultDisplaySync().width}px`)
      .height(DOCK_MARK_DP)
      .borderRadius(MARK_RADIUS_DP)
      .backgroundColor(withAlpha(this.accent, MARK_FILL))
      .border({ width: MARK_LINE_DP, color: withAlpha(this.accent, MARK_LINE), radius: MARK_RADIUS_DP })
      .position({ x: `${-STYLE.left}px`, y: `${this.above + STYLE.frameHeight}px` })
      .hitTestBehavior(HitTestMode.None)
      // it opens up from the bottom and folds back down
      .transition(TransitionEffect.scale({ y: 0, centerY: '100%' }).combine(TransitionEffect.OPACITY)
        .animation({ duration: Typing.settingsNow().fx.lasts(MARK_MS), curve: Curve.FastOutSlowIn }))
      .id('floating-dock-mark')
  }
}

/** Beside the one-handed keyboard, in the room it leaves: ← or → moves them over, ⤢ gives back the whole width. */
@ComponentV2
export struct OneHandedSide {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Local bar: CandidateState = CANDIDATES;
  @Local down: string = '';

  private ground(id: string): string {
    const fill = this.bar.shell?.sideFill ?? 0;
    return css(this.down === id ? pressedOver(this.bar.shell?.sidePressed, fill) : fill);
  }

  private icon(): string {
    return this.bar.shell?.sideIcon === undefined ? colorOf(this.colors, 'altKeyText') : css(this.bar.shell.sideIcon);
  }

  private touched(id: string, e: TouchEvent): void {
    if (e.type !== TouchType.Move) {
      this.down = e.type === TouchType.Down ? id : '';
    }
  }

  private place(): HandPlace | undefined {
    return STYLE.handPlace();
  }

  // a finger off ⤢ draws the buttons once more in the frame that ends one-handed: no place then
  build() {
    Stack() {
      if (this.place() !== undefined) {
        Column({ space: 8 }) {
          Text(this.place()?.left ? '→' : '←')
            .fontSize(24)
            .fontColor(this.icon())
            .textAlign(TextAlign.Center)
            .width(SIDE_BUTTON)
            .height(SIDE_BUTTON)
            .accessibilityText(this.place()?.left ? '移到右边' : '移到左边')
            .borderRadius(cornersOf(this.bar.shell?.sideRadius, SIDE_BUTTON / 2))
            .backgroundColor(this.ground('one-handed-move'))
            .onTouch((e: TouchEvent) => this.touched('one-handed-move', e))
            .id('one-handed-move')
            .onClick(() => STYLE.moveOver())
          Stack() {
            BarIcon({ icon: this.icons.get('one-handed-exit'), color: this.icon(), side: BAR_ICON })
          }
          .width(SIDE_BUTTON)
          .height(SIDE_BUTTON)
          .borderRadius(cornersOf(this.bar.shell?.sideRadius, SIDE_BUTTON / 2))
          .backgroundColor(this.ground('one-handed-exit'))
          .onTouch((e: TouchEvent) => this.touched('one-handed-exit', e))
          .accessibilityText('退出单手模式')
          .id('one-handed-exit')
          .onClick(() => STYLE.toggle(ONE_HANDED))
        }
        .justifyContent(FlexAlign.Center)
        .width(`${STYLE.wide - (this.place()?.width ?? 0)}vp`)
        .height('100%')
        .position({ x: this.place()?.left ? `${this.place()?.width ?? 0}vp` : 0, y: 0 })
      }
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.Transparent)
    .onAreaChange((_old: Area, now: Area) => STYLE.wide = now.width as number)
  }
}
