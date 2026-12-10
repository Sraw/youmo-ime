// 实体键盘's settings under Android's keys and defaults (AppPrefs.Candidates); 每页候选数 is the engine's PageSize.
import { preferences } from '@kit.ArkData';

export const HARD_WINDOW = 'show_candidates_window';
export const INPUT_DEVICE = 'InputDevice';
export const WINDOW_OFF = 'Disabled';
export const WINDOW_MODES: string[][] = [['SystemDefault', '系统默认'], [INPUT_DEVICE, '根据输入设备而定'], [WINDOW_OFF, '禁用']];
export const HARD_SHORTCUTS = 'hardware_switch_shortcuts';
export const HARD_ORIENTATION = 'candidates_window_orientation';
export const AUTOMATIC = 'Automatic';
export const VERTICAL = 'Vertical';
export const ORIENTATIONS: string[][] = [[AUTOMATIC, '自动'], ['Horizontal', '横向'], [VERTICAL, '纵向']];
export const HARD_FONT = 'candidates_window_font_size';
export const FONT_MIN = 4;
export const FONT_MAX = 64;

export class HardSettings {
  window: string = INPUT_DEVICE;
  shortcuts: boolean = true;
  orientation: string = AUTOMATIC;
  // in fp, as Android's sp
  fontSize: number = 20;

  static from(app: (key: string, fallback: preferences.ValueType) => preferences.ValueType): HardSettings {
    const h = new HardSettings();
    const choice = (key: string, of: string[][], fallback: string): string => {
      const v = app(key, fallback);
      return of.some((c: string[]) => c[0] === v) ? v as string : fallback;
    };
    h.window = choice(HARD_WINDOW, WINDOW_MODES, INPUT_DEVICE);
    h.shortcuts = app(HARD_SHORTCUTS, true) !== false;
    h.orientation = choice(HARD_ORIENTATION, ORIENTATIONS, AUTOMATIC);
    const size = app(HARD_FONT, 20);
    h.fontSize = typeof size === 'number' && size >= FONT_MIN && size <= FONT_MAX ? Math.round(size) : 20;
    return h;
  }

  /** The page laid out top to bottom: by the setting, or as the engine asks. */
  vertical(asked: boolean): boolean {
    return this.orientation === AUTOMATIC ? asked : this.orientation === VERTICAL;
  }
}
