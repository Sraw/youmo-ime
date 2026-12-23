import { describe, expect, it } from '@ohos/hypium';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_KEYS, PAGE_WIDTH } from './PageKeys';
import { KeyboardStyle, STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';

// the screen at [vp], width and height
class ScreenAt extends KeyboardStyle {
  private readonly vp: number[];

  constructor(vp: number[]) {
    super();
    this.vp = vp;
  }

  protected screenVp(): number[] {
    return this.vp;
  }
}

function boxes(h: KeyboardHarness): string[] {
  return h.scene().keys.map((k: KeyNode) => {
    const b = k.hit.bounds;
    return `${k.id}=${Math.round(b.left)},${Math.round(b.top)},${Math.round(b.right)},${Math.round(b.bottom)}`;
  });
}

export default function keyboardActsTest() {
  describe('KeyboardActs', () => {
    // the keys built with no page are those the keyboard's page built on the emulator, box for box
    it('sceneIsThePages', 0, async () => harnessCase('KeyboardActs/sceneIsThePages', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const built = boxes(h);
      h.close();
      expect(built.length).assertEqual(PAGE_KEYS.length);
      expect(built.join(' ')).assertEqual(PAGE_KEYS.join(' '));
    }));
    it('tapLandsOnTheSceneKey', 0, async () => harnessCase('KeyboardActs/tapLandsOnTheSceneKey', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      let missed = '';
      try {
        h.tap('nowhere');
      } catch (e) {
        missed = (e as Error).message;
      }
      const pressed = h.view.acts.filter((a: string) => a.startsWith('pressed ')).length;
      h.close();
      expect(missed).assertEqual('harness: no key nowhere to read');
      expect(pressed).assertEqual(0);
    }));
    // TextKeyboard.switchCapsState through the scene's own Shift: once, then off
    it('shiftTapsThroughTheScene', 0, async () => harnessCase('KeyboardActs/shiftTapsThroughTheScene', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      h.tap('shift');
      const once = h.acts.shift;
      // apart, not Shift's double tap
      h.clock.advance(1000);
      h.tap('shift');
      const off = h.acts.shift;
      h.close();
      expect(once).assertEqual('once');
      expect(off).assertEqual('none');
    }));
    // a fold lays the keys out anew at the other screen's size, the board as it was
    it('resizeBuildsAnew', 0, async () => harnessCase('KeyboardActs/resizeBuildsAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const builds = h.view.builds;
      const narrow = h.key('q').hit.bounds.right;
      h.resize(PAGE_WIDTH * 2, PAGE_HEIGHT);
      const wide = h.key('q').hit.bounds.right;
      h.close();
      expect(h.view.builds).assertEqual(builds + 1);
      expect(wide > narrow).assertTrue();
    }));
    // 悬浮键盘's width and place are kept by the style's shape: an unfolded foldable upright, wider than 600 vp and no
    // wider than high, is 横屏's (Android's FloatingStore), so a resize's width is the one placed after it
    // @Uat("LS-77")
    it('floatingKeysAreTheStylesShape', 0, async () => harnessCase('KeyboardActs/floatingKeysAreTheStylesShape', () => {
      const refloat = PANEL_ROOM.refloat;
      let keys: string[] = [];
      // put back whatever happens: a later case reads it
      try {
        keys = [[673, 841], [337, 841], [851, 393]].map((vp: number[]) => new ScreenAt(vp).floatKeys().join(' '));
      } finally {
        PANEL_ROOM.refloat = refloat;
      }
      expect(keys[0]).assertEqual('floating_landscape_width_dp floating_landscape_x floating_landscape_y');
      expect(keys[1]).assertEqual('floating_portrait_width_dp floating_portrait_x floating_portrait_y');
      expect(keys[2]).assertEqual(keys[0]);
    }));
    // a fold changes the screen's density and leaves the keys' size in vp: the scene is built at the new one
    // @Uat("LS-75")
    it('densityChangeBuildsAnew', 0, async () => harnessCase('KeyboardActs/densityChangeBuildsAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const builds = h.view.builds;
      const face = h.key('q').shape.bounds;
      const was = face.right - face.left;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY * 2);
      const now = h.key('q').shape.bounds;
      h.tap('q');
      h.close();
      expect(h.view.builds).assertEqual(builds + 1);
      expect(h.acts.px(10)).assertEqual(Math.floor(10 * PAGE_DENSITY * 2));
      expect(now.right - now.left < was).assertTrue();
    }));
    // the touches' slop and hold are px of the density they were made at: a fold's new one makes them anew
    // @Uat("LS-75")
    it('densityChangeMakesTheTouchesAnew', 0, async () => harnessCase('KeyboardActs/densityChangeMakesTheTouchesAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const was = h.acts.fingers;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const same = h.acts.fingers === was;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY * 2);
      const made = h.acts.fingers !== was;
      h.tap('w');
      h.close();
      expect(same).assertTrue();
      expect(made).assertTrue();
    }));
    // a fold under a finger: it lets go as the system's cancel, so the key it was on types nothing
    // @Uat("LS-74", "LS-62")
    it('foldLetsGoOfTheFinger', 0, async () => harnessCase('KeyboardActs/foldLetsGoOfTheFinger', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const b = h.key('q').hit.bounds;
      const fingers = h.acts.fingers!;
      const heard = h.view.acts.length;
      h.acts.beforeDown(0);
      fingers.down({ id: 1, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, h.clock.now(), [1]);
      h.clock.advance(40);
      h.acts.resized();
      fingers.up({ id: 1, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, h.clock.now());
      const after = h.view.acts.slice(heard);
      h.close();
      expect(after.includes('click q')).assertFalse();
    }));
    // 分体 as Android's: the letters split in halves by the scene, another board whole for the page to dock
    // @Uat("LS-68")
    it('splitLettersInHalvesOthersDock', 0, async () => harnessCase('KeyboardActs/splitLettersInHalvesOthersDock', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH * 2, PAGE_HEIGHT, PAGE_DENSITY);
      const whole = h.key('y').hit.bounds.left - h.key('t').hit.bounds.right;
      STYLE.splits = true;
      try {
        h.acts.rebuild();
        const gap = h.key('y').hit.bounds.left - h.key('t').hit.bounds.right;
        const letters = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('Letters')}`;
        h.acts.board = 'Nine';
        h.acts.rebuild();
        const nine = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('OtherLayout')}`;
        h.acts.board = 'Number';
        const number = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('OtherLayout')}`;
        const panels = `${h.acts.splitWindow(true, false, false)} ${h.acts.splitWindow(false, true, false)} ${h.acts.splitWindow(false, false, true)}`;
        h.close();
        expect(gap > whole + 100).assertTrue();
        expect(letters).assertEqual('Letters false');
        expect(nine).assertEqual('OtherLayout true');
        expect(number).assertEqual('OtherLayout false');
        expect(panels).assertEqual('ExpandedCandidates Clipboard Other');
      } finally {
        STYLE.splits = false;
      }
    }));
  });
}
