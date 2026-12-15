// The microphone's grant: the keyboard records under the app's, which only the app can ask for.
import { abilityAccessCtrl, bundleManager, common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const MICROPHONE = 'ohos.permission.MICROPHONE';

export function micGranted(): boolean {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_WITH_APPLICATION);
    return abilityAccessCtrl.createAtManager().checkAccessTokenSync(info.appInfo.accessTokenId, MICROPHONE) ===
      abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED;
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'microphone grant: %{public}s', JSON.stringify(e));
    return false;
  }
}

// whether it was granted; every caller is a tap of the user's
export async function askMicrophone(context: common.UIAbilityContext): Promise<boolean> {
  try {
    const at = abilityAccessCtrl.createAtManager();
    const r = await at.requestPermissionsFromUser(context, [MICROPHONE]);
    if (r.authResults[0] === 0) {
      return true;
    }
    // once refused the system shows its dialog no more: its settings' own dialog instead
    if (r.dialogShownResults?.[0] === true) {
      return false;
    }
    const set = await at.requestPermissionOnSetting(context, [MICROPHONE]);
    return set[0] === abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED;
  } catch (e) {
    hilog.warn(0x5970, 'youmo', 'microphone: %{public}s', JSON.stringify(e));
    return false;
  }
}
