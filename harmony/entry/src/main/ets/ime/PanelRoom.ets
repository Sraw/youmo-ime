// The panel's size: the keyboard at its bottom, the app's screen showing through above it but for the code's strip and a
// notice, which take touches there as the keyboard does.
import { inputMethodEngine } from '@kit.IMEKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { display, window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BarText, codeStripDp, KeyboardRoom, SceneBarLook, SizeSettings, SystemRowLook, keyboardRoom } from 'libyoumo_ohos.so';
import { SizeStyle, SYSTEM_ROW } from '../common/SizeStyle';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** What the turned keyboard keeps clear of left and right, px: how far in the cutouts [rects] reach, each of the edge it is
 *  nearest; a top corner's is the top's, a bottom one's the side's. */
export function cutoutsBeside(rects: display.Rect[], wide: number, high: number): number[] {
  if (wide <= high) {
    return [0, 0];
  }
  let left = 0;
  let right = 0;
  for (const r of rects) {
    const end = wide - r.left - r.width;
    if (Math.min(r.left, end) < Math.min(r.top, high - r.top)) {
      if (r.left <= end) {
        left = Math.max(left, r.left + r.width);
      } else {
        right = Math.max(right, wide - r.left);
      }
    }
  }
  return [left, right];
}

function argb(color: number): string {
  return `#${(color >>> 0).toString(16).padStart(8, '0')}`;
}

@ObservedV2
export class PanelRoom {
  // px
  @Trace bar: number = 0;
  @Trace above: number = 0;
  // the system's row (🌐) over the panel's bottom
  @Trace below: number = 0;
  // turned, the system's buttons stand beside the keyboard, or a cutout the keys keep clear of
  @Trace left: number = 0;
  @Trace right: number = 0;
  // turned with 横屏时铺到刘海下面, how far in a cutout reaches over the keys, vp: the side area keeps clear of it
  @Trace underLeft: number = 0;
  @Trace underRight: number = 0;
  @Trace density: number = 1;
  // 大小与样式: each side's padding and the bottom's, px
  @Trace side: number = 0;
  @Trace bottom: number = 0;
  @Trace compact: boolean = false;
  // 编码行 嵌在键盘里: its row over the bar, px, the bottom of above
  @Trace code: number = 0;
  // 工具栏占满编码行
  @Trace toolbarFills: boolean = false;
  // the system's row, as the theme has it (Android's NavigationBarManager)
  @Trace row: SystemRowLook | undefined = undefined;
  private rowDrawn: string = '';
  // 横屏时铺到刘海下面
  private underCutout: boolean = false;
  private codeRow: string = 'Floating';
  private letters: string = '';
  // 候选字号, 候选词注音 and 首选词加底色, which the bar reads too
  text: BarText = { textSp: 20, reading: 'Off' };
  block: boolean = false;
  private look: SceneBarLook | undefined = undefined;
  private sizes: SizeSettings | undefined = undefined;
  private panel: inputMethodEngine.Panel | undefined = undefined;
  private fitted: string = '';
  // the fit asked for last: one still waiting for the system's row is of another screen
  private asked: number = 0;
  // where touches are the keyboard's, and what is over the app besides
  private keyboard: window.Rect | undefined = undefined;
  private floats: window.Rect[] = [];
  private told: string = '';
  // a pet standing over the app: the room it needs over the keyboard, and its box there that takes touches
  private petRoom: number = 0;
  private petBox: window.Rect | undefined = undefined;
  // floating (KeyboardStyle): the panel its own size, nothing of the docked keyboard's room shown
  private afloat: boolean = false;
  // floating, the page is its frame at this px across the panel: what is over the app moves with it
  private shift: number = 0;
  // the docked keyboard's strip (始终显示悬浮条) in px: the keys keep their height, the keyboard is that much taller
  handle: number = 0;
  // the docked keyboard's keys in px, which the floating one is sized from
  dockedKeys: number = 0;
  // the system's row and gesture bar at the screen's bottom, which the floating keyboard stays above
  system: number = 0;
  // the hardware keyboard's window has the panel: no fit sizes it as the touch keyboard till it gives it back (forget)
  held: boolean = false;
  // the floating keyboard sized again, as the bar's or the keys' heights may have changed
  refloat: () => void = () => {};
  // the system's row under the docked keyboard, vp, as the system says it, upright or turned
  rowTold: (turned: boolean, vp: number) => void = () => {};

  // no system to ask, or it did not answer: SYSTEM_ROW
  private guessed: boolean = false;

  private async systemRow(panel: inputMethodEngine.Panel, screen: display.Display): Promise<inputMethodEngine.SystemPanelInsets> {
    this.guessed = false;
    if (deviceInfo.sdkApiVersion >= 21) {
      try {
        return await panel.getSystemPanelCurrentInsets(screen.id);
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'system row: %{public}s', JSON.stringify(e));
      }
    }
    this.guessed = true;
    return { left: 0, right: 0, bottom: Math.round(SYSTEM_ROW * screen.densityPixels) };
  }

  // turned, how far in the cutouts reach (KeyboardArea.cutoutsTurned)
  private async cutouts(screen: display.Display): Promise<number[]> {
    try {
      const cut = await screen.getCutoutInfo();
      return cutoutsBeside(cut.boundingRects, screen.width, screen.height);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'cutout: %{public}s', JSON.stringify(e));
      return [0, 0];
    }
  }

  /** The theme's look of the system's row; floating, the row is the system's over the app. */
  rowLook(look: SystemRowLook | undefined): void {
    // before API 22 the buttons keep the system's colours, made for a keyboard's ground, not for navbar's
    this.row = look === undefined || deviceInfo.sdkApiVersion >= 22 ? look :
      { ground: look.underKeys, underKeys: look.underKeys, darkButtons: look.darkButtons };
    this.colorRow();
  }

  private async colorRow(): Promise<void> {
    const look = this.afloat ? undefined : this.row;
    const fill = look === undefined ? undefined : look.darkButtons ? '#ff000000' : '#ffffffff';
    const ground = look === undefined ? undefined : argb(look.ground);
    const drawn = `${fill} ${ground}`;
    if (this.panel === undefined || this.held || deviceInfo.sdkApiVersion < 22 || drawn === this.rowDrawn) {
      return;
    }
    this.rowDrawn = drawn;
    try {
      await this.panel.setSystemPanelButtonColor(fill, ground);
      hilog.info(DOMAIN, TAG, 'system row drawn: %{public}s', drawn);
    } catch (e) {
      this.rowDrawn = '';
      hilog.warn(DOMAIN, TAG, 'system row: %{public}s', JSON.stringify(e));
    }
  }

  private room(wide: number, high: number): KeyboardRoom {
    return keyboardRoom(wide, high, this.below, this.density, this.look, this.sizes, this.handle);
  }

  async fit(panel: inputMethodEngine.Panel): Promise<void> {
    this.panel = panel;
    const turn = ++this.asked;
    if (this.held) {
      return;
    }
    const screen = display.getDefaultDisplaySync();
    const system = await this.systemRow(panel, screen);
    const cut = await this.cutouts(screen);
    const beside = this.underCutout ? [0, 0] : cut;
    const below = system.bottom;
    if (turn !== this.asked || this.held) {
      return;
    }
    this.density = screen.densityPixels;
    this.below = below;
    this.left = Math.max(system.left, beside[0]);
    this.right = Math.max(system.right, beside[1]);
    this.underLeft = this.underCutout ? Math.ceil(Math.max(0, cut[0] - system.left) / this.density) : 0;
    this.underRight = this.underCutout ? Math.ceil(Math.max(0, cut[1] - system.right) / this.density) : 0;
    this.colorRow();
    const short = Math.min(screen.width, screen.height);
    const long = Math.max(screen.width, screen.height);
    const upright = this.room(short, long);
    const turned = this.room(long, short);
    [upright, turned].forEach((r: KeyboardRoom, i: number) => this.raised(r, i === 0 ? long : short));
    const now = screen.width > screen.height ? turned : upright;
    this.dockedKeys = now.keys;
    if (this.afloat) {
      this.bar = now.bar;
      // the notice's and the code strip's band stays over it
      this.above = now.above;
      this.below = 0;
      this.left = 0;
      this.right = 0;
      this.refloat();
      return;
    }
    // a floating panel is told none
    this.system = below;
    if (!this.guessed) {
      this.rowTold(screen.width > screen.height, Math.round(below / this.density));
    }
    const fitted = JSON.stringify([screen.width, screen.height, below, upright, turned, this.handle]);
    if (fitted === this.fitted) {
      return;
    }
    const rect = (r: KeyboardRoom, wide: number, high: number): window.Rect => {
      const height = r.keys + r.bar + r.above + r.bottom + this.handle + below;
      return { left: 0, top: high - height, width: wide, height: height };
    };
    const keyboard = (r: KeyboardRoom, wide: number): window.Rect =>
      ({ left: 0, top: r.above - r.code, width: wide, height: r.code + r.keys + r.bar + r.bottom + this.handle + below });
    try {
      panel.adjustPanelRect(inputMethodEngine.PanelFlag.FLG_FIXED, {
        portraitRect: rect(upright, short, long), portraitAvoidY: upright.above - upright.code,
        portraitInputRegion: [keyboard(upright, short)],
        landscapeRect: rect(turned, long, short), landscapeAvoidY: turned.above - turned.code,
        landscapeInputRegion: [keyboard(turned, long)]
      } as inputMethodEngine.EnhancedPanelRect);
      this.fitted = fitted;
    } catch (e) {
      // a keyboard with no room over it is better than none
      hilog.error(DOMAIN, TAG, 'panel rect: %{public}s', JSON.stringify(e));
      now.above = now.code;
      await panel.resize(screen.width, now.code + now.keys + now.bar + now.bottom + this.handle + below);
    }
    this.bar = now.bar;
    this.side = now.side;
    this.bottom = now.bottom;
    this.compact = now.compact;
    this.code = now.code;
    this.above = now.above;
    this.keyboard = keyboard(now, screen.width);
    // the system has the keyboard's alone now; what shows over the app says where it went only if it moved
    this.told = '[]';
    this.touchable(this.floats);
  }

  // the room over the keyboard at least what a pet standing there needs, within the screen
  private raised(r: KeyboardRoom, high: number): void {
    const most = high - r.keys - r.bar - r.bottom - this.handle - this.below;
    r.above = Math.max(r.above, Math.min(this.petRoom + r.code, most));
  }

  /** A pet standing over the app needs [px] over the keyboard: the panel refitted when that changed. */
  petNeeds(px: number): void {
    if (px !== this.petRoom) {
      this.petRoom = px;
      this.refit();
    }
  }

  /** The pet's box over the app that takes touches, px of the panel; none: it takes none there. */
  petTakes(box: window.Rect | undefined): void {
    if (JSON.stringify(box) !== JSON.stringify(this.petBox)) {
      this.petBox = box;
      this.told = '';
      this.touchable(this.floats);
    }
  }

  /** The panel was sized by another (the hardware keyboard's window): the next fit sizes it again. */
  forget(): void {
    this.fitted = '';
    this.rowDrawn = '';
  }

  /** Floating or docked again: the next fit sizes it anew. */
  float(on: boolean): void {
    this.afloat = on;
    this.colorRow();
    this.shift = 0;
    this.fitted = '';
    this.told = '';
  }

  /** Floating at w by h px under its band, [left] px across: the touches there its own, and what is over the app. */
  floated(left: number, w: number, h: number): void {
    const was = this.keyboard;
    this.keyboard = { left: left, top: this.above, width: w, height: h };
    this.shift = left;
    if (was !== undefined && JSON.stringify(was) === JSON.stringify(this.keyboard)) {
      return;
    }
    this.told = '';
    this.touchable(this.floats);
  }

  /** The theme's own heights, once it is read. */
  themed(look: SceneBarLook | undefined): void {
    this.look = look;
    this.refit();
  }

  /** 大小与样式 as read: the panel refitted when they changed. */
  sized(s: SizeStyle, reading: string): void {
    this.text = { textSp: s.candidateTextSp, reading: reading, count: s.candidateBarCount };
    this.block = s.candidateFirstBlock;
    this.codeRow = s.codeRow;
    this.toolbarFills = s.toolbarFills;
    const sizes: SizeSettings = {
      heightFollow: s.heightFollow, height: s.height, sideFollow: s.sideFollow, side: s.side,
      bottomFollow: s.bottomFollow, bottom: s.bottom.slice(0, 2), bottomFlush: s.bottom[2] === 1, bottomOver: s.bottomOver, text: this.text,
      codeDp: this.codeDp()
    };
    if (JSON.stringify(sizes) !== JSON.stringify(this.sizes) || s.underCutout !== this.underCutout) {
      this.sizes = sizes;
      this.underCutout = s.underCutout;
      this.refit();
    }
  }

  /** The keyboard shown (boardShown's): the code row in the keyboard is as tall as its kind of keyboard has it. */
  coded(letters: string): void {
    this.letters = letters;
    const dp = this.codeDp();
    if (this.sizes !== undefined && this.sizes.codeDp !== dp) {
      this.sizes.codeDp = dp;
      this.refit();
    }
  }

  private codeDp(): number | undefined {
    return this.codeRow === 'Embedded' ? codeStripDp(this.letters) : undefined;
  }

  refit(): void {
    if (this.panel !== undefined) {
      this.fit(this.panel).catch((e: Object) => hilog.error(DOMAIN, TAG, 'resize: %{public}s', JSON.stringify(e)));
    }
  }

  /** What is over the app now, in px of the panel. */
  touchable(floats: window.Rect[]): void {
    this.floats = floats;
    const told = JSON.stringify([this.shift, floats]);
    if (this.panel === undefined || this.keyboard === undefined || told === this.told) {
      return;
    }
    this.told = told;
    try {
      // the system takes four rectangles at most: the one around the pet's cells, not the cells
      const over = floats.concat(this.petBox === undefined ? [] : [this.petBox]);
      this.panel.updateRegion([this.keyboard].concat(over.map((f: window.Rect): window.Rect =>
        ({ left: f.left + this.shift, top: f.top, width: f.width, height: f.height }))));
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'region: %{public}s', JSON.stringify(e));
    }
  }
}

export const PANEL_ROOM: PanelRoom = new PanelRoom();
