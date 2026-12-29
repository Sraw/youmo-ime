// 按键字符和快捷键's keys drawn by the engine, as Android's KeyCaps: a tab's board is built once as the keyboard draws it,
// with the page's long presses and swipes on its corners, and each key is cut out of it at its own width.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SceneLayout, SceneMeasurer, SceneTheme } from 'libyoumo_ohos.so';
import { buildScene, KeyNode, Lacking, Op } from '../ime/scene/SceneBytes';
import { css, IconData, measured, ScenePainter } from '../ime/scene/ScenePainter';

// the env JSON's fields a board of caps sets (SceneEnvJson's names)
class CapInput {
  ime: string = 'pinyin';
  pad: string | undefined;

  constructor(pad: string | undefined) {
    this.pad = pad;
  }
}

class CapTexts {
  imeName: string = '拼音';
  back: string = '返回';
  returnIcon: string = 'enter';
  returnLabel: string = '回车';
  comma: string = ',';
  period: string = '.';
  punctuation: Record<string, string> = {};
}

class CapEnv {
  width: number;
  height: number;
  density: number;
  dark: boolean;
  input: CapInput;
  texts: CapTexts = new CapTexts();
  marks: Object | undefined;
  compact: boolean = false;
  keyStyle: Object | undefined;

  constructor(width: number, height: number, density: number, dark: boolean, pad: string | undefined, marks: Object | undefined) {
    this.width = width;
    this.height = height;
    this.density = density;
    this.dark = dark;
    this.input = new CapInput(pad);
    this.marks = marks;
  }
}

/** A board's keys by their shortcut name (`full/q`, `fn/space`), as drawn at [width] × [height] px. */
export class CapBoard {
  readonly keys: Map<string, KeyNode> = new Map();
  // the whole board and the env it was built with, for a key's long press drawn over it
  all: KeyNode[] = [];
  base: Op[] = [];
  env: string = '';
  readonly width: number;
  readonly height: number;

  constructor(width: number, height: number) {
    this.width = width;
    this.height = height;
  }
}

/** [layout] built with [marks] (the door's, null for the layout's own), its marks as [punctuation] has them typed; measured
 *  on [ctx]. Empty where it does not build.
 *  [compact] (KeyboardRoom's) and [keyStyle] (keyStyle's JSON) as the keyboard's env has them. */
export function capBoard(ctx: CanvasRenderingContext2D, theme: SceneTheme, layout: SceneLayout, marks: string | null,
  punctuation: Record<string, string>, number: boolean, width: number, height: number, density: number, dark: boolean, compact: boolean = false,
  keyStyle: string | null = null): CapBoard {
  const board = new CapBoard(width, height);
  try {
    const own = marks ?? layout.marks(punctuation);
    const env = new CapEnv(width, height, density, dark, number ? 'full' : undefined,
      own === null ? undefined : JSON.parse(own) as Object);
    env.compact = compact;
    env.texts.comma = punctuation[','] ?? ',';
    env.texts.period = punctuation['.'] ?? '.';
    env.texts.punctuation = punctuation;
    env.keyStyle = keyStyle === null ? undefined : JSON.parse(keyStyle) as Object;
    board.env = JSON.stringify(env);
    const scene = buildScene(theme, layout, board.env, new SceneMeasurer(),
      (t: Lacking) => measured(ctx, t, '')).scene;
    board.all = scene?.keys ?? [];
    board.base = scene?.base ?? [];
    scene?.keys.forEach((k: KeyNode) => {
      if (k.copy === 0 && k.shortcut !== undefined && !board.keys.has(k.shortcut)) {
        board.keys.set(k.shortcut, k);
      }
    });
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'key caps: %{public}s', (e as Error).message);
  }
  return board;
}

/** One key of a CapBoard, its face as the keyboard draws it; [dimmed] fades its words (long press off), [ring] a
 *  css colour round it ('' for none). */
@ComponentV2
export struct KeyCap {
  @Param @Require node: KeyNode;
  @Param @Require board: CapBoard;
  @Param @Require icons: Map<string, IconData>;
  @Param ground: number = 0;
  @Param dimmed: boolean = false;
  @Param ring: string = '';
  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private ready: boolean = false;
  private w: number = 0;
  private h: number = 0;

  @Monitor('node', 'board', 'dimmed', 'ring', 'ground')
  draw(): void {
    if (!this.ready || this.w <= 0 || this.h <= 0) {
      return;
    }
    const c = this.ctx;
    const b = this.node.bounds;
    const density = this.getUIContext().vp2px(1);
    c.clearRect(0, 0, this.w, this.h);
    c.fillStyle = css(this.ground);
    c.fillRect(0, 0, this.w, this.h);
    c.save();
    const s = Math.min(this.w / Math.max(1, b.right - b.left), this.h / Math.max(1, b.bottom - b.top));
    c.scale(s, s);
    c.translate(-b.left, -b.top);
    try {
      const painter = new ScenePainter(c, this.icons, density);
      painter.width = this.board.width;
      painter.height = this.board.height;
      painter.pictureHeight = this.board.height;
      painter.faded = this.dimmed ? 0.4 : 1;
      painter.drawAll(this.node.ops(false));
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'key cap: %{public}s', (e as Error).message);
    }
    c.restore();
    if (this.ring.length > 0) {
      const line = 2 * density;
      c.strokeStyle = this.ring;
      c.lineWidth = line;
      c.strokeRect(line / 2, line / 2, this.w - line, this.h - line);
    }
  }

  build() {
    Canvas(this.ctx)
      .width('100%')
      .height('100%')
      .onReady(() => {
        this.ready = true;
        this.draw();
      })
      .onAreaChange((_old: Area, now: Area) => {
        this.w = Math.round(this.getUIContext().vp2px(now.width as number));
        this.h = Math.round(this.getUIContext().vp2px(now.height as number));
        this.draw();
      })
  }
}
