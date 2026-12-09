// The input method: one fixed soft keyboard panel showing KeyboardPage, the field handed to Typing as it comes.
import { InputMethodExtensionAbility, inputMethodEngine } from '@kit.IMEKit';
import { AbilityConstant, Configuration, ConfigurationConstant, Want } from '@kit.AbilityKit';
import { display } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PANEL_ROOM } from './PanelRoom';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class YoumoIme extends InputMethodExtensionAbility {
  private panel: inputMethodEngine.Panel | undefined = undefined;
  private environment: number = -1;
  // a turn, a fold or a tablet's window changes the screen's width under the panel
  private readonly displayChanged = (): void => PANEL_ROOM.refit();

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
        }
      }
    });
    const ability = inputMethodEngine.getInputMethodAbility();
    ability.on('inputStart', (keyboard: inputMethodEngine.KeyboardController,
      client: inputMethodEngine.InputClient) => {
      Typing.attach(client, keyboard);
    });
    ability.on('inputStop', () => {
      Typing.detach();
    });
    const delegate = inputMethodEngine.getKeyboardDelegate();
    delegate.on('editorAttributeChanged', (attribute: inputMethodEngine.EditorAttribute) => {
      Typing.attributesChanged(attribute);
    });
    delegate.on('selectionChange', (oldBegin: number, oldEnd: number, newBegin: number, newEnd: number) => {
      Typing.selectionChanged(newBegin, newEnd);
    });
    this.makePanel(ability);
    try {
      display.on('change', this.displayChanged);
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
        Typing.shown.showing = false;
        Typing.shown.hides++;
      });
      panel.on('show', () => {
        Typing.shown.showing = true;
        Typing.shown.shows++;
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
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'panel %{public}s: %{public}s', step, JSON.stringify(e));
    }
  }
}
