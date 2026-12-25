import { bundleManager } from '@kit.AbilityKit';

/** 「0.8.1（7130）」. */
export function appVersion(): string {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
    return `${info.versionName}（${info.versionCode}）`;
  } catch (e) {
    return '读不到';
  }
}
