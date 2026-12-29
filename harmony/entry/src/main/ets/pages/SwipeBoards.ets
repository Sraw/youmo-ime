// The keyboards 按键字符和快捷键 cuts its caps from, built as the keyboard draws them, and on each one an input method shows
// what becomes of its keys' ways (Android's SwipeFates).
import { display } from '@kit.ArkUI';
import {
  boardShown, codeStripDp, keyboardRoom, keyStyle, SceneLayout, SceneTheme, SizeSettings, SwipeKey, SwipeLayoutTab, SwipeTab
} from 'libyoumo_ohos.so';
import { KeyNode } from '../ime/scene/SceneBytes';
import { CapBoard, capBoard } from './SwipeCaps';
import { slotOf } from '../common/KeyboardChoices';
import { ChosenLayouts } from '../common/Layouts';
import { CANDIDATE_READING, ENGLISH, nameOf, optionIn, TABLE_SETTINGS, TableSettings } from '../common/InputMethods';
import { shownBoard } from '../ime/KeyRules';
import { Settings } from '../common/Settings';
import { SYSTEM_ROW } from '../common/SizeStyle';
import { FatesOf } from '../common/KeySwipes';

export const FUNCTION_FORM = 'fn';
// a board's corners (SwipePageDoor.marks), its marks as punctuation has them typed
export type MarksOf = (board: string, punctuation: Record<string, string>) => string | null;
// the page's board each keyboard an input method shows is drawn on (boardShown's names, as KeyRules.shownBoard reads them)
const SHOWN_BOARDS: Record<string, string> = {
  'Text': 'qwerty', 'Nine': 'nine', 'PinyinNine': 'nine', 'ShuangpinNine': 'nine', 'TableNine': 'nine', 'EnglishNine': 'nine',
  'Luan17': 'layout:luan17', 'Shuangpin17': 'layout:luan17', 'Stroke': 'layout:stroke', 'Pinyin14': 'k14',
  'Shuangpin14': 'k14', 'Table14': 'k14', 'Table18': 'k18', 'Pinyin18': 'k18', 'Shuangpin18': 'k18', 'ZhuyinNine': 'zhuyin-nine', 'ZhuyinFull': 'zhuyin'
};
// SwipeFates.boardName, by the page's board
const BOARD_LABELS: Record<string, string> = {
  'qwerty': '全键盘', 'nine': '九键', 'k14': '14 键', 'k18': '18 键', 'zhuyin-nine': '注音九键', 'zhuyin': '注音全键盘'
};

// a keyboard an input method shows (SwipeFates.Shown): the page's board it is drawn on, its name, its letters' kind
class ImeBoard {
  label: string;
  board: string;
  letters: string;
  // a table's 全部字根 on the full keyboard's letters
  roots: boolean;
  // English's, whose marks type themselves
  english: boolean;

  constructor(label: string, board: string, letters: string, roots: boolean, english: boolean) {
    this.label = label;
    this.board = board;
    this.letters = letters;
    this.roots = roots;
    this.english = english;
  }
}

// the boards' room, held upright and turned
class CapRoom {
  width: number = 0;
  height: number = 0;
  compact: boolean = false;
  turnedWidth: number = 0;
  turnedHeight: number = 0;
  turnedCompact: boolean = false;
}

// the board a tab's keys are drawn on (a layout's own; the function keys' each on its own board)
export function drawnBoards(t: SwipeTab): string[] {
  if (t.form.startsWith('layout:')) {
    return [t.form];
  }
  const boards: string[] = [];
  t.rows.forEach((r: SwipeKey[]) => (t.form === FUNCTION_FORM ? r.slice(0, 1) : r).forEach((k: SwipeKey) => {
    if (k.board.length > 0 && !boards.includes(k.board)) {
      boards.push(k.board);
    }
  }));
  return t.form === FUNCTION_FORM ? boards : boards.slice(0, 1);
}

export class SwipeBoards {
  private readonly s: Settings;
  // the app's boards' files, and the layouts given a tab
  private readonly boardTexts: Record<string, string>;
  private readonly fragments: Record<string, string>;
  private readonly layoutTabs: SwipeLayoutTab[];
  private readonly imeBoards: ImeBoard[];
  private readonly measureCtx: CanvasRenderingContext2D;
  private readonly density: number;
  // what each punctuation key types under a Chinese input method (punctuationMarks)
  private readonly marks: Record<string, string>;

  constructor(s: Settings, boardTexts: Record<string, string>, fragments: Record<string, string>, layoutTabs: SwipeLayoutTab[],
    chosen: ChosenLayouts, measureCtx: CanvasRenderingContext2D, density: number, marks: Record<string, string>) {
    this.s = s;
    this.boardTexts = boardTexts;
    this.fragments = fragments;
    this.layoutTabs = layoutTabs;
    this.measureCtx = measureCtx;
    this.density = density;
    this.marks = marks;
    this.imeBoards = this.imeBoardsOf(chosen);
  }

  // English's own marks only where English alone shows the keys
  marksOn(t: SwipeTab, board: string): Record<string, string> {
    const showing = this.imeBoards.filter((i: ImeBoard) => t.form === FUNCTION_FORM || i.board === board);
    return showing.length > 0 && showing.every((i: ImeBoard) => i.english) ? {} : this.marks;
  }

  // [t]'s boards by a key's board name, built as the keyboard draws them upright
  capsOf(t: SwipeTab, theme: SceneTheme, dark: boolean, marksOf: MarksOf): Map<string, CapBoard> {
    const boards: Map<string, CapBoard> = new Map();
    drawnBoards(t).forEach((b: string) => {
      const board = this.capsOn(t, b, theme, dark, marksOf);
      if (board !== undefined) {
        boards.set(b, board);
      }
    });
    return boards;
  }

  capsOn(t: SwipeTab, b: string, theme: SceneTheme, dark: boolean, marksOf: MarksOf): CapBoard | undefined {
    const layout = this.sceneLayout(b);
    if (layout === undefined) {
      return undefined;
    }
    const room = this.capRoom(theme, this.imeBoards.find((i: ImeBoard) => i.board === b)?.letters ??
      Object.keys(SHOWN_BOARDS).find((l: string) => SHOWN_BOARDS[l] === b) ?? 'Text');
    const punctuation = this.marksOn(t, b);
    return capBoard(this.measureCtx, theme, layout, marksOf(b, punctuation), punctuation, b === 'number',
      room.width, room.height, this.density, dark, room.compact, this.keyStyled());
  }

  // every keyboard the input methods show, built upright and turned with [marksOf]'s corners (SwipeFates.Page.jobs)
  fates(theme: SceneTheme, dark: boolean, marksOf: MarksOf): FatesOf[] {
    const fatesOf = (b: CapBoard): Map<string, Map<boolean, string>> => {
      const m: Map<string, Map<boolean, string>> = new Map();
      b.keys.forEach((k: KeyNode, name: string) => m.set(name, k.fates));
      return m;
    };
    const out: FatesOf[] = [];
    this.imeBoards.forEach((i: ImeBoard) => {
      const layout = this.sceneLayout(i.board);
      const room = this.capRoom(theme, i.letters);
      // as SwipeFates: 紧凑 shows no roots
      const rootsShown = i.roots && !room.compact;
      const punctuation: Record<string, string> = i.english ? {} : this.marks;
      let marks = marksOf(i.board, punctuation);
      if (rootsShown && marks !== null) {
        // as the keyboard's resolver with roots on the keys: no character key's ways drawn
        const m = JSON.parse(marks) as Record<string, Object>;
        m['charShortcuts'] = false;
        marks = JSON.stringify(m);
      }
      const style = this.keyStyled();
      const upright = layout === undefined ? new CapBoard(0, 0) : capBoard(this.measureCtx, theme, layout, marks, punctuation, false,
        room.width, room.height, this.density, dark, room.compact, style);
      const turned = layout === undefined ? new CapBoard(0, 0) : capBoard(this.measureCtx, theme, layout, marks, punctuation, false,
        room.turnedWidth, room.turnedHeight, this.density, dark, room.turnedCompact, style);
      const seen: FatesOf = { label: i.label, upright: fatesOf(upright), turned: fatesOf(turned) };
      if (rootsShown) {
        // roots shown: character keys' ways drawn nowhere; the function keys keep theirs
        const roots = new Set<string>();
        upright.keys.forEach((_k: KeyNode, name: string) => {
          if (!name.startsWith('fn/')) {
            roots.add(name);
          }
        });
        const dropped = (): Map<boolean, string> => new Map<boolean, string>([[true, 'dropped'], [false, 'dropped']]);
        roots.forEach((name: string) => {
          seen.upright.set(name, dropped());
          seen.turned.set(name, dropped());
        });
        seen.roots = roots;
      }
      out.push(seen);
    });
    return out;
  }

  // SwipeFates.Page.shown: each input method on, the keyboard it shows, named by it where two show the same kind
  private imeBoardsOf(chosen: ChosenLayouts): ImeBoard[] {
    const made: ImeBoard[] = [];
    this.s.methods.forEach((im: string) => {
      const letters = boardShown(im, chosen.pinyinKeyboard, chosen.shuangpinKeyboard, chosen.englishKeyboard,
        chosen.tableKeyboard(im), this.s.scheme, false);
      const own = chosen.drawn(shownBoard('Text', letters), slotOf(im) ?? '');
      const board = own !== undefined ? `layout:${own.id}` : SHOWN_BOARDS[letters] ?? 'qwerty';
      const tab = this.layoutTabs.find((l: SwipeLayoutTab) => `layout:${l.id}` === board);
      // roots fill only the full keyboard's letters
      const labels = TABLE_SETTINGS.find((t: TableSettings) => t.im === im)?.labels;
      const roots = letters === 'Text' && labels !== undefined && optionIn(this.s.options, labels) === 'Roots';
      made.push(new ImeBoard(tab?.name ?? BOARD_LABELS[board] ?? board, board, letters, roots, im === ENGLISH));
    });
    return made.map((m: ImeBoard) => made.filter((o: ImeBoard) => o.label === m.label).length > 1 ?
      new ImeBoard(`${m.label}（${nameOf(this.s.methods[made.indexOf(m)])}）`, m.board, m.letters, m.roots, m.english) : m);
  }

  private sceneLayout(board: string): SceneLayout | undefined {
    const tab = this.layoutTabs.find((l: SwipeLayoutTab) => `layout:${l.id}` === board);
    if (tab !== undefined) {
      return tab.user ? SceneLayout.user(tab.text) : new SceneLayout(tab.text, this.fragments);
    }
    const text = this.boardTexts[board];
    return text === undefined ? undefined : new SceneLayout(text, this.fragments);
  }

  // as the panel sizes the keyboard (PanelRoom): 大小与样式 and the theme's bar, the system's row as tall as measured, the
  // code row in the keyboard as tall as [letters]' kind has it
  private capRoom(theme: SceneTheme, letters: string): CapRoom {
    const screen = display.getDefaultDisplaySync();
    const short = Math.min(screen.width, screen.height);
    const long = Math.max(screen.width, screen.height);
    const z = this.s.size;
    const sizes: SizeSettings = {
      heightFollow: z.heightFollow, height: z.height, sideFollow: z.sideFollow, side: z.side, bottomFollow: z.bottomFollow,
      bottom: z.bottom.slice(0, 2), bottomFlush: z.bottom[2] === 1, bottomOver: z.bottomOver,
      text: { textSp: z.candidateTextSp, reading: optionIn(this.s.options, CANDIDATE_READING) },
      codeDp: z.codeRow === 'Embedded' ? codeStripDp(letters) : undefined
    };
    const look = theme.barLook([], z.candidateFirstBlock) ?? undefined;
    const below = Math.round(SYSTEM_ROW * screen.densityPixels);
    const upright = keyboardRoom(short, long, below, screen.densityPixels, look, sizes);
    const turned = keyboardRoom(long, short, below, screen.densityPixels, look, sizes);
    const room = new CapRoom();
    room.width = short - 2 * upright.side;
    room.height = upright.keys;
    room.compact = upright.compact;
    room.turnedWidth = long - 2 * turned.side;
    room.turnedHeight = turned.keys;
    room.turnedCompact = turned.compact;
    return room;
  }

  // the key_*_choice settings as the keyboard's env reads them
  private keyStyled(): string | null {
    const z = this.s.size;
    return keyStyle(z.keyBorder, z.keyHSpacing, z.keyVSpacing, z.keyRadius);
  }
}
