import { describe, expect, it } from '@ohos/hypium';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_KEYS, PAGE_WIDTH } from './PageKeys';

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
    // a fold changes the screen's density and leaves the keys' size in vp: the scene is built at the new one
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
  });
}
