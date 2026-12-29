// The keyboard at half its size as 大小与样式's settings leave it, Android's preview over that page: an empty bar, the keys,
// and the room at the sides and under them in the theme's background.
import { display } from '@kit.ArkUI';
import {
  boardSplits, codeStripDp, keyboardRoom, keyStyle, SceneLayout, SceneTheme, screenLandscape, SizeSettings
} from 'libyoumo_ohos.so';
import { INSETS } from '../../common/Look';
import { CANDIDATE_READING, optionIn } from '../../common/InputMethods';
import { Settings } from '../../common/Settings';
import { SYSTEM_ROW } from '../../common/SizeStyle';
import { BOARD_STYLES, styleKey, underKey } from '../../common/StyleSettings';
import { LayoutPreview, PreviewLook } from './LayoutPreview';
import { css, IconData, NoAssets, PaintAssets } from './ScenePainter';

const HALF = 0.5;

// vp as drawn
class Room {
  width: number = 0;
  bar: number = 0;
  left: number = 0;
  right: number = 0;
  keys: number = 0;
  bottom: number = 0;
  look: PreviewLook = new PreviewLook();
}

@ComponentV2
export struct SizePreview {
  @Param @Require layout: SceneLayout;
  @Param @Require theme: SceneTheme;
  @Param dark: boolean = false;
  @Param @Require icons: Map<string, IconData>;
  @Param assets: PaintAssets = new NoAssets();
  @Param @Require s: Settings;
  // 自己调's sliders as they are dragged, vp from the screen's edge; none: what is stored
  @Param tried: number[] | undefined = undefined;

  @Computed
  get room(): Room {
    const screen = display.getDefaultDisplaySync();
    const density = screen.densityPixels;
    const z = this.s.size;
    // as an array of its own: the native side refuses a state's proxy for one
    const tried = this.tried === undefined ? undefined : [this.tried[0], this.tried[1]];
    const sizes: SizeSettings = {
      heightFollow: z.heightFollow, height: z.height, sideFollow: z.sideFollow, side: z.side,
      bottomFollow: tried === undefined && z.bottomFollow, bottom: tried ?? z.bottom.slice(0, 2),
      bottomFlush: tried !== undefined || z.bottom[2] === 1, bottomOver: tried === undefined ? z.bottomOver : [-1, -1],
      text: { textSp: z.candidateTextSp, reading: optionIn(this.s.options, CANDIDATE_READING) },
      codeDp: z.codeRow === 'Embedded' ? codeStripDp('pinyin') : undefined
    };
    const turned = screen.width > screen.height;
    const row = this.s.systemRows[turned ? 1 : 0];
    const below = Math.round((row < 0 ? SYSTEM_ROW : row) * density);
    const k = keyboardRoom(screen.width, screen.height, below, density, this.theme.barLook([], z.candidateFirstBlock) ?? undefined, sizes);
    const drawn = (px: number): number => px / density * HALF;
    const wide = Math.floor(screen.width / density + 1e-6);
    const landscape = screenLandscape(wide, Math.floor(screen.height / density + 1e-6));
    const st = this.s.style;
    const r = new Room();
    r.width = drawn(screen.width);
    r.bar = drawn(k.bar + k.code);
    // a cutout beside the keys, as PanelRoom keeps them clear of it
    const clear = turned && !z.underCutout;
    r.left = drawn(k.side) + (clear ? INSETS.left * HALF : 0);
    r.right = drawn(k.side) + (clear ? INSETS.right * HALF : 0);
    r.keys = drawn(k.keys);
    r.bottom = drawn(k.bottom + below);
    r.look.compact = k.compact;
    r.look.split = boardSplits({ style: st.text(styleKey(landscape)), under: st.text(underKey(landscape)) }, landscape, wide,
      st.text(BOARD_STYLES), 'qwerty');
    r.look.keyStyle = keyStyle(z.keyBorder, z.keyHSpacing, z.keyVSpacing, z.keyRadius);
    r.look.zoom = HALF;
    return r;
  }

  build() {
    Column() {
      LayoutPreview({
        layout: this.layout, theme: this.theme, dark: this.dark, icons: this.icons, assets: this.assets, look: this.room.look
      })
        .width(this.room.width - this.room.left - this.room.right)
        .height(this.room.keys)
    }
    .width(this.room.width)
    .padding({ left: this.room.left, right: this.room.right, top: this.room.bar, bottom: this.room.bottom })
    .backgroundColor(css(this.theme.colors()['background'] ?? 0))
    .borderRadius(8)
    .clip(true)
    .hitTestBehavior(HitTestMode.None)
    .accessibilityGroup(true)
    .accessibilityText('键盘预览')
    .id('size-preview')
  }
}
