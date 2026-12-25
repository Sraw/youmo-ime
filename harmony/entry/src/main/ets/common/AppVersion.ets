import { bundleManager } from '@kit.AbilityKit';

const RELEASE_NAME = /^\d+(\.\d+)*$/;

/** 「0.8.1（7130）」. */
export function appVersion(): string {
  const info = ownInfo();
  return info === undefined ? '读不到' : `${info.versionName}（${info.versionCode}）`;
}

/** The version's name alone, '' where it is not read. */
export function versionName(): string {
  return ownInfo()?.versionName ?? '';
}

/** The manual as [version] shipped it; a [debug] build's, or one of no plain version, is the newest (Android's manualUrl). */
export function manualUrl(version: string, debug: boolean): string {
  const ref = !debug && RELEASE_NAME.test(version) ? `v${version}` : 'HEAD';
  return `https://github.com/Sraw/youmo-ime/blob/${ref}/docs/README.md`;
}

function ownInfo(): bundleManager.BundleInfo | undefined {
  try {
    return bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
  } catch (e) {
    return undefined;
  }
}
