// The system's page of input methods: its 设置 → 系统 → 输入法, opened by the app and by the keyboard's 选择输入法.
import { common, Want } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

export const SYSTEM_KEYBOARDS: Want =
  { bundleName: 'com.huawei.hmos.settings', abilityName: 'com.huawei.hmos.settings.MainAbility', uri: 'set_input' };

export function openSystemKeyboards(context: common.Context | undefined, failed: () => void): void {
  if (context === undefined) {
    failed();
    return;
  }
  (context as common.UIAbilityContext).startAbility(SYSTEM_KEYBOARDS).catch((e: Error) => {
    hilog.warn(0x5970, 'youmo', 'system keyboards: %{public}s', e.message);
    failed();
  });
}
