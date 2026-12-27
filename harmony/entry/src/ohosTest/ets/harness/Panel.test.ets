// What the system does to the keyboard's one panel, seen through a panel that only notes it: the hardware keyboard's window, the
// floating grip and the pet; and the text panel's and the clipboard hint's taps.
import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { KeyEvent as InputKeyEvent } from '@kit.InputKit';
import { util } from '@kit.ArkTS';
import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { ClipCard, petSpotSet, SceneTheme } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';
import { FxSettings, PET_SPOTS } from '../../../main/ets/common/FxSettings';
import { HARD_WINDOW, WINDOW_OFF } from '../../../main/ets/common/HardwareSettings';
import { barNow, CLIP_HINT, takeClipHint } from '../../../main/ets/ime/ClipWatch';
import { HARDWARE, windowShares } from '../../../main/ets/ime/Hardware';
import { CLIPBOARD } from '../../../main/ets/ime/ClipboardPanel';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { KEY_EFFECTS } from '../../../main/ets/ime/KeyEffects';
import { KeyFeedback } from '../../../main/ets/ime/KeyFeedback';
import { STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { PET } from '../../../main/ets/ime/Pet';
import { cutoutsBeside, PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';
import { SpokenAction } from '../../../main/ets/ime/Speech';
import { display } from '@kit.ArkUI';
import { BAR_FOLD } from '../../../main/ets/ime/SumOffer';
import { EDITING } from '../../../main/ets/ime/TextEditPanel';
import { Typing } from '../../../main/ets/ime/Typing';

const READY_MS = 5000;
const KEY_N = 2030;
const KEY_I = 2025;
const KEY_BACKSPACE = 2055;
// a red square, 64 by 64
const SQUARE = 'iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAYklEQVR42u3QMREAAAgAoe9fWnN4MlCApuazBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBAgQIECAgPsWQ4jh0jwfLk0AAAAASUVORK5CYII=';

class FakePanel {
  page: string = '';
  up: boolean = false;
  readonly calls: string[] = [];
  refuses: boolean = false;
  readonly sizes: string[] = [];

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

  async resize(wide: number, high: number): Promise<void> {
    this.sizes.push(`${wide}x${high}`);
    if (this.refuses) {
      throw new Error('refused');
    }
  }

  async moveTo(_x: number, _y: number): Promise<void> {
  }

  adjustPanelRect(_flag: inputMethodEngine.PanelFlag, _rect: Object): void {
  }

  updateRegion(_region: Object): void {
  }

  rowThrows: boolean = false;

  setSystemPanelButtonColor(fill: string | undefined, ground: string | undefined): Promise<void> {
    this.calls.push(`row ${fill} ${ground}`);
    if (this.rowThrows) {
      throw new Error('refused');
    }
    return Promise.resolve();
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

// takes the first piece of a long text, then goes
class HalfField extends FakeField {
  insertTextSync(text: string): void {
    super.insertTextSync(text);
    this.inserts = 'throws';
  }
}

// what a page loaded and a promise done would do
function later(): Promise<void> {
  return new Promise<void>((resolve: () => void) => {
    setTimeout(resolve, 300);
  });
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
        // focused by the app alone: nothing comes up
        h.switchField(new FakeField(), false);
        await later();
        const unasked = panel.up;
        ImeEvents.keyboardShow();
        await h.until(() => panel.up, READY_MS);
        expect(unasked).assertFalse();
        expect(panel.page).assertEqual('ime/HardwarePage');
        HARDWARE.leave();
        await h.until(() => panel.page === 'ime/KeyboardPage', READY_MS);
        expect(HARDWARE.fixed()).assertTrue();
        h.close();
      }));
    // @Uat("HK-73")
    it('theWindowsSizeRefusedIsAskedForAgain', 0, async () => harnessCase('PanelHarness/theWindowsSizeRefusedIsAskedForAgain', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const panel = new FakePanel();
      await typedOnHardware(h, panel);
      afterCase(() => HARDWARE.menuOpened(false));
      panel.refuses = true;
      panel.sizes.splice(0);
      HARDWARE.menuOpened(true);
      const busy = Typing.menuOpen;
      HARDWARE.relayout();
      await later();
      panel.refuses = false;
      HARDWARE.relayout();
      await later();
      HARDWARE.relayout();
      await later();
      const sizes = Array.from(panel.sizes);
      HARDWARE.menuOpened(false);
      const idle = !Typing.menuOpen;
      h.close();
      expect(busy).assertTrue();
      expect(idle).assertTrue();
      expect(sizes.length).assertEqual(2);
      expect(sizes[0]).assertEqual(sizes[1]);
    }));
    it('hardwareKeysWaitForTheEngineInTurnWithTheScreensKeys', 0, async () => harnessCase('PanelHarness/hardwareKeysWaitForTheEngineInTurnWithTheScreensKeys', async () => {
      const field = new FakeField();
      let before = '';
      HARDWARE.setPanel(asPanel(new FakePanel()));
      afterCase(() => HARDWARE.leave());
      const h = await KeyboardHarness.typing(field, new Map(), undefined, true, (k: KeyboardHarness) => {
        k.tap('n');
        pressed(KEY_I, 0x69);
        pressed(KEY_N, 0x6E);
        pressed(KEY_BACKSPACE, 0);
        before = `${Typing.shown.opens}${field.text}`;
      });
      expect(`${before} ${field.text} ${h.preedit().replace(/[ |']/g, '')}`).assertEqual('0  ni');
    }));
    // @Uat("PAN-191")
    it('theLoneButtonsPlaceDraggedToIsThereForTheNextProcess', 0,
      async () => harnessCase('PanelHarness/theLoneButtonsPlaceDraggedToIsThereForTheNextProcess', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const panel = new FakePanel();
        await typedOnHardware(h, panel);
        pressed(KEY_BACKSPACE, 0);
        h.settle();
        await h.until(() => HARDWARE.alone(), READY_MS);
        HARDWARE.relayout();
        await later();
        const before = Typing.settingsNow().buttonX;
        HARDWARE.dragStart(10, 10);
        HARDWARE.dragTo(60, 110);
        HARDWARE.dragEnd();
        const s = Typing.settingsNow();
        const put = [s.buttonX, s.buttonY];
        await later();
        // the settings as a new process has them: its files' alone
        s.buttonX = -1;
        s.buttonY = -1;
        h.switchField(new FakeField());
        h.settle();
        const read = [Typing.settingsNow().buttonX, Typing.settingsNow().buttonY];
        h.close();
        expect(before).assertEqual(-1);
        expect(put[0] >= 0 && put[1] > 0).assertTrue();
        expect(read.join()).assertEqual(put.join());
      }));
    // @Uat("HK-73")
    it('theWindowsMenuAndLinesShareALowScreen', 0, async () => harnessCase('PanelHarness/theWindowsMenuAndLinesShareALowScreen', () => {
      expect(windowShares(1000, 300, 260).join()).assertEqual('300,260');
      expect(windowShares(230, 40, 260).join()).assertEqual('40,190');
      expect(windowShares(230, 300, 260).join()).assertEqual('115,115');
      expect(windowShares(230, 300, 0).join()).assertEqual('230,0');
    }));
    // @Uat("HK-62")
    it('theWindowTurnedOffGivesTheTouchKeyboardBackAtTheNextField', 0,
      async () => harnessCase('PanelHarness/theWindowTurnedOffGivesTheTouchKeyboardBackAtTheNextField', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const panel = new FakePanel();
        await typedOnHardware(h, panel);
        await h.put(HARD_WINDOW, WINDOW_OFF);
        h.switchField(new FakeField(), false);
        await later();
        const unasked = panel.up;
        ImeEvents.keyboardShow();
        await h.until(() => panel.up && panel.page === 'ime/KeyboardPage', READY_MS);
        expect(unasked).assertFalse();
        expect(HARDWARE.fixed()).assertTrue();
        h.close();
      }));
    it('aFieldGoneAsThePanelsPageLoadsShowsNeitherKeyboardNorWindow', 0,
      async () => harnessCase('PanelHarness/aFieldGoneAsThePanelsPageLoadsShowsNeitherKeyboardNorWindow', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const panel = new FakePanel();
        await typedOnHardware(h, panel);
        HARDWARE.leave();
        ImeEvents.inputStop();
        await h.until(() => panel.page === 'ime/KeyboardPage', READY_MS);
        await later();
        const keyboard = panel.up;
        h.switchField(new FakeField());
        pressed(KEY_N, 0x6E);
        ImeEvents.inputStop();
        await h.until(() => panel.page === 'ime/HardwarePage', READY_MS);
        await later();
        const hard = panel.up;
        h.close();
        expect(keyboard).assertFalse();
        expect(hard).assertFalse();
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
    // PetHost.moved: a tenth of the way at a time, at the edge said so and no further, back where the theme puts it
    // @Uat("AX-44")
    it('aScreenReaderMovesThePet', 0, async () => harnessCase('PanelHarness/aScreenReaderMovesThePet', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      await STYLE.settle(asPanel(new FakePanel()));
      const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
      const dir = `${context.filesDir}/harness`;
      const f = fileIo.openSync(`${dir}/idle.png`, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY);
      fileIo.writeSync(f.fd, new util.Base64Helper().decodeSync(SQUARE).buffer);
      fileIo.closeSync(f);
      const pet = '<pet place="above"><state name="idle" sheet="idle.png" frames="1" columns="1" fps="1"/></pet></theme>';
      const theme = new SceneTheme(textOf(context.resourceManager, 'scene/pixel.xml').replace('</theme>', pet), false, {}, {}, dir);
      afterCase(() => PET.show(false));
      PET.show(true);
      PET.sized(1080, 1200, () => 0);
      PET.use(theme, 'harness-moved', false);
      await h.until(() => PET.on, READY_MS);
      const themes = PET.left;
      const offers = PET.offers.map((a: SpokenAction) => a.words).join(' ');
      const move = (words: string): void => PET.offers.find((a: SpokenAction) => a.words === words)?.run();
      for (let i = 0; i < 12; i++) {
        move('宠物往左挪');
      }
      const left = PET.left;
      const edge = PET.said;
      move('宠物往右挪');
      const back = PET.left;
      const said = PET.said;
      move('宠物回到主题定的位置');
      const reset = PET.left;
      h.close();
      expect(offers).assertEqual('宠物往左挪 宠物往右挪 宠物往上挪 宠物往下挪 宠物回到主题定的位置');
      expect(left < themes && left < back).assertTrue();
      expect(edge.startsWith('已到边上：在左头，')).assertTrue();
      expect(said.startsWith('离左边 10%，')).assertTrue();
      expect(reset).assertEqual(themes);
    }));
    // KeyboardArea.cutoutsBeside: a cutout is of the edge it is nearest, a corner's camera of the top
    // @Uat("LS-58", "LS-59")
    it('turnedTheKeysKeepClearOfACutout', 0, async () => harnessCase('PanelHarness/turnedTheKeysKeepClearOfACutout', () => {
      const at = (left: number, top: number, width: number, height: number): display.Rect =>
        ({ left: left, top: top, width: width, height: height });
      expect(cutoutsBeside([at(40, 580, 90, 90)], 2700, 1250).join()).assertEqual('130,0');
      expect(cutoutsBeside([at(2570, 580, 90, 90)], 2700, 1250).join()).assertEqual('0,130');
      expect(cutoutsBeside([at(2090, 40, 90, 90)], 2220, 2100).join()).assertEqual('0,0');
      expect(cutoutsBeside([at(40, 1970, 90, 90)], 2220, 2100).join()).assertEqual('130,0');
      expect(cutoutsBeside([at(2090, 1980, 90, 90)], 2220, 2100).join()).assertEqual('0,130');
      expect(cutoutsBeside([at(1065, 1970, 90, 90)], 2220, 2100).join()).assertEqual('0,0');
      expect(cutoutsBeside([at(580, 40, 90, 90)], 1250, 2700).join()).assertEqual('0,0');
      expect(cutoutsBeside([], 2700, 1250).join()).assertEqual('0,0');
    }));
    // NavigationBarManager: the row in the theme's colours docked, the system's floating
    // @Uat("LS-82")
    it('theSystemsRowTakesTheThemesColours', 0, async () => harnessCase('PanelHarness/theSystemsRowTakesTheThemesColours', async () => {
      const row = PANEL_ROOM.row;
      const h = await KeyboardHarness.typing(new FakeField());
      const panel = new FakePanel();
      await STYLE.settle(asPanel(panel));
      afterCase(() => {
        PANEL_ROOM.float(false);
        PANEL_ROOM.rowLook(row);
      });
      panel.calls.length = 0;
      PANEL_ROOM.rowLook({ ground: 0xFF112233, underKeys: 0xFFEEEEEE, darkButtons: false });
      await later();
      PANEL_ROOM.rowLook({ ground: 0xFFEEEEEE, underKeys: 0xFFEEEEEE, darkButtons: true });
      await later();
      // the panel's content set anew (Hardware): sent again though the same
      PANEL_ROOM.forget();
      PANEL_ROOM.rowLook({ ground: 0xFFEEEEEE, underKeys: 0xFFEEEEEE, darkButtons: true });
      await later();
      PANEL_ROOM.float(true);
      await later();
      // a refusal thrown at once goes no further than the row
      panel.rowThrows = true;
      PANEL_ROOM.float(false);
      await later();
      h.close();
      expect(panel.calls.join()).assertEqual(
        'row #ffffffff #ff112233,row #ff000000 #ffeeeeee,row #ff000000 #ffeeeeee,row undefined undefined,row #ff000000 #ffeeeeee');
    }));
    it('theSystemsAnimationsOffPlayNoKeyEffects', 0,
      async () => harnessCase('PanelHarness/theSystemsAnimationsOffPlayNoKeyEffects', () => {
        const still = KeyFeedback.systemStill;
        afterCase(() => {
          KeyFeedback.systemStill = still;
        });
        const fx = new FxSettings();
        fx.motion = true;
        KeyFeedback.systemStill = false;
        const plays = KEY_EFFECTS.on(fx);
        KeyFeedback.systemStill = true;
        expect(plays).assertTrue();
        expect(KEY_EFFECTS.on(fx)).assertFalse();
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
    // @Uat("TB-448", "TB-449", "TB-450")
    it('aClipIsThereOnceAndADeletedOneIsOfferedNoMore', 0,
      async () => harnessCase('PanelHarness/aClipIsThereOnceAndADeletedOneIsOfferedNoMore', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const clips = present(Typing.clips(), 'the clips');
        const texts = (): string => clips.list(false).map((c: ClipCard) => c.shown).join();
        const idOf = (text: string): number => present(clips.list(false).find((c: ClipCard) => c.shown === text), text).id;
        ['甲', '乙', '丙'].forEach((t: string, i: number) => clips.add(t, 1000 + i, 60));
        const edited = clips.setText(idOf('乙'), '甲');
        const once = texts();
        // the hint of another stays
        CLIP_HINT.text = '甲';
        CLIP_HINT.id = idOf('甲');
        CLIP_HINT.masked = false;
        BAR_FOLD.copied(false, barNow());
        CLIPBOARD.remove(idOf('丙'));
        const stays = BAR_FOLD.clipWakeAt() !== null;
        clips.add('乙', 4000, 60);
        CLIPBOARD.remove(null);
        const gone = BAR_FOLD.clipWakeAt() === null;
        const empty = texts();
        clips.add('甲', 5000, 60);
        Typing.undoAct();
        const undone = texts();
        h.close();
        expect(edited).assertTrue();
        expect(once).assertEqual('丙,甲');
        expect(stays).assertTrue();
        expect(gone).assertTrue();
        expect(empty).assertEqual('');
        expect(undone).assertEqual('甲,乙');
      }));
    // @Uat("TB-451")
    it('selectIsLitOnlyWhileItSelects', 0, async () => harnessCase('PanelHarness/selectIsLitOnlyWhileItSelects', async () => {
      const field = new FakeField();
      field.insertTextSync('你好');
      const h = await KeyboardHarness.typing(field);
      EDITING.click('select');
      const lit = EDITING.selecting;
      EDITING.click('paste');
      const pasted = EDITING.selecting;
      EDITING.click('select');
      const again = EDITING.selecting;
      EDITING.click('backspace');
      const deleted = EDITING.selecting;
      h.close();
      expect(`${lit} ${pasted} ${again} ${deleted}`).assertEqual('true false true false');
    }));
    it('aClipboardHintHalfInIsNotOfferedAgain', 0,
      async () => harnessCase('PanelHarness/aClipboardHintHalfInIsNotOfferedAgain', async () => {
        const field = new HalfField();
        const h = await KeyboardHarness.typing(field);
        CLIP_HINT.text = '甲'.repeat(150000);
        CLIP_HINT.id = undefined;
        CLIP_HINT.masked = false;
        BAR_FOLD.copied(false, barNow());
        takeClipHint();
        const gone = BAR_FOLD.clipWakeAt() === null;
        const went = field.text.length;
        h.close();
        expect(went > 0 && went < 150000).assertTrue();
        expect(gone).assertTrue();
      }));
    it('aPasteIntoAPasswordReadsNoClipboard', 0,
      async () => harnessCase('PanelHarness/aPasteIntoAPasswordReadsNoClipboard', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const reading = Typing.pastedText;
        let reads = 0;
        afterCase(() => {
          Typing.pastedText = reading;
        });
        Typing.pastedText = async () => {
          reads++;
          return undefined;
        };
        Typing.command('paste');
        const plain = reads;
        h.switchField(new FakeField(inputMethodEngine.PATTERN_PASSWORD));
        Typing.command('paste');
        const all = reads;
        h.close();
        expect(plain).assertEqual(1);
        expect(all).assertEqual(1);
      }));
  });
}
