// 关于: the version, the app's licence, and the way to 开源软件许可 (Licenses.ets).
import { bundleManager, common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const GREY = '#57606A';
const DOMAIN = 0x5970;
const TAG = 'youmo';
// the address given as the store's privacy policy, which reviewers hold the app's own link to
const PRIVACY = 'https://github.com/Sraw/youmo-ime/blob/main/PRIVACY.md';

function versionOf(): string {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
    return `${info.versionName}（${info.versionCode}）`;
  } catch (e) {
    return '读不到';
  }
}

@Entry
@ComponentV2
struct About {
  @Local version: string = '';

  aboutToAppear(): void {
    this.version = versionOf();
  }

  private openPrivacy(): void {
    (this.getUIContext().getHostContext() as common.UIAbilityContext).openLink(PRIVACY).catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'privacy policy: %{public}s', e.message);
      try {
        this.getUIContext().getPromptAction().showToast({ message: `打不开：${PRIVACY}` });
      } catch (t) {
        hilog.warn(DOMAIN, TAG, 'toast: %{public}s', (t as Error).message);
      }
    });
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('关于').fontSize(28).fontWeight(FontWeight.Bold)
        Text(`幽默输入法 鸿蒙测试版 ${this.version}`).fontSize(16).id('about-version')
        Text('隐私政策')
          .fontSize(16)
          .width('100%')
          .padding({ top: 8, bottom: 8 })
          .onClick(() => this.openPrivacy())
          .id('about-privacy')
        Text('许可：LGPL-2.1-or-later').fontSize(15)
        Text('源代码：https://github.com/Sraw/youmo-ime').fontSize(15).copyOption(CopyOptions.LocalDevice)
        Column({ space: 2 }) {
          Text('开源软件许可').fontSize(16)
          Text('第三方库许可证').fontSize(13).fontColor(GREY)
        }
        .alignItems(HorizontalAlign.Start)
        .width('100%')
        .padding({ top: 8, bottom: 8 })
        .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/Licenses' }))
        .id('about-licenses')
      }
      .alignItems(HorizontalAlign.Start)
      .padding(24)
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Top)
  }
}
