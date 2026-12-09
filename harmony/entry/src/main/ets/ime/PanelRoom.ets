// The panel's size: the keyboard at its bottom, the app's screen showing through above it but for the code's strip and a
// notice, which take touches there as the keyboard does.
import { inputMethodEngine } from '@kit.IMEKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { display, window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { KeyboardRoom, SceneBarLook, keyboardRoom } from 'libyoumo_ohos.so';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// where the system does not say, as tall as measured
const SYSTEM_ROW = 45;

@ObservedV2
export class PanelRoom {
  // px
  @Trace bar: number = 0;
  @Trace above: number = 0;
  // the system's row (🌐) over the panel's bottom
  @Trace below: number = 0;
  // turned, the system's buttons stand beside the keyboard
  @Trace left: number = 0;
  @Trace right: number = 0;
  @Trace density: number = 1;
  private look: SceneBarLook | undefined = undefined;
  private panel: inputMethodEngine.Panel | undefined = undefined;
  private fitted: string = '';
  // the fit asked for last: one still waiting for the system's row is of another screen
  private asked: number = 0;
  // where touches are the keyboard's, and what is over the app besides
  private keyboard: window.Rect | undefined = undefined;
  private floats: window.Rect[] = [];
  private told: string = '';

  private async systemRow(panel: inputMethodEngine.Panel, screen: display.Display): Promise<inputMethodEngine.SystemPanelInsets> {
    if (deviceInfo.sdkApiVersion >= 21) {
      try {
        return await panel.getSystemPanelCurrentInsets(screen.id);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'system row: %{public}s', JSON.stringify(e));
      }
    }
    return { left: 0, right: 0, bottom: Math.round(SYSTEM_ROW * screen.densityPixels) };
  }

  private room(wide: number, high: number): KeyboardRoom {
    return keyboardRoom(wide, high, this.below, this.density, this.look);
  }

  async fit(panel: inputMethodEngine.Panel): Promise<void> {
    this.panel = panel;
    const turn = ++this.asked;
    const screen = display.getDefaultDisplaySync();
    const system = await this.systemRow(panel, screen);
    const below = system.bottom;
    if (turn !== this.asked) {
      return;
    }
    this.density = screen.densityPixels;
    this.below = below;
    this.left = system.left;
    this.right = system.right;
    const short = Math.min(screen.width, screen.height);
    const long = Math.max(screen.width, screen.height);
    const upright = this.room(short, long);
    const turned = this.room(long, short);
    const now = screen.width > screen.height ? turned : upright;
    const fitted = JSON.stringify([screen.width, screen.height, below, upright, turned]);
    if (fitted === this.fitted) {
      return;
    }
    const rect = (r: KeyboardRoom, wide: number, high: number): window.Rect => {
      const height = r.keys + r.bar + r.above + below;
      return { left: 0, top: high - height, width: wide, height: height };
    };
    const keyboard = (r: KeyboardRoom, wide: number): window.Rect =>
      ({ left: 0, top: r.above, width: wide, height: r.keys + r.bar + below });
    try {
      panel.adjustPanelRect(inputMethodEngine.PanelFlag.FLG_FIXED, {
        portraitRect: rect(upright, short, long), portraitAvoidY: upright.above, portraitInputRegion: [keyboard(upright, short)],
        landscapeRect: rect(turned, long, short), landscapeAvoidY: turned.above, landscapeInputRegion: [keyboard(turned, long)]
      } as inputMethodEngine.EnhancedPanelRect);
      this.fitted = fitted;
    } catch (e) {
      // a keyboard with no room over it is better than none
      hilog.error(DOMAIN, TAG, 'panel rect: %{public}s', JSON.stringify(e));
      now.above = 0;
      await panel.resize(screen.width, now.keys + now.bar + below);
    }
    this.bar = now.bar;
    this.above = now.above;
    this.keyboard = keyboard(now, screen.width);
    // the system has the keyboard's alone now; what shows over the app says where it went only if it moved
    this.told = '[]';
    this.touchable(this.floats);
  }

  /** The theme's own heights, once it is read. */
  themed(look: SceneBarLook | undefined): void {
    this.look = look;
    this.refit();
  }

  refit(): void {
    if (this.panel !== undefined) {
      this.fit(this.panel).catch((e: Object) => hilog.error(DOMAIN, TAG, 'resize: %{public}s', JSON.stringify(e)));
    }
  }

  /** What is over the app now, in px of the panel. */
  touchable(floats: window.Rect[]): void {
    this.floats = floats;
    const told = JSON.stringify(floats);
    if (this.panel === undefined || this.keyboard === undefined || told === this.told) {
      return;
    }
    this.told = told;
    try {
      this.panel.updateRegion([this.keyboard].concat(floats));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'region: %{public}s', JSON.stringify(e));
    }
  }
}

export const PANEL_ROOM: PanelRoom = new PanelRoom();
