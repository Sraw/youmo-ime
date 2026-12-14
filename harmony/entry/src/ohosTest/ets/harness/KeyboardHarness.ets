// The keyboard's keys with no page: KeyboardActs builds the board's scene from the HAP's own layouts and theme, and a
// tap goes in as a finger at a key's centre, through the same Rust touch rules, on the virtual clock.
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { SceneSize, SceneTheme, TouchAct } from 'libyoumo_ohos.so';
import { ActsView, KeyboardActs, textOf } from '../../../main/ets/ime/KeyboardActs';
import { KeyNode, Lacking, Scene } from '../../../main/ets/ime/scene/SceneBytes';
import { FAMILY, measured } from '../../../main/ets/ime/scene/ScenePainter';
import { Clock, KeyClock } from '../../../main/ets/ime/Touches';
import { present } from './Strict';
import { VirtualClock } from './VirtualClock';

// the HAP's built-in theme, as Typing.drawnTheme starts
const THEME = 'scene/pixel.xml';
const MEASURE_PX = 512;

/** What the page would draw, kept to be read. */
class PageRecord implements ActsView {
  builds: number = 0;
  picker: string[] = [];
  readonly acts: string[] = [];
  private readonly ctx: OffscreenCanvasRenderingContext2D =
    new OffscreenCanvasRenderingContext2D(MEASURE_PX, MEASURE_PX, new RenderingContextSettings(true));

  built: (scene: Scene) => void = () => {
    this.builds++;
  };
  draw: () => void = () => {};
  drawPops: () => void = () => {};
  clearPop: () => void = () => {};
  trail: (line: number[]) => void = () => {};
  pick: (rows: string[]) => void = (rows: string[]) => {
    this.picker = rows;
  };
  openSymbols: () => void = () => {};
  barHeight: () => number = () => 0;
  measure: (t: Lacking) => SceneSize = (t: Lacking) => measured(this.ctx, t, FAMILY);
  image: (file: string) => undefined = () => undefined;
  heard: (key: KeyNode, act: TouchAct) => void = (key: KeyNode, act: TouchAct) => {
    this.acts.push(`${act.kind} ${key.id}`);
  };
}

export class KeyboardHarness {
  readonly clock: VirtualClock = new VirtualClock();
  readonly view: PageRecord = new PageRecord();
  readonly acts: KeyboardActs;
  private readonly before: KeyClock;
  // finger ids, one per touch
  private finger: number = 0;

  private constructor() {
    this.before = Clock.current;
    Clock.current = this.clock;
    this.acts = new KeyboardActs(this.view);
  }

  /** The keys at [width] by [height] px and [density] (vp2px(1)), built once. */
  static open(width: number, height: number, density: number): KeyboardHarness {
    const h = new KeyboardHarness();
    const res = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager;
    h.acts.load(res);
    h.acts.start(density);
    h.acts.theme = new SceneTheme(textOf(res, THEME), false, {}, {}, undefined);
    h.acts.ready = true;
    h.resize(width, height);
    return h;
  }

  /** The keys' canvas at another size, as a fold or a turn lays it out. */
  resize(width: number, height: number): void {
    this.acts.pxWidth = width;
    this.acts.pxHeight = height;
    this.acts.rebuild();
  }

  scene(): Scene {
    return present(this.acts.scene, 'scene');
  }

  key(id: string): KeyNode {
    return present(this.scene().keys.find((k: KeyNode) => k.id === id), `key ${id}`);
  }

  /** A finger down at the key's centre and up after [holdMs]: the key Rust's rules land it on must be [id]. */
  tap(id: string, holdMs: number = 40): void {
    const b = this.key(id).hit.bounds;
    const x = (b.left + b.right) / 2;
    const y = (b.top + b.bottom) / 2;
    const fingers = present(this.acts.fingers, 'fingers');
    const heard = this.view.acts.length;
    const f = ++this.finger;
    this.acts.beforeDown(0);
    fingers.down({ id: f, x: x, y: y }, Clock.now(), [f]);
    this.clock.advance(holdMs);
    fingers.up({ id: f, x: x, y: y }, Clock.now());
    const landed = this.view.acts.slice(heard).filter((a: string) => a.startsWith('pressed ')).map((a: string) => a.substring(8));
    if (landed.length === 0 || landed.some((k: string) => k !== id)) {
      throw new Error(`harness: a tap on ${id} landed on ${landed.join(',') || 'no key'}`);
    }
  }

  close(): void {
    this.acts.fingers?.cancel();
    Clock.current = this.before;
  }
}
