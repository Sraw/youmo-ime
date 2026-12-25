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
    it('theGripLetGoBeforeTheKeyboardFloatsLeavesNoDrag', 0,
      async () => harnessCase('PanelHarness/theGripLetGoBeforeTheKeyboardFloatsLeavesNoDrag', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        await STYLE.settle(asPanel(new FakePanel()));
        STYLE.detach(100, 600, true);
        STYLE.dragEnd(true);
        await h.until(() => STYLE.floating && STYLE.frameWidth > 0, READY_MS);
        const moving = STYLE.moving;
        STYLE.dragEnd(false);
        h.close();
        expect(moving).assertFalse();
      }));
    // @Uat("MN-36")
    it('aPetsPlaceIsReadAgainAndFloatingKeepsItsOwn', 0,
      async () => harnessCase('PanelHarness/aPetsPlaceIsReadAgainAndFloatingKeepsItsOwn', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        await STYLE.settle(asPanel(new FakePanel()));
        const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
        const dir = `${context.filesDir}/harness`;
        const f = fileIo.openSync(`${dir}/idle.png`, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY);
        fileIo.writeSync(f.fd, new util.Base64Helper().decodeSync(SQUARE).buffer);
        fileIo.closeSync(f);
        const pet = '<pet place="above"><state name="idle" sheet="idle.png" frames="1" columns="1" fps="1"/></pet></theme>';
        const theme = new SceneTheme(textOf(context.resourceManager, 'scene/pixel.xml').replace('</theme>', pet), false, {}, {}, dir);
        const floating = STYLE.floating;
        afterCase(() => {
          STYLE.floating = floating;
          PET.show(false);
        });
        STYLE.floating = false;
        PET.show(true);
        PET.sized(1080, 1200, () => 0);
        PET.use(theme, 'harness-pet', false);
        await h.until(() => PET.on, READY_MS);
        const own = PET.left;
        const put = async (spots: string): Promise<number> => {
          await h.put(PET_SPOTS, spots);
          h.switchField(new FakeField());
          PET.refresh();
          return PET.left;
        };
        const dragged = await put(petSpotSet('', false, false, { x: 0, y: 0 }));
        STYLE.floating = true;
        PET.place();
        const afloat = PET.left;
        STYLE.floating = false;
        PET.place();
        const docked = PET.left;
        const forgotten = await put('');
        h.close();
        expect(dragged !== own).assertTrue();
        expect(afloat).assertEqual(own);
        expect(docked).assertEqual(dragged);
        expect(forgotten).assertEqual(own);
      }));
    it('anArrowClickedWithNoTouchMovesTheCursor', 0,
      async () => harnessCase('PanelHarness/anArrowClickedWithNoTouchMovesTheCursor', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const did = (): number => field.calls.length;
        const before = did();
        // a screen reader's double tap
        EDITING.click('left');
        const read = did();
        // a finger's: its touch did it already, the click after does nothing
        EDITING.touch(true);
        EDITING.click('left');
        EDITING.touch(false);
        EDITING.click('left');
        const touched = did();
        h.settle();
        EDITING.click('left');
        const after = did();
        h.close();
        expect(read > before).assertTrue();
        expect(touched).assertEqual(read);
        expect(after > touched).assertTrue();
      }));
    it('theClipboardHintStaysWhereItDidNotGoIn', 0,
      async () => harnessCase('PanelHarness/theClipboardHintStaysWhereItDidNotGoIn', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        CLIP_HINT.text = '甲';
        CLIP_HINT.id = undefined;
        CLIP_HINT.masked = false;
        BAR_FOLD.copied(false, barNow());
        field.inserts = 'throws';
        takeClipHint();
        const stays = BAR_FOLD.clipWakeAt() !== null;
        field.inserts = 'made';
        takeClipHint();
        const gone = BAR_FOLD.clipWakeAt() === null;
        h.settle();
        const text = field.text;
        h.close();
        expect(stays).assertTrue();
        expect(gone).assertTrue();
        expect(text).assertEqual('甲');
      }));
  });
}
