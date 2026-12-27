// A board of the page's beside the keys' own (the expanded candidates' side keys and filter bar, the wide side area): its
// canvas, its scene in the canvas's px, its painter and its fingers. What it shows and what its keys do is the page's.
import { LengthMetricsUnit } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { KeyTouches, TouchAct, TouchKey, TouchLive } from 'libyoumo_ohos.so';
import { KeyNode, Scene } from './scene/SceneBytes';
import { IconData, PaintAssets, ScenePainter } from './scene/ScenePainter';
import { Clock, KeyFingers } from './Touches';

export interface SmallBoardDoors {
  act: (key: KeyNode, act: TouchAct) => void;
  // under the keys, the canvas cleared, and over them
  under?: (painter: ScenePainter, scene: Scene) => void;
  over?: (painter: ScenePainter, scene: Scene) => void;
}

export class SmallBoard {
  readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  scene: Scene | undefined = undefined;
  // as laid out: a density's change alone, which no area change tells, makes the px anew
  vp: number[] = [0, 0];
  px: number[] = [0, 0];
  touches: KeyTouches | undefined = undefined;
  fingers: KeyFingers<KeyNode> | undefined = undefined;
  painter: ScenePainter | undefined = undefined;
  private pressed: KeyNode | undefined = undefined;
  private readonly doors: SmallBoardDoors;

  constructor(doors: SmallBoardDoors) {
    this.doors = doors;
  }

  get laidOut(): boolean {
    return this.px[0] > 0 && this.px[1] > 0;
  }

  paintsAt(density: number, icons: Map<string, IconData>, assets: PaintAssets): void {
    this.painter = new ScenePainter(this.ctx, icons, density);
    this.painter.assets = assets;
  }

  // the fingers have no keys until [shows]
  touchedAt(density: number, live: () => TouchLive, field: () => string): void {
    this.cancel();
    this.touches = new KeyTouches(density);
    this.fingers = new KeyFingers<KeyNode>(this.touches, Clock.current, {
      live: live,
      act: (key: KeyNode, act: TouchAct) => {
        if (act.kind === 'pressed') {
          this.pressed = act.n === 1 ? key : undefined;
        }
        this.doors.act(key, act);
      },
      board: () => {},
      field: field,
      // what failed can quote what was typed
      failed: (e: Object) => hilog.error(0x5970, 'youmo', 'touch: %{private}s', (e as Error).message),
      done: () => this.draw()
    });
  }

  shows(scene: Scene | undefined, specOf: (key: KeyNode) => TouchKey): void {
    this.scene = scene;
    const keys = scene?.keys ?? [];
    this.fingers?.keys(keys, keys.map(specOf));
  }

  draw(): void {
    const scene = this.scene;
    const painter = this.painter;
    if (scene === undefined || painter === undefined) {
      return;
    }
    painter.width = this.px[0];
    painter.height = this.px[1];
    this.ctx.clearRect(0, 0, this.px[0], this.px[1]);
    this.doors.under?.(painter, scene);
    for (const k of scene.keys) {
      painter.drawAll(k.ops(k === this.pressed));
    }
    this.doors.over?.(painter, scene);
  }

  cancel(): void {
    this.fingers?.cancel();
  }
}
