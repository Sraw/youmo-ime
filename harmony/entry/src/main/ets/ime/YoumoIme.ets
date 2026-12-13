// The input method: one fixed soft keyboard panel showing KeyboardPage, the field handed to Typing as it comes.
import { InputMethodExtensionAbility, inputMethodEngine } from '@kit.IMEKit';
import { AbilityConstant, Configuration, ConfigurationConstant, Want } from '@kit.AbilityKit';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { clipWatchField, clipWatchHidden, clipWatchShown } from './ClipWatch';
import { HARDWARE } from './Hardware';
import { STYLE } from './KeyboardStyle';
import { PANEL_ROOM } from './PanelRoom';
import { PET } from './Pet';
import { Typing } from './Typing';
import { VOICE } from './Voice';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class YoumoIme extends InputMethodExtensionAbility {
  private panel: inputMethodEngine.Panel | undefined = undefined;
  private environment: number = -1;
  // a turn, a fold or a tablet's window changes the screen's width under the panel
  private readonly displayChanged = (): void => HARDWARE.fixed() ? STYLE.settleNow() : undefined;
  // listened to on a foldable: a fold or unfold is told by these too, and the keyboard is laid out again for either
  private folds: boolean = false;

  onCreate(want: Want): void {
    // the extension's own sandbox: the app's files are out of its sight but for the data group's
    Typing.setFiles(this.context.filesDir, this.context.resourceManager);
    Typing.setStore(this.context);
    this.environment = this.context.getApplicationContext().on('environment', {
      onConfigurationUpdated: (config: Configuration) => {
        if (config.colorMode !== undefined) {
          Typing.setSystemDark(config.colorMode === ConfigurationConstant.ColorMode.COLOR_MODE_DARK);
        }
      },
      onMemoryLevel: (level: AbilityConstant.MemoryLevel) => {
        if (level !== AbilityConstant.MemoryLevel.MEMORY_LEVEL_MODERATE) {
          Typing.restInk();
          PET.memoryLow();
        }
      }
    });
    const ability = inputMethodEngine.getInputMethodAbility();
    ability.on('inputStart', (keyboard: inputMethodEngine.KeyboardController,
      client: inputMethodEngine.InputClient) => {
      // before the keys are made again for the field; again after, the data group found by then at the first field
      VOICE.fieldStarted();
      Typing.attach(client, keyboard);
      VOICE.fieldStarted();
      clipWatchField();
    });
    ability.on('inputStop', () => {
      VOICE.inputEnded();
      Typing.detach();
      HARDWARE.fieldStopped();
    });
    HARDWARE.listen();
    const delegate = inputMethodEngine.getKeyboardDelegate();
    delegate.on('editorAttributeChanged', (attribute: inputMethodEngine.EditorAttribute) => {
      Typing.attributesChanged(attribute);
    });
    delegate.on('cursorContextChange', (x: number, y: number, height: number) => PET.cursorAt(x, y, height));
    delegate.on('selectionChange', (oldBegin: number, oldEnd: number, newBegin: number, newEnd: number) => {
      Typing.selectionChanged(newBegin, newEnd);
    });
    this.makePanel(ability);
    try {
      display.on('change', this.displayChanged);
      if (display.isFoldable()) {
        display.on('foldStatusChange', this.displayChanged);
        display.on('foldDisplayModeChange', this.displayChanged);
        this.folds = true;
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'display: %{public}s', JSON.stringify(e));
    }
  }

  onDestroy(): void {
    if (this.environment !== -1) {
      this.context.getApplicationContext().off('environment', this.environment);
    }
    try {
      display.off('change', this.displayChanged);
      if (this.folds) {
        display.off('foldStatusChange', this.displayChanged);
        display.off('foldDisplayModeChange', this.displayChanged);
      }
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'display: %{public}s', JSON.stringify(e));
    }
    Typing.closeInk();
    Typing.close();
    if (this.panel !== undefined) {
      const panel = this.panel;
      this.panel = undefined;
      try {
        inputMethodEngine.getInputMethodAbility().destroyPanel(panel).catch((e: Object) => {
          hilog.error(DOMAIN, TAG, 'panel: %{public}s', JSON.stringify(e));
        });
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'panel: %{public}s', JSON.stringify(e));
      }
    }
  }

  private async makePanel(ability: inputMethodEngine.InputMethodAbility): Promise<void> {
    let step = 'create';
    try {
      const info: inputMethodEngine.PanelInfo = {
        type: inputMethodEngine.PanelType.SOFT_KEYBOARD,
        flag: inputMethodEngine.PanelFlag.FLG_FIXED
      };
      const panel = await ability.createPanel(this.context, info);
      panel.on('hide', () => {
        VOICE.hidden();
        Typing.shown.showing = false;
        Typing.shown.hides++;
        clipWatchHidden();
      });
      panel.on('show', () => {
        Typing.shown.showing = true;
        Typing.shown.shows++;
        clipWatchShown(this.context);
        // the settings were read again for the field: a restore's style, or the other shape's
        if (HARDWARE.fixed()) {
          STYLE.settleNow();
        }
      });
      // a size refused leaves the panel at the system's: it still types
      try {
        await PANEL_ROOM.fit(panel);
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'resize: %{public}s', JSON.stringify(e));
      }
      step = 'content';
      await panel.setUiContent('ime/KeyboardPage');
      this.panel = panel;
      HARDWARE.setPanel(panel);
      STYLE.setPanel(panel);
      // floating: once it has its page
      STYLE.settleNow();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'panel %{public}s: %{public}s', step, JSON.stringify(e));
    }
  }
}
