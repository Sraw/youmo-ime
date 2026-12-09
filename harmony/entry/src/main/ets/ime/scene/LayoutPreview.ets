// A layout drawn by the engine as a preview, as Android's LayoutBoards: a touch does nothing.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { LayoutCell, SceneLayout, SceneMeasurer, SceneTheme } from 'libyoumo_ohos.so';
import { buildScene, Lacking } from './SceneBytes';
import { css, IconData, measured, NoAssets, PaintAssets, ScenePainter } from './ScenePainter';

const NINE_SIDE: string[] = [',', '.', '?', '!'];
const NUMBER_SIDE: string[] = ['+', '-', '*', '/'];

// the env JSON's fields a preview sets (SceneEnvJson's names)
class PreviewInput {
  ime: string = 'pinyin';
  pad: string | undefined;

  constructor(pad: string | undefined) {
    this.pad = pad;
  }
}

class PreviewTexts {
  imeName: string = '拼音';
  back: string = '返回';
  returnIcon: string = 'enter';
  returnLabel: string = '回车';
}

class PreviewItem {
  text: string;

  constructor(text: string) {
    this.text = text;
  }
}

class PreviewEnv {
  width: number;
  height: number;
  density: number;
  dark: boolean;
  input: PreviewInput;
  texts: PreviewTexts = new PreviewTexts();
  marks: Object | undefined;
  scrollItems: Record<string, PreviewItem[]> = {
    'nine': NINE_SIDE.map((t: string) => new PreviewItem(t)), 'number': NUMBER_SIDE.map((t: string) => new PreviewItem(t))
  };

  constructor(width: number, height: number, density: number, dark: boolean, pad: string | undefined, marks: Object | undefined) {
    this.width = width;
    this.height = height;
    this.density = density;
    this.dark = dark;
    this.input = new PreviewInput(pad);
    this.marks = marks;
  }
}

@ComponentV2
export struct LayoutPreview {
  @Param @Require layout: SceneLayout;
  @Param family: string = 'letters';
  @Param @Require theme: SceneTheme;
  @Param dark: boolean = false;
  @Param @Require icons: Map<string, IconData>;
  // an imported theme's fonts, icons and pictures
  @Param assets: PaintAssets = new NoAssets();
  private readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  private ready: boolean = false;
  private w: number = 0;
  private h: number = 0;

  @Monitor('layout', 'theme')
  draw(): void {
    if (!this.ready || this.w <= 0 || this.h <= 0) {
      return;
    }
    this.ctx.clearRect(0, 0, this.w, this.h);
    this.ctx.fillStyle = css(this.theme.colors()['background'] ?? 0);
    this.ctx.fillRect(0, 0, this.w, this.h);
    try {
      const marks = this.layout.marks({});
      const density = this.getUIContext().vp2px(1);
      const env = new PreviewEnv(this.w, this.h, density, this.dark, this.family === 'number' ? 'full' : undefined,
        marks === null ? undefined : JSON.parse(marks) as Object);
      const scene = buildScene(this.theme, this.layout, JSON.stringify(env), new SceneMeasurer(),
        (t: Lacking) => measured(this.ctx, t, this.assets.family(t.font))).scene;
      if (scene === undefined) {
        return;
      }
      const painter = new ScenePainter(this.ctx, this.icons, density);
      painter.assets = this.assets;
      painter.width = this.w;
      painter.height = this.h;
      painter.pictureHeight = this.h;
      painter.drawAll(scene.base);
      scene.keys.forEach((k) => painter.drawAll(k.ops(false)));
      scene.slots.forEach((s) => painter.drawAll(s.ops));
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'layout preview: %{public}s', (e as Error).message);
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

// a card's keys in the theme's colours, nothing on them
@ComponentV2
export struct LayoutThumbnail {
  @Param @Require cells: LayoutCell[];
  @Param @Require colors: Record<string, number>;
  private readonly ctx: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  @Monitor('cells', 'colors')
  draw(): void {
    const w = this.ctx.width;
    const h = this.ctx.height;
    const names: Record<string, string> = { 'letter': 'key', 'space': 'spaceBar', 'enter': 'accentKey' };
    this.ctx.fillStyle = css(this.colors['background'] ?? 0);
    this.ctx.fillRect(0, 0, w, h);
    this.cells.forEach((c: LayoutCell) => {
      this.ctx.fillStyle = css(this.colors[names[c.kind] ?? 'altKey'] ?? 0);
      this.ctx.fillRect(c.left * w + 1, c.top * h + 1, (c.right - c.left) * w - 2, (c.bottom - c.top) * h - 2);
    });
  }

  build() {
    Canvas(this.ctx).width('100%').height('100%').onReady(() => this.draw())
  }
}
