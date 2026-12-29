import { SceneLayout, SceneMeasurer, SceneTheme } from 'libyoumo_ohos.so';
import { Built } from './SceneBytes';

/** [of] in one order: the engine's maps come in another each time, and a scene is known by its env's text. */
export function inOrder(of: Record<string, string>): Record<string, string> {
  const out: Record<string, string> = {};
  Object.keys(of).sort().forEach((k: string) => out[k] = of[k]);
  return out;
}

class Kept {
  readonly theme: SceneTheme;
  readonly layout: SceneLayout;
  readonly measurer: SceneMeasurer;
  readonly env: string;
  readonly built: Built;

  constructor(theme: SceneTheme, layout: SceneLayout, measurer: SceneMeasurer, env: string, built: Built) {
    this.theme = theme;
    this.layout = layout;
    this.measurer = measurer;
    this.env = env;
    this.built = built;
  }
}

/**
 * The last few scenes built, as Android's SceneBoard: typing goes back and forth between two or three (something typed or
 * nothing, Shift). A scene is made of its theme, its layout, its measurer's fonts and its env's text and of nothing else:
 * anything else drawn of has to be in the env.
 */
export class KeptScenes {
  private static readonly MOST: number = 4;
  private kept: Kept[] = [];

  built(theme: SceneTheme, layout: SceneLayout, measurer: SceneMeasurer, env: string, build: () => Built): Built {
    const at = this.kept.findIndex((k: Kept) => k.theme === theme && k.layout === layout && k.measurer === measurer && k.env === env);
    if (at >= 0) {
      const k = this.kept.splice(at, 1)[0];
      this.kept.push(k);
      return k.built;
    }
    const built = build();
    if (built.scene !== undefined) {
      this.kept.push(new Kept(theme, layout, measurer, env, built));
      if (this.kept.length > KeptScenes.MOST) {
        this.kept.shift();
      }
    }
    return built;
  }

  clear(): void {
    this.kept = [];
  }

  /** How many, for the tests. */
  get count(): number {
    return this.kept.length;
  }
}

/** The keyboard's: the service lets go of them as memory runs short. */
export const SCENES: KeptScenes = new KeptScenes();
