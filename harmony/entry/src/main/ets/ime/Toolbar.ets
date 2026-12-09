// The bar with nothing typed: Android's IdleUi, the menu key first, the toolbar's buttons while it is open, those the user
// keeps at the right always; and ⋯'s panel over the keys. Which, where and how wide is the board crate's.
import { barIcon, BarButton, BarFold, BarItem, BarSlots, menuIcon, SceneBarLook, toolbarItems, toolbarSlots } from 'libyoumo_ohos.so';
import { BAR_NAMES, BAR_WORKS } from '../common/BarButtons';
import { SETTINGS_PAGE, THEMES_PAGE } from '../common/InputMethods';
import { BarIcon, CANDIDATES, CandidateState } from './CandidateBar';
import { KEYBOARD_PICKER, keyboardsOffered } from './KeyboardPicker';
import { IconData, css } from './scene/ScenePainter';
import { Shown, Typing } from './Typing';

// KawaiiBarComponent.MIN_TOUCH_DP
const BUTTON = 40;
const MORE = 'more';

function colorOf(colors: Record<string, number>, name: string): string {
  const c = colors[name] ?? 0;
  return `rgba(${(c >> 16) & 0xff},${(c >> 8) & 0xff},${c & 0xff},${((c >>> 24) & 0xff) / 255})`;
}

@ObservedV2
export class ToolbarState {
  // ⋯'s panel is open over the keys
  @Trace more: boolean = false;
  @Trace turns: number = 0;
  readonly fold: BarFold = new BarFold();
  overflow: BarButton[] = [];
}

export const TOOLBAR: ToolbarState = new ToolbarState();

// ToolButton.UNAVAILABLE_ALPHA
const UNAVAILABLE = 0.38;

// a button lit while what it turns on is on, and faint where it does nothing
function lit(key: string, shown: Shown, colors: Record<string, number>, look?: SceneBarLook): string {
  return key === 'handwriting' && shown.handwriting && shown.handwritingHere ? colorOf(colors, 'accentKey') :
    look !== undefined ? css(look.icon) : colorOf(colors, 'altKeyText');
}

function faint(key: string, shown: Shown): number {
  return key === 'handwriting' && !shown.handwritingHere ? UNAVAILABLE : 1;
}

// ⋯ has these in its own places, never as the bar's overflow (PanelActions.OWN)
const OWN: string[] = ['trad_simp', 'keyboard'];

// 简繁 by its state, as Android's ToolbarButtonLooks.said
function said(key: string, shown: Shown): string | undefined {
  if (key === 'trad_simp') {
    return shown.tradSimp === 1 ? '繁体' : '简体';
  }
  const name = BAR_NAMES.get(key);
  return key !== 'handwriting' ? name : !shown.handwritingHere ? `${name}，这里用不了` : shown.handwriting ? `${name}，已开` : name;
}

// a button's picture in its state
function iconOf(b: BarButton, shown: Shown): string {
  return b.key === 'trad_simp' ? barIcon(b.key, shown.tradSimp === 1) : b.icon;
}

// the buttons that do something here now
function works(shown: Shown): string[] {
  return BAR_WORKS.filter((k: string) => !(k === 'quick_input' && shown.plain) && !(k === 'trad_simp' && shown.tradSimp < 0) &&
    !(k === 'keyboard' && !keyboardsOffered(shown.im, shown.plain)));
}

function act(key: string, openPanel: (send: string) => void): void {
  // ⋯ stays open over a toggle of the engine's, as Android's status area
  if (key === 'trad_simp') {
    Typing.inTurn('other', () => Typing.flipTradSimp());
    return;
  }
  TOOLBAR.more = false;
  if (key === 'keyboard') {
    KEYBOARD_PICKER.open();
  } else if (key === 'emoji') {
    openPanel('Emoji');
  } else if (key === 'clipboard') {
    Typing.inTurn('other', () => Typing.openClipboard());
  } else if (key === 'quick_input') {
    Typing.inTurn('other', () => Typing.quickPhrase());
  } else if (key === 'handwriting') {
    Typing.flipHandwriting();
  } else if (key === 'hide') {
    Typing.hideKeyboard();
  } else if (key === 'theme') {
    Typing.openApp(THEMES_PAGE);
  } else if (key === 'input_method_settings') {
    Typing.openMethods();
  } else if (key === 'settings') {
    Typing.openApp(SETTINGS_PAGE);
  }
}

@ComponentV2
export struct Toolbar {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Param openPanel: (board: string) => void = () => {};
  @Local shown: Shown = Typing.shown;
  @Local state: ToolbarState = TOOLBAR;
  @Local bar: CandidateState = CANDIDATES;
  @Local wide: number = 0;

  private slots(_turns: number): BarSlots {
    const s = toolbarSlots(Typing.toolbar(), works(this.shown), Math.round(this.wide), BUTTON);
    this.state.overflow = s.overflow;
    return s;
  }

  // the buttons left to right, '' for the room between the open toolbar and those at the right
  private row(): BarButton[] {
    const s = this.slots(this.state.turns);
    const open = this.state.fold.open(s.moreOnly);
    const menu: BarButton = { key: s.moreOnly ? MORE : 'menu', icon: s.moreOnly ? MORE : menuIcon(open) };
    const gap: BarButton = { key: '', icon: '' };
    const shown = (b: BarButton): BarButton => ({ key: b.key, icon: iconOf(b, this.shown) });
    // ⋯ alone is the menu key itself
    return [menu].concat(open && !s.moreOnly ? s.toolbar.map(shown) : [], [gap], s.pinned.map(shown));
  }

  private tap(b: BarButton): void {
    if (b.key === 'menu') {
      this.state.fold.menuTapped();
      this.state.turns++;
    } else if (b.key === MORE) {
      this.state.more = !this.state.more;
    } else {
      act(b.key, this.openPanel);
    }
  }

  build() {
    Row() {
      ForEach(this.row(), (b: BarButton) => {
        if (b.key.length === 0) {
          Blank()
        } else {
          Stack() {
            BarIcon({ icon: this.icons.get(b.icon), color: lit(b.key, this.shown, this.colors, this.bar.look) })
          }
          .opacity(faint(b.key, this.shown))
          .width(this.slots(this.state.turns).cell)
          .height('100%')
          .accessibilityGroup(true)
          .accessibilityText(b.key === 'menu' ? (b.icon === menuIcon(true) ? '隐藏工具栏' : '展开工具栏') :
            said(b.key, this.shown) ?? (this.slots(this.state.turns).moreOnly ? '更多' : '状态区域'))
          .onClick(() => this.tap(b))
          .id(`bar-${b.key}`)
        }
      }, (b: BarButton) => `${b.key}:${b.icon}:${this.wide}`)
    }
    .width('100%')
    .height('100%')
    .onAreaChange((_old: Area, now: Area) => {
      this.wide = now.width as number;
    })
  }
}

/** ⋯'s panel: the buttons the bar has no room for or does not show, and the app's settings. */
@ComponentV2
export struct MorePanel {
  @Param colors: Record<string, number> = {};
  @Param icons: Map<string, IconData> = new Map();
  @Param openPanel: (board: string) => void = () => {};
  @Local shown: Shown = Typing.shown;

  private cells(): BarButton[] {
    // Android's has 快速输入 on keys and swipes too; here this is its only place till its button is put on the bar
    const quick = toolbarItems(Typing.toolbar()).map((i: BarItem) => i.button)
      .filter((b: BarButton) => b.key === 'quick_input' && !Typing.shown.plain);
    const rest: BarButton[] = quick.concat([{ key: 'theme', icon: 'theme' }, { key: 'input_method_settings', icon: 'input-method-settings' }]);
    const over = TOOLBAR.overflow.filter((b: BarButton) => !rest.some((r: BarButton) => r.key === b.key) && !OWN.includes(b.key));
    const keyboard: BarButton[] = keyboardsOffered(this.shown.im, this.shown.plain) ? [{ key: 'keyboard', icon: 'choose-keyboard' }] : [];
    // the engine's toggles last, as Android's
    const tradSimp: BarButton[] = this.shown.tradSimp < 0 ? [] : [{ key: 'trad_simp', icon: barIcon('trad_simp', this.shown.tradSimp === 1) }];
    return over.concat(rest, keyboard, [{ key: 'settings', icon: 'app-settings' }], tradSimp);
  }

  build() {
    Flex({ wrap: FlexWrap.Wrap }) {
      ForEach(this.cells(), (b: BarButton) => {
        Column({ space: 6 }) {
          BarIcon({ icon: this.icons.get(b.icon), color: lit(b.key, this.shown, this.colors) })
          Text((b.key === 'trad_simp' ? said(b.key, this.shown) : BAR_NAMES.get(b.key)) ?? '设置')
            .fontSize(12)
            .fontColor(colorOf(this.colors, 'keyText'))
        }
        .justifyContent(FlexAlign.Center)
        .width('25%')
        .height(72)
        .accessibilityGroup(true)
        .opacity(faint(b.key, this.shown))
        .onClick(() => act(b.key, this.openPanel))
        .id(`more-${b.key}`)
      }, (b: BarButton) => `${b.key}:${b.icon}`)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(colorOf(this.colors, 'background'))
    .id('more-panel')
  }
}
