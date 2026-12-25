// The other apps' keyboards turned on in the system, 选择输入法's under the line.
import { bundleManager } from '@kit.AbilityKit';
import { inputMethod } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export interface OtherKeyboard {
  label: string;
  property: inputMethod.InputMethodProperty;
}

/** The system's own first, which its list of those turned on leaves out. */
export function otherKeyboards(): OtherKeyboard[] {
  try {
    const own = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT).name;
    const others: OtherKeyboard[] = [];
    for (const m of [inputMethod.getDefaultInputMethod()].concat(inputMethod.getSetting().getInputMethodsSync(true))) {
      if (m.name !== own && !others.some((o: OtherKeyboard) => o.property.name === m.name)) {
        others.push({ label: m.label !== undefined && m.label.length > 0 ? m.label : m.name, property: m });
      }
    }
    return others;
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'keyboards: %{public}s', (e as Error).message);
    return [];
  }
}

export function switchKeyboard(to: OtherKeyboard): void {
  inputMethod.switchInputMethod(to.property)
    .catch((e: Error) => hilog.error(DOMAIN, TAG, 'switch: %{public}s', e.message));
}
