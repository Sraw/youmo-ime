// What the system does to the keyboard's one panel, seen through a panel that only notes it: the hardware keyboard's window, the
// floating grip and the pet; and the text panel's and the clipboard hint's taps.
import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { KeyEvent as InputKeyEvent } from '@kit.InputKit';
import { util } from '@kit.ArkTS';
import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { petSpotSet, SceneTheme } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { PET_SPOTS } from '../../../main/ets/common/FxSettings';
import { HARD_WINDOW, WINDOW_OFF } from '../../../main/ets/common/HardwareSettings';
import { barNow, CLIP_HINT, takeClipHint } from '../../../main/ets/ime/ClipWatch';
import { HARDWARE } from '../../../main/ets/ime/Hardware';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { PET } from '../../../main/ets/ime/Pet';
import { BAR_FOLD } from '../../../main/ets/ime/SumOffer';
import { EDITING } from '../../../main/ets/ime/TextEditPanel';

const READY_MS = 5000;
const KEY_N = 2030;
// a red square, 64 by 64
const SQUARE = 'iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAYklEQVR42u3QMREAAAgAoe9fWnN4MlCApuazBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAgPsWQ4jh0jwfLk0AAAAASUVORK5CYII=';

class FakePanel {
  page: string = '';
  up: boolean = false;
  readonly calls: string[] = [];

  changeFlag(_flag: inputMethodEngine.PanelFlag): void {
  }

  async setUiContent(page: string): Promise<void> {
    this.page = page;
  }

  async show(): Promise<void> {
    this.up = true;
    this.calls.push('show');
  }

  async hide(): Promise<void> {
    this.up = false;
    this.calls.push('hide');
  }

  async resize(_wide: number, _high: number): Promise<void> {
  }

  async moveTo(_x: number, _y: number): Promise<void> {
  }

  adjustPanelRect(_flag: inputMethodEngine.PanelFlag, _rect: Object): void {
  }

  updateRegion(_region: Object): void {
  }

  async getSystemPanelCurrentInsets(_display: number): Promise<inputMethodEngine.SystemPanelInsets> {
    return { left: 0, right: 0, bottom: 0 };
  }
}

function asPanel(panel: FakePanel): inputMethodEngine.Panel {
  return panel as Object as inputMethodEngine.Panel;
}

function pressed(code: number, char: number): void {
  for (const action of [1, 2]) {
    const e: Record<string, Object> = {
      'action': action, 'key': { 'code': code } as Record<string, Object>, 'unicodeChar': char, 'actionTime': Date.now() * 1000,
      'ctrlKey': false, 'shiftKey': false, 'altKey': false, 'logoKey': false, 'capsLock': false, 'numLock': false
    };
    HARDWARE.key(e as Object as InputKeyEvent);
  }
}

// a letter typed on a hardware keyboard, then another app opened: the system hides the window and tells nothing
async function typedOnHardware(h: KeyboardHarness, panel: FakePanel): Promise<void> {
  HARDWARE.setPanel(asPanel(panel));
  afterCase(() => HARDWARE.leave());
  pressed(KEY_N, 0x6E);
  h.settle();
  await h.until(() => panel.up && panel.page === 'ime/HardwarePage', READY_MS);
  panel.up = false;
}

export default function panelHarnessTest() {
  describe('PanelHarness', () => {
    // @Uat("HK-61")
    it('aFieldAfterAHardwareKeyHasTheWayBackBeforeAnyKey', 0,
      async () => harnessCase('PanelHarness/aFieldAfterAHardwareKeyHasTheWayBackBeforeAnyKey', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const panel = new FakePanel();
        await typedOnHardware(h, panel);
        h.switchField(new FakeField());
        await h.until(() => panel.up, READY_MS);
        expect(panel.page).assertEqual('ime/HardwarePage');
        HARDWARE.leave();
        await h.until(() => panel.page === 'ime/KeyboardPage', READY_MS);
        expect(HARDWARE.fixed()).assertTrue();
        h.close();
      }));
    // @Uat("HK-62")
    it('theWindowTurnedOffGivesTheTouchKeyboardBackAtTheNextField', 0,
      async () => harnessCase('PanelHarness/theWindowTurnedOffGivesTheTouchKeyboardBackAtTheNextField', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const panel = new FakePanel();
        await typedOnHardware(h, panel);
        await h.put(HARD_WINDOW, WINDOW_OFF);
        h.switchField(new FakeField());
        await h.until(() => panel.up && panel.page === 'ime/KeyboardPage', READY_MS);
        expect(HARDWARE.fixed()).assertTrue();
        h.close();
      }));
  });
}
