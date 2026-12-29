// A theme drawn in the app as the keyboard draws it, before it is taken (iOS's ThemeDrawing.tryAll): where the
// system's text or image code dies on a crafted font or image, the app dies here, before the theme is the user's.
import { display, FrameCallback, UIContext } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { KeyList, SceneLayout, SceneMeasurer, scenePopup, scenePreview, SceneSize, SceneTheme, ThemeTrial,
  themeTrialBubbles, themeTrials, themeVersions } from 'libyoumo_ohos.so';
import { askPopup, buildScene, Lacking, Scene } from '../ime/scene/SceneBytes';
import { IconData, measured, ScenePainter } from '../ime/scene/ScenePainter';
import { ThemeFiles } from '../ime/scene/ThemeFiles';
import { listsToDraw, otherWork } from './TrialLists';

// the keyboard's, in the HAP's rawfile (KeyboardPage's LAYOUTS and FRAGMENTS for these boards)
const FRAGMENTS: string[] = ['grouped-bottom'];
// a phone's keyboard in vp, upright and turned
const HEIGHT = 230;
const TURNED_HEIGHT = 180;
// as long as the keyboard waits before it counts a theme drawn (KeyboardPage's THEME_FRAME_MS)
const FRAME_MS = 100;

interface TrialSize {
  width: number;
  height: number;
}

class AfterFrame extends FrameCallback {
  private readonly then: () => void;

  constructor(then: () => void) {
    super();
    this.then = then;
  }

  onFrame(_time: number): void {
    this.then();
  }
}

// a render of what was drawn: the system's code runs on the render thread, after the commands were recorded
function rendered(ui: UIContext): Promise<void> {
  return new Promise<void>((done: () => void) => ui.postDelayedFrameCallback(new AfterFrame(done), FRAME_MS));
}

// as long as the drawing keeps the page from answering at a time: a frame
const TURN_MS = 16;

class Trial {
  private readonly theme: SceneTheme;
  private readonly painter: ScenePainter;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly files: ThemeFiles;
  private readonly measurer: SceneMeasurer = new SceneMeasurer();

  constructor(theme: SceneTheme, ctx: CanvasRenderingContext2D, icons: Map<string, IconData>, density: number,
    files: ThemeFiles) {
    this.theme = theme;
    this.ctx = ctx;
    this.files = files;
    this.painter = new ScenePainter(ctx, icons, density);
    this.painter.assets = files;
  }

  private since: number = Date.now();

  // the page answers between the boards and lists, once a frame's time has gone into them
  private async turn(): Promise<void> {
    if (Date.now() - this.since >= TURN_MS) {
      await otherWork();
      this.since = Date.now();
    }
  }

  private measure(t: Lacking): SceneSize {
    return measured(this.ctx, t, this.files.family(t.font));
  }

  private paint(scene: Scene, pressed: boolean): void {
    this.painter.drawAll(scene.base);
    scene.keys.forEach((k) => this.painter.drawAll(k.ops(pressed)));
    scene.slots.forEach((s) => this.painter.drawAll(s.ops));
  }

  private popup(ask: () => ArrayBuffer): Scene | undefined {
    return askPopup(ask, this.measurer, (t: Lacking) => this.measure(t)).scene;
  }

  // false where the keyboard would refuse it and fall back
  async board(layout: SceneLayout, t: ThemeTrial): Promise<boolean> {
    await this.turn();
    const size = JSON.parse(t.env) as TrialSize;
    const scene = buildScene(this.theme, layout, t.env, this.measurer, (l: Lacking) => this.measure(l)).scene;
    if (scene === undefined) {
      return false;
    }
    this.painter.width = size.width;
    this.painter.height = size.height;
    this.painter.pictureHeight = size.height;
    this.paint(scene, t.pressed);
    if (!t.lists) {
      return true;
    }
    for (const items of listsToDraw((caps: boolean, semicolon: boolean) =>
      layout.keyLists(caps, semicolon).map((l: KeyList) => l.items))) {
      await this.turn();
      const row = items.map((_x: string, i: number) => i);
      const s = this.popup(() => scenePopup(this.theme, t.env, this.measurer, items, [row], 100, 120, 60, 0));
      if (s === undefined) {
        return false;
      }
      this.paint(s, false);
    }
    return true;
  }

  bubble(env: string, text: string): boolean {
    const s = this.popup(() => scenePreview(this.theme, env, this.measurer, text, 100, null));
    if (s !== undefined) {
      this.paint(s, false);
    }
    return s !== undefined;
  }
}

/**
 * Whether the theme in [dir] draws as the keyboard draws it, each of its versions: every board upright and turned,
 * held down, every Return, the long-press lists, the bubbles (youmo_themes::trial). [ctx]: a canvas's that is shown,
 * in px; [raw]: the HAP's rawfile text.
 */
export async function themeDraws(ui: UIContext, ctx: CanvasRenderingContext2D, raw: (path: string) => string,
  icons: Map<string, IconData>, dir: string): Promise<boolean> {
  const text = fileIo.readTextSync(`${dir}/theme.xml`);
  const versions = themeVersions(text);
  if (versions === null) {
    return false;
  }
  const fragments: Record<string, string> = {};
  FRAGMENTS.forEach((id: string) => fragments[id] = raw(`scene/${id}.xml`));
  const layouts: Map<string, SceneLayout> = new Map();
  const d = display.getDefaultDisplaySync();
  const density = ui.vp2px(1);
  const short = Math.min(d.width, d.height) / density;
  const long = Math.max(d.width, d.height) / density;
  const fonts = ui.getFont();
  const darks = [false, true].filter((dark: boolean) => dark ? versions.dark : versions.light);
  const started = Date.now();
  let drawn = 0;
  for (const dark of darks) {
    const theme = new SceneTheme(text, dark, {}, {}, dir);
    const files = new ThemeFiles(theme.fonts(), theme.icons(), (family: string, file: string) =>
      fonts.registerFont({ familyName: family, familySrc: `file://${file}` }));
    try {
      files.show(theme.picture());
      const trial = new Trial(theme, ctx, icons, density, files);
      const all = themeTrials(short, HEIGHT, long, TURNED_HEIGHT, density, dark);
      for (const t of all) {
        let layout = layouts.get(t.board);
        if (layout === undefined) {
          layout = new SceneLayout(raw(`scene/${t.board}.xml`), fragments);
          layouts.set(t.board, layout);
        }
        if (!await trial.board(layout, t)) {
          return false;
        }
        drawn++;
      }
      if (all.length > 0 && !themeTrialBubbles().every((b: string) => trial.bubble(all[0].env, b))) {
        return false;
      }
      await rendered(ui);
    } finally {
      ctx.clearRect(0, 0, ctx.width, ctx.height);
      files.release();
    }
  }
  hilog.info(0x5970, 'youmo', 'theme trial: %{public}d boards drawn in %{public}d ms', drawn, Date.now() - started);
  return true;
}
