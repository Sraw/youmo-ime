// How far the keyboard is set up, as the home page and the guide say it, and the system's ways to set it up.
import { common } from '@kit.AbilityKit';
import { promptAction, UIContext } from '@kit.ArkUI';
import { inputMethod } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { SYSTEM_KEYBOARDS } from './SystemKeyboards';

/** Turned on in the system's settings, and the one in use. */
export enum Ready {
  UNKNOWN,
  OFF,
  BASIC,
  ON,
  CURRENT
}

/** The one in use, also in BASIC, where it does not start. */
export function imeCurrent(own: string): boolean {
  try {
    return inputMethod.getCurrentInputMethod()?.name === own;
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'ime state: %{public}s', (e as Error).message);
    return false;
  }
}

export async function imeReady(own: string): Promise<Ready> {
  const current = imeCurrent(own);
  try {
    const st = await inputMethod.getSetting().getInputMethodState();
    return st === inputMethod.EnabledState.BASIC_MODE ? Ready.BASIC : current ? Ready.CURRENT :
      st === inputMethod.EnabledState.FULL_EXPERIENCE_MODE ? Ready.ON : Ready.OFF;
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'ime state: %{public}s', (e as Error).message);
    return current ? Ready.CURRENT : Ready.UNKNOWN;
  }
}

export function turnOnKeyboard(ui: UIContext): void {
  (ui.getHostContext() as common.UIAbilityContext).startAbility(SYSTEM_KEYBOARDS).then(() => {
    ui.getPromptAction().showToast({
      message: '打开幽默输入法；页面是空的就返回，到「设置 → 系统 → 输入法」', showMode: promptAction.ToastShowMode.TOP_MOST
    });
  }).catch((e: Error) => {
    hilog.warn(0x5970, 'youmo', 'system settings: %{public}s', e.message);
    ui.getPromptAction().showToast({ message: '打不开系统设置：请自己到「设置 → 系统 → 输入法」' });
  });
}

/** The system's own list of the input methods turned on: an app may not switch by itself. */
export function pickKeyboard(): void {
  inputMethod.getSetting().showOptionalInputMethods()
    .catch((e: Error) => hilog.warn(0x5970, 'youmo', 'picker: %{public}s', e.message));
}
