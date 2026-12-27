// 文本编辑 over the keys, as Android's TextEditingWindow: arrows that select while 选择 is on or text is selected, the field's
// start and end, 全选, 剪切, 复制, 粘贴 and ⌫.
import { inputMethodEngine } from '@kit.IMEKit';
import { BAR_ICON, BarIcon, barIconVp, CANDIDATES, CandidateState, cornersOf, ToolGround } from './CandidateBar';
import { TitleRow } from './OverApp';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { css, IconData } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';
import { KeyFeedback, pressFeel } from './KeyFeedback';
import { Clock } from './Touches';

// a held arrow or ⌫ goes on as a held key does
export const REPEAT_AFTER_MS = 400;
export const REPEAT_MS = 50;

@ObservedV2
export class EditingState {
  @Trace open: boolean = false;
  // 选择 turned on with nothing selected yet
  @Trace selecting: boolean = false;
  // a tap redraws whether text is selected
  @Trace turns: number = 0;
  // an arrow's or ⌫'s finger acts as it lands
  private touched: boolean = false;

  show(): void {
    this.selecting = false;
    this.open = true;
  }

  close(): void {
    this.open = false;
    this.selecting = false;
  }

  /** The bar's 剪贴板: its panel in this one's place. */
  toClipboard(): void {
    this.close();
    Typing.inTurn('other', () => Typing.openClipboard());
  }

  /** A finger on an arrow or ⌫ ([down]), or gone from it: after the click this touch makes, if any. */
  touch(down: boolean): void {
    if (down) {
      this.touched = true;
    } else {
      Clock.later(() => {
        this.touched = false;
      }, 0);
    }
  }

  /** [key] clicked: an arrow or ⌫ whose finger acted already does nothing more; a screen reader's double tap has no touch. */
  click(key: string): void {
    if (!REPEATS.includes(key) || !this.touched) {
      act(key);
    }
  }
}

export const EDITING: EditingState = new EditingState();

const ARROWS: Map<string, number> = new Map([
  ['left', inputMethodEngine.CURSOR_LEFT], ['up', inputMethodEngine.CURSOR_UP], ['right', inputMethodEngine.CURSOR_RIGHT],
  ['down', inputMethodEngine.CURSOR_DOWN]
]);
const LABELS: Map<string, string> = new Map([
  ['left', '←'], ['up', '↑'], ['right', '→'], ['down', '↓'], ['home', '⇤'], ['end', '⇥'], ['select', '选择'], ['select_all', '全选'],
  ['cut', '剪切'], ['copy', '复制'], ['paste', '粘贴'], ['backspace', '⌫']
]);
const SAID: Map<string, string> = new Map([
  ['left', '向左移动光标'], ['up', '向上移动光标'], ['right', '向右移动光标'], ['down', '向下移动光标'], ['home', '把光标移动到开头'],
  ['end', '把光标移动到结尾'], ['backspace', '删除']
]);
const REPEATS: string[] = ['left', 'up', 'right', 'down', 'backspace'];

function act(key: string): void {
  Typing.behindHeld(() => edit(key));
}

function edit(key: string): void {
  const s = EDITING;
  const selected = Typing.selecting();
  const arrow = ARROWS.get(key);
  if (arrow !== undefined) {
    Typing.editArrow(arrow, selected || s.selecting);
  } else if (key === 'home' || key === 'end') {
    Typing.command(selected || s.selecting ? (key === 'home' ? 'select_to_start' : 'select_to_end') :
      (key === 'home' ? 'field_start' : 'field_end'));
  } else if (key === 'select' && Typing.inTerminal()) {
    Typing.command('select_all');
  } else if (key === 'select') {
    if (selected) {
      s.selecting = false;
      Typing.collapseSelection();
    } else {
      s.selecting = !s.selecting;
    }
  } else if (key === 'select_all') {
    s.selecting = !Typing.inTerminal();
    Typing.command('select_all');
  } else if (key === 'cut' || key === 'copy') {
    // the selection alone: with none, the clipboard kept
    if (Typing.inTerminal()) {
      Typing.takeOut(key === 'cut');
      return;
    }
    if (!selected) {
      Typing.tell(key === 'cut' ? '没有内容可以剪切' : '没有内容可以复制');
      return;
    }
    s.selecting = false;
    Typing.takeOut(key === 'cut', false);
    if (!Typing.inPassword()) {
      Typing.tell(key === 'cut' ? '已剪切' : '已复制');
    }
  } else if (key === 'paste') {
    s.selecting = false;
    Typing.command('paste');
  } else if (key === 'backspace') {
    s.selecting = false;
    Typing.inTurn('backspace', () => Typing.key('backspace'));
  }
  s.turns++;
}

/** Over the panel in the bar's place: the way back, its name and the clipboard, as Android's title bar. */
@ComponentV2
export struct EditTitle {
  @Param colors: Record<string, number> = {};
  @Param clipboard: IconData | undefined = undefined;
  @Local bar: CandidateState = CANDIDATES;
  @Local room: PanelRoom = PANEL_ROOM;
  @Local down: boolean = false;

  private cell(): number {
    return Math.max(this.room.bar / this.room.density, 40);
  }

  build() {
    Row() {
      Row() {
        TitleRow({ title: '文本编辑', colors: this.colors, back: () => EDITING.close() })
      }
      .layoutWeight(1)
      .height('100%')
      Stack() {
        ToolGround({ on: false, down: this.down, wide: this.cell() })
        BarIcon({ icon: this.clipboard, color: css(this.bar.look?.icon ?? 0), side: barIconVp(this.bar.look, 'clipboard', this.cell() * this.room.density) })
      }
      .width(this.cell())
      .height('100%')
      .accessibilityGroup(true)
      .accessibilityText('剪贴板')
      .onTouch((e: TouchEvent) => {
        pressFeel(e);
        if (e.type !== TouchType.Move) {
          this.down = e.type === TouchType.Down;
        }
      })
      .onClick(() => EDITING.toClipboard())
      .id('edit-clipboard')
    }
    .width('100%')
    .height('100%')
  }
}

@ComponentV2
export struct TextEditPanel {
  @Param colors: Record<string, number> = {};
  // the theme's own ⌫, the others being signs of direction and words
  @Param icon: IconData | undefined = undefined;
  @Local bar: CandidateState = CANDIDATES;
  @Local s: EditingState = EDITING;
  @Local shown: Shown = Typing.shown;
  private held: number = -1;

  // a keyboard shown again shows its keys, as Android's windows are detached as it hides
  @Monitor('shown.showing')
  hidden(): void {
    if (!this.shown.showing) {
      EDITING.close();
    }
  }

  private color(name: string): string {
    return css(this.colors[name] ?? 0xFF808080);
  }

  private lit(key: string, _turns: number): boolean {
    return key === 'select' && (this.s.selecting || Typing.selecting());
  }

  private stop(): void {
    if (this.held === -1) {
      return;
    }
    clearTimeout(this.held);
    clearInterval(this.held);
    this.held = -1;
    Typing.touched(false);
  }

  @Builder
  own(key: string, alt: boolean) {
    if (key === 'backspace' && this.icon !== undefined) {
      BarIcon({ icon: this.icon, color: this.color(alt ? 'altKeyText' : 'keyText'), side: BAR_ICON }).hitTestBehavior(HitTestMode.None)
    }
  }

  @Builder
  button(key: string, alt: boolean) {
    Text(key === 'backspace' && this.icon !== undefined ? '' : LABELS.get(key))
      .fontSize(key.length > 5 || ['cut', 'copy', 'paste', 'select'].includes(key) ? 16 : 22)
      .fontColor(this.lit(key, this.s.turns) ? this.color('genericActiveForeground') : this.color(alt ? 'altKeyText' : 'keyText'))
      .textAlign(TextAlign.Center)
      .width('100%')
      .height('100%')
      .borderRadius(cornersOf(this.bar.shell?.editingRadius, 6))
      .backgroundColor(this.lit(key, this.s.turns) ? this.color('genericActiveBackground') :
        this.bar.shell?.editingFill !== undefined ? css(this.bar.shell.editingFill) : this.color(alt ? 'altKey' : 'key'))
      .overlay(this.own(key, alt), { align: Alignment.Center })
      .accessibilityText(`${SAID.get(key) ?? LABELS.get(key) ?? ''}${this.lit(key, this.s.turns) ? '，已开' : ''}`)
      .id(`edit-${key}`)
      .onTouch((e: TouchEvent) => {
        if (e.type === TouchType.Down) {
          KeyFeedback.press(key === 'backspace' ? 'delete' : '');
        }
        if (!REPEATS.includes(key)) {
          return;
        }
        if (e.type === TouchType.Down) {
          this.stop();
          this.s.touch(true);
          // a held ⌫ looks for a sum once, as it lifts
          Typing.touched(true);
          act(key);
          this.held = setTimeout(() => {
            this.held = setInterval(() => act(key), REPEAT_MS);
          }, REPEAT_AFTER_MS);
        } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
          this.stop();
          this.s.touch(false);
        }
      })
      .onClick(() => this.s.click(key))
  }

  build() {
    Row({ space: 4 }) {
      Column({ space: 4 }) {
        Row({ space: 4 }) {
          Column() {
            this.button('left', false)
          }.layoutWeight(1).height('100%')
          Column({ space: 4 }) {
            Column() {
              this.button('up', false)
            }.layoutWeight(1).width('100%')
            Column() {
              this.button('select', false)
            }.layoutWeight(1).width('100%')
            Column() {
              this.button('down', false)
            }.layoutWeight(1).width('100%')
          }.layoutWeight(1).height('100%')
          Column() {
            this.button('right', false)
          }.layoutWeight(1).height('100%')
        }.layoutWeight(3).width('100%')
        Row({ space: 4 }) {
          Column() {
            this.button('home', false)
          }.layoutWeight(1).height('100%')
          Column() {
            this.button('end', false)
          }.layoutWeight(2).height('100%')
        }.layoutWeight(1).width('100%')
      }.layoutWeight(3).height('100%')
      Column({ space: 4 }) {
        ForEach(['select_all', 'cut', 'copy', 'paste', 'backspace'], (key: string) => {
          Column() {
            this.button(key, true)
          }.layoutWeight(1).width('100%')
        }, (key: string) => key)
      }.layoutWeight(1).height('100%')
    }
    .width('100%')
    .height('100%')
    .padding(4)
    .backgroundColor(this.color('keyboard'))
    .onDisAppear(() => this.stop())
    .id('edit-panel')
  }
}
