// 大小与样式 under Android's keys and defaults (ThemePrefs): a size is its numbers and whether the theme's are followed
// instead, the levels being what the page writes; which level stored numbers are is the board's (nearestLevel), as the
// keyboard reads them.
import { preferences } from '@kit.ArkData';

export const HEIGHT_FOLLOW = 'keyboard_height_follow_theme';
export const HEIGHT = 'keyboard_height_percent';
export const HEIGHT_LANDSCAPE = 'keyboard_height_percent_landscape';
export const SIDE_FOLLOW = 'keyboard_side_padding_follow_theme';
export const SIDE = 'keyboard_side_padding';
export const SIDE_LANDSCAPE = 'keyboard_side_padding_landscape';
export const BOTTOM_FOLLOW = 'keyboard_bottom_padding_follow_theme';
export const BOTTOM = 'keyboard_bottom_padding';
export const BOTTOM_LANDSCAPE = 'keyboard_bottom_padding_landscape';
export const BOTTOM_FLUSH = 'keyboard_bottom_flush';
export const BOTTOM_OVER = 'keyboard_bottom_over';
export const BOTTOM_OVER_LANDSCAPE = 'keyboard_bottom_over_landscape';
export const CODE_ROW = 'code_row_style';
export const CANDIDATE_TEXT_SIZE = 'candidate_text_size';
export const CANDIDATE_FIRST_BLOCK = 'candidate_first_block';
export const TOOLBAR_FILLS = 'toolbar_fills_code_row';
export const CANDIDATE_BAR_COUNT = 'candidate_bar_count';
export const UNDER_CUTOUT = 'landscape_under_cutout';
export const KEY_BORDER = 'key_border_choice';
export const KEY_H_SPACING = 'key_h_spacing_choice';
export const KEY_V_SPACING = 'key_v_spacing_choice';
export const KEY_RADIUS = 'key_radius_choice';

export const FOLLOW_THEME = 'FollowTheme';
export const FOLLOW_THEME_LABEL = '跟随主题';
export const CODE_ROW_IN_FIELD = 'InField';
export const CODE_ROWS: string[][] = [['Floating', '浮在键盘上方'], ['Embedded', '嵌在键盘里'], [CODE_ROW_IN_FIELD, '输入框里（实验性）']];
// Android's code_row_in_field_note, asked before it is chosen (ThemePrefs' Confirm)
export const CODE_ROW_IN_FIELD_NOTE = '拼音带着下划线直接出现在输入框里，选了字才换成字。这时应用能看到你正在打的拼音：搜索框会按拼音搜，' +
  '按了应用的发送键发出去的就是拼音。转屏、点另一个输入框、切到别的应用时，拼音可能留在原来的框里变成普通文字（比如「ni hao」' +
  '「你hao」），要自己删掉，输入法不会替你删。密码、数字、终端一类的框，和会改写你打的字的应用，拼音仍显示在键盘上方。';
export const KEY_BORDERS: string[][] = [[FOLLOW_THEME, FOLLOW_THEME_LABEL], ['On', '有边框'], ['Off', '无边框']];
export const KEY_H_SPACINGS: string[][] = [[FOLLOW_THEME, FOLLOW_THEME_LABEL], ['Compact', '紧凑'], ['Standard', '标准'], ['Loose', '宽松']];
export const KEY_V_SPACINGS: string[][] = [[FOLLOW_THEME, FOLLOW_THEME_LABEL], ['VeryCompact', '很紧凑'], ['Compact', '紧凑'],
  ['Standard', '标准'], ['Loose', '宽松']];
export const KEY_RADII: string[][] = [[FOLLOW_THEME, FOLLOW_THEME_LABEL], ['Square', '直角'], ['Rounded', '圆角'], ['Round', '大圆角']];
export const CANDIDATE_BAR_COUNTS: string[][] = [['Auto', '自动'], ['Three', '3 个'], ['Four', '4 个'], ['Five', '5 个'],
  ['Six', '6 个'], ['Seven', '7 个'], ['Eight', '8 个']];
export const MIN_CANDIDATE_SP = 14;
export const MAX_CANDIDATE_SP = 28;
const CANDIDATE_SP = 20;

function candidateSizes(): number[] {
  const out: number[] = [];
  for (let sp = MIN_CANDIDATE_SP; sp <= MAX_CANDIDATE_SP; sp++) {
    out.push(sp);
  }
  return out;
}

export const CANDIDATE_SIZES: number[] = candidateSizes();

/** A size's levels: the keys each level writes, in order, and each level's name and numbers. */
export class SizeLevels {
  readonly follow: string;
  readonly keys: string[];
  readonly names: string[];
  readonly levels: number[][];

  constructor(follow: string, keys: string[], names: string[], levels: number[][]) {
    this.follow = follow;
    this.keys = keys;
    this.names = names;
    this.levels = levels;
  }

  /** What choosing [at] of 跟随主题 and the levels writes. */
  puts(at: number): [string, preferences.ValueType][] {
    if (at <= 0 || at > this.levels.length) {
      return [[this.follow, true]];
    }
    const level = this.levels[at - 1];
    const out: [string, preferences.ValueType][] = [[this.follow, false]];
    this.keys.forEach((k: string, i: number) => out.push([k, level[i]]));
    return out;
  }
}

// [heights]: the board's levels (heightLevels), 紧凑 to 很高
export function heightLevels(heights: number[][]): SizeLevels {
  return new SizeLevels(HEIGHT_FOLLOW, [HEIGHT, HEIGHT_LANDSCAPE], ['紧凑', '矮', '标准', '高', '很高'], heights);
}

export const SIDE_LEVELS = new SizeLevels(SIDE_FOLLOW, [SIDE, SIDE_LANDSCAPE], ['无', '窄', '宽'], [[0, 0], [8, 48], [24, 120]]);
const BOTTOM_STEP_NAMES = ['无', '少', '多'];

/** The system's own row under the keys (🌐, 收起), vp, where it has not said. */
export const SYSTEM_ROW = 45;
export const MAX_FROM_EDGE = 100;

/** What the board makes of the sliders (bottomEdge), each upright then turned. */
export interface Edge {
  from: number[];
  kept: number[];
  over: number[];
}

/** 键盘底部边距: 跟随主题, 自己调 (vp from the screen's edge), and the 无, 少 or 多 an older version stored, till another
 *  is picked. No 贴底: the system draws its own row there, over the keys; one stored is 自己调 at its lowest. */
export class BottomPadding {
  readonly names: string[] = [FOLLOW_THEME_LABEL, '自己调'];
  readonly at: number;
  // where the sliders are, upright and turned, and how low each goes: to the system's row, to the edge till it is told
  readonly from: number[];
  readonly lowest: number[];
  private readonly edge: Edge;

  // [level]: the board's bottomLevel of what is stored; [steps] its bottomSteps; [rows] as the keyboard was told, -1 not yet
  constructor(follow: boolean, level: number, steps: number[][], edge: Edge, rows: number[]) {
    const step = !follow && level >= 0 && level < steps.length;
    if (step) {
      this.names.push(`以前选的：${BOTTOM_STEP_NAMES[level]}`);
    }
    this.at = follow ? 0 : step ? 2 : 1;
    this.edge = edge;
    this.from = edge.from;
    this.lowest = rows.map((r: number) => Math.min(MAX_FROM_EDGE, Math.max(0, Math.round(r))));
  }

  // the numbers and the flag cleared with 跟随主题: a theme that gives none would leave them in force
  puts(at: number): [string, preferences.ValueType][] {
    if (at === 0) {
      return [[BOTTOM_FOLLOW, true], [BOTTOM, 0], [BOTTOM_LANDSCAPE, 0], [BOTTOM_FLUSH, 0], [BOTTOM_OVER, -1], [BOTTOM_OVER_LANDSCAPE, -1]];
    }
    return at === 1 ? BottomPadding.own(this.edge.kept, this.edge.over) : [];
  }

  /** The slider at [i] (0 upright, 1 turned) moved to [vp]: the other way up stays where it is. */
  moved(i: number, vp: number): [string, preferences.ValueType][] {
    if (vp === this.from[i]) {
      return [];
    }
    const kept = this.edge.kept.slice();
    const over = this.edge.over.slice();
    kept[i] = vp;
    over[i] = -1;
    return BottomPadding.own(kept, over);
  }

  /** Counted from the screen's edge, which Android 0.7.3 reads as the same place. */
  private static own(kept: number[], over: number[]): [string, preferences.ValueType][] {
    return [[BOTTOM_FOLLOW, false], [BOTTOM, kept[0]], [BOTTOM_LANDSCAPE, kept[1]], [BOTTOM_FLUSH, 1], [BOTTOM_OVER, over[0]],
      [BOTTOM_OVER_LANDSCAPE, over[1]]];
  }
}

type Get = (key: string, fallback: preferences.ValueType) => preferences.ValueType;

/** One read of them, each its default where missing or not one of its choices. */
export class SizeStyle {
  heightFollow: boolean = true;
  height: number[] = [30, 49];
  sideFollow: boolean = true;
  side: number[] = [0, 0];
  bottomFollow: boolean = true;
  // portrait, landscape, flush (1) or not (0)
  bottom: number[] = [0, 0, 0];
  // what a way up whose slider was not moved keeps over the system's row, -1 none
  bottomOver: number[] = [-1, -1];
  codeRow: string = 'Floating';
  toolbarFills: boolean = false;
  candidateTextSp: number = CANDIDATE_SP;
  candidateFirstBlock: boolean = false;
  candidateBarCount: string = 'Auto';
  underCutout: boolean = false;
  keyBorder: string = FOLLOW_THEME;
  keyHSpacing: string = FOLLOW_THEME;
  keyVSpacing: string = FOLLOW_THEME;
  keyRadius: string = FOLLOW_THEME;

  static from(get: Get): SizeStyle {
    const s = new SizeStyle();
    const int = (key: string, fallback: number): number => {
      const v = get(key, fallback);
      return typeof v === 'number' && Number.isInteger(v) ? v : fallback;
    };
    const choice = (key: string, choices: string[][], fallback: string): string => {
      const v = get(key, fallback);
      return choices.find((c: string[]) => c[0] === v)?.[0] ?? fallback;
    };
    s.heightFollow = get(HEIGHT_FOLLOW, true) !== false;
    s.height = [int(HEIGHT, 30), int(HEIGHT_LANDSCAPE, 49)];
    s.sideFollow = get(SIDE_FOLLOW, true) !== false;
    s.side = [int(SIDE, 0), int(SIDE_LANDSCAPE, 0)];
    s.bottomFollow = get(BOTTOM_FOLLOW, true) !== false;
    s.bottom = [int(BOTTOM, 0), int(BOTTOM_LANDSCAPE, 0), int(BOTTOM_FLUSH, 0)];
    s.bottomOver = [int(BOTTOM_OVER, -1), int(BOTTOM_OVER_LANDSCAPE, -1)];
    // InField read as it is stored, for the keyboard that can do it; the page shows it as the default
    s.codeRow = choice(CODE_ROW, CODE_ROWS, 'Floating');
    s.toolbarFills = get(TOOLBAR_FILLS, false) === true;
    s.candidateTextSp = Math.min(MAX_CANDIDATE_SP, Math.max(MIN_CANDIDATE_SP, int(CANDIDATE_TEXT_SIZE, CANDIDATE_SP)));
    s.candidateFirstBlock = get(CANDIDATE_FIRST_BLOCK, false) === true;
    s.candidateBarCount = choice(CANDIDATE_BAR_COUNT, CANDIDATE_BAR_COUNTS, 'Auto');
    s.underCutout = get(UNDER_CUTOUT, false) === true;
    s.keyBorder = choice(KEY_BORDER, KEY_BORDERS, FOLLOW_THEME);
    s.keyHSpacing = choice(KEY_H_SPACING, KEY_H_SPACINGS, FOLLOW_THEME);
    s.keyVSpacing = choice(KEY_V_SPACING, KEY_V_SPACINGS, FOLLOW_THEME);
    s.keyRadius = choice(KEY_RADIUS, KEY_RADII, FOLLOW_THEME);
    return s;
  }
}
