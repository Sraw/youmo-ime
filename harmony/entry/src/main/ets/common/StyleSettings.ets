// 键盘样式 (分体、悬浮、单手) and the floating keyboard's place and width under Android's keys (ThemePrefs, AppPrefs.internal),
// each shape its own: the keyboard's picks (KeyboardPicks), as both write them; the split keys' dock too (the keyboard's
// swap button and the app's 键盘停靠); what is beside them on a large screen, the app's alone.
import { preferences } from '@kit.ArkData';

const STYLE_PORTRAIT = 'keyboard_style_portrait';
const STYLE_LANDSCAPE = 'keyboard_style_landscape';
const UNDER = '_under';
export const ONE_HANDED_SIDE = 'one_handed_side';
// ThemePrefs' splitDock (Right, Left, Full) and wideSide (Pad, Columns, None)
export const SPLIT_DOCK = 'split_dock';
export const WIDE_SIDE = 'wide_side';
// 每个键盘单独设置 (board_styles in Rust)
export const BOARD_STYLES = 'board_styles';
// 0.6.0's one place, read where a shape has none of its own
const OLD_X = 'floating_keyboard_x';
const OLD_Y = 'floating_keyboard_y';

export function spotKeys(landscape: boolean): string[] {
  const shape = landscape ? 'landscape' : 'portrait';
  return [`floating_${shape}_x`, `floating_${shape}_y`];
}

// 竖屏键盘样式 and 横屏键盘样式's choices, Android's KeyboardStyle in its order
export const STYLES: string[][] = [['NORMAL', '普通'], ['SPLIT', '分体'], ['FLOATING', '悬浮'], ['ONE_HANDED', '单手']];

export function styleKey(landscape: boolean): string {
  return landscape ? STYLE_LANDSCAPE : STYLE_PORTRAIT;
}

export function underKey(landscape: boolean): string {
  return styleKey(landscape) + UNDER;
}

export function widthKey(landscape: boolean): string {
  return `floating_${landscape ? 'landscape' : 'portrait'}_width_dp`;
}

// the app's settings (ThemePrefs'): the strip at the floating keyboard's bottom or top, and on the docked one too
export const FLOATING_HANDLE = 'floating_handle';
export const ALWAYS_HANDLE = 'always_show_floating_handle';

// 悬浮语音键盘: open or not, the keyboard's alone, and its place
export const VOICE_BOARD_ON = 'voice_board_on';

export function voiceSpotKeys(landscape: boolean): string[] {
  return landscape ? ['voice_board_landscape_x', 'voice_board_landscape_y'] : ['voice_board_portrait_x', 'voice_board_portrait_y'];
}

export const STYLE_KEYS: string[] = [STYLE_PORTRAIT, STYLE_LANDSCAPE, STYLE_PORTRAIT + UNDER, STYLE_LANDSCAPE + UNDER, ONE_HANDED_SIDE,
  SPLIT_DOCK, OLD_X, OLD_Y, widthKey(false), widthKey(true), VOICE_BOARD_ON].concat(spotKeys(false), spotKeys(true), voiceSpotKeys(false), voiceSpotKeys(true));

export class StyleSettings {
  values: Map<string, preferences.ValueType> = new Map();
  handleTop: boolean = false;
  alwaysHandle: boolean = false;
  wideSide: string = 'Pad';

  // [ime]: the keyboard's picks over the app's file
  static from(ime: (key: string, fallback: preferences.ValueType) => preferences.ValueType): StyleSettings {
    const s = new StyleSettings();
    STYLE_KEYS.concat(BOARD_STYLES).forEach((k: string) => {
      const v = ime(k, '');
      if (v !== '') {
        s.values.set(k, v);
      }
    });
    s.handleTop = ime(FLOATING_HANDLE, 'Bottom') === 'Top';
    s.alwaysHandle = ime(ALWAYS_HANDLE, false) === true;
    const side = ime(WIDE_SIDE, 'Pad');
    s.wideSide = side === 'Columns' || side === 'None' ? side : 'Pad';
    return s;
  }

  text(key: string): string {
    const v = this.values.get(key);
    return typeof v === 'string' ? v : '';
  }

  // negative: never set
  number(key: string): number {
    const v = this.values.get(key);
    return typeof v === 'number' && !isNaN(v) ? v : -1;
  }

  flag(key: string): boolean {
    return this.values.get(key) === true;
  }

  side(): string {
    return this.text(ONE_HANDED_SIDE) === 'Left' ? 'Left' : 'Right';
  }

  /** The split keys' dock: Right where none is stored. */
  dock(): string {
    const d = this.text(SPLIT_DOCK);
    return d === 'Left' || d === 'Full' ? d : 'Right';
  }

  /** 0.6.0's place, Android's default (bottom, in the middle) where it has none. */
  oldSpot(): number[] {
    const x = this.number(OLD_X);
    const y = this.number(OLD_Y);
    return x < 0 || y < 0 ? [0.5, 1] : [x, y];
  }
}
