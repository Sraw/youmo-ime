import { describe, expect, it } from '@ohos/hypium';
import { eased, KeyPressMotion } from '../main/ets/ime/KeyPressMotion';
import { Box, FillOp, KeyNode, KeyTime, PressMotion, ShadowOp, Shape, TextOp, TextShadow } from '../main/ets/ime/scene/SceneBytes';

// Android's KeyboardCanvasView.pressMoves: 85%, 4 px down over 80 ms; let go, back over a 600 ms linear fade
function key(id: string): KeyNode {
  const k = new KeyNode();
  k.id = id;
  k.bounds = new Box(0, 0, 100, 160);
  const m = new PressMotion();
  m.press = new KeyTime(80, 'linear');
  m.fade = new KeyTime(600, 'linear');
  m.scale = 0.85;
  m.sink = 4;
  k.press = m;
  return k;
}

export default function keyPressMotionTest() {
  describe('KeyPressMotion', () => {
    it('a_press_grows_in_over_its_time_and_the_release_fades_back', 0, () => {
      const w = key('w');
      const s = new KeyPressMotion(false);
      s.pressed(w, true, true, 10000);
      const half = s.at(w, 10040)!;
      expect(Math.abs(half.scale - 0.925) < 1e-9).assertTrue();
      expect(half.sink).assertEqual(2);
      expect(half.releasing).assertFalse();
      const down = s.at(w, 10100)!;
      expect(down.scale).assertEqual(0.85);
      expect(down.sink).assertEqual(4);
      s.pressed(w, false, true, 10200);
      const fading = s.at(w, 10350)!;
      expect(fading.releasing).assertTrue();
      expect(Math.abs(fading.alpha - 0.75) < 1e-9).assertTrue();
      expect(Math.abs(fading.scale - (0.85 + 0.15 * 0.25)) < 1e-9).assertTrue();
      expect(Math.abs(fading.sink - 3) < 1e-9).assertTrue();
      const rest = s.at(w, 10800)!;
      expect(rest.releasing).assertFalse();
      expect(rest.scale).assertEqual(1);
      expect(rest.sink).assertEqual(0);
    });

    it('a_press_within_the_last_ones_fade_moves_at_once_and_does_not_fade', 0, () => {
      const w = key('w');
      const e = key('e');
      const s = new KeyPressMotion(false);
      s.pressed(w, true, true, 10000);
      expect(s.pressed(w, false, true, 10100)).assertFalse();
      expect(s.pressed(e, true, true, 10300)).assertTrue();
      const at = s.at(e, 10300)!;
      expect(at.scale).assertEqual(0.85);
      expect(at.sink).assertEqual(4);
      // the other key's fade ended by the press
      expect(s.at(w, 10300)!.releasing).assertFalse();
      s.pressed(e, false, true, 10350);
      expect(s.at(e, 10350)!.releasing).assertFalse();
      expect(s.at(e, 10350)!.scale).assertEqual(1);
    });

    it('a_press_cutting_a_fade_short_jumps_to_place', 0, () => {
      const w = key('w');
      const s = new KeyPressMotion(false);
      s.pressed(w, true, true, 10000);
      s.pressed(w, false, true, 10100);
      // after the fade's time from the last press: not fast, but the fade still runs
      s.pressed(w, true, true, 10650);
      expect(s.at(w, 10650)!.scale).assertEqual(0.85);
      expect(s.at(w, 10650)!.releasing).assertFalse();
    });

    it('as_far_as_its_shadow_reaches_is_drawn_again', 0, () => {
      const w = key('w');
      expect(w.reach()).assertEqual(24);
      const far = key('e');
      // 16dp down and 16dp of blur at 3.5 px a dp
      far.faces.set('', [new ShadowOp(new Shape(new Box(0, 56, 100, 216), undefined, undefined), 56, 0)]);
      expect(far.reach() >= 56 + 56 * 1.74).assertTrue();
      const lit = new TextOp();
      lit.shadow = new TextShadow(0, 56, 56, 0);
      const text = key('r');
      text.faces.set('', [lit]);
      expect(text.reach() >= 56 + 56 * 1.74).assertTrue();
      const wide = key('t');
      wide.faces.set('', [new FillOp(new Shape(new Box(-60, 0, 100, 160), undefined, undefined), 0, undefined)]);
      expect(wide.drawnIn().left <= -60).assertTrue();
      far.press!.scale = 1.2;
      const s = new KeyPressMotion(false);
      const drawn: Box[] = [];
      s.redraw = (b: Box) => {
        drawn.push(b);
      };
      s.pressed(far, true, true, 10000);
      s.frame();
      expect(drawn.length).assertEqual(1);
      expect(drawn[0].bottom >= 160 + 16 + far.reach() * 1.2).assertTrue();
    });

    it('off_it_neither_scales_nor_sinks', 0, () => {
      const w = key('w');
      const s = new KeyPressMotion(false);
      s.pressed(w, true, false, 10000);
      expect(s.at(w, 10100)).assertUndefined();
      const plain = new KeyNode();
      plain.id = 'q';
      s.pressed(plain, true, true, 11000);
      expect(s.at(plain, 11000)).assertUndefined();
    });

    it('easings_are_androids_curves', 0, () => {
      expect(eased('linear', 0.3)).assertEqual(0.3);
      expect(eased('nameless', 0.3)).assertEqual(0.3);
      expect(eased('ease-in', 1)).assertEqual(1);
      // ease-in-out is symmetric; ease-in starts slower than linear
      expect(Math.abs(eased('ease-in-out', 0.5) - 0.5) < 1e-4).assertTrue();
      expect(eased('ease-in', 0.3) < 0.3).assertTrue();
      expect(eased('ease-out', 0.3) > 0.3).assertTrue();
    });
  });
}
