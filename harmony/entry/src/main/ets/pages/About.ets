// 关于: the version, the app's licence, and the way to 开源软件许可 (Licenses.ets).
import { bundleManager } from '@kit.AbilityKit';
import { privacyManager } from '@kit.AppGalleryKit';
import { PrivacyEntry, privacyUrl } from '../common/PrivacyLink';
import { openWeb } from '../common/WebLinks';

const GREY = '#57606A';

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
    openWeb(this.getUIContext(), privacyUrl(() => privacyManager.getAppPrivacyMgmtInfo().privacyInfo
      .map((l: privacyManager.AppPrivacyLink) => {
        const e: PrivacyEntry = { statement: l.type === privacyManager.AppPrivacyLinkType.PRIVACY_STATEMENT_LINK, url: l.url };
        return e;
      })));
  }

  build() {
    Scroll() {
      Column({ space: 8 }) {
        Text('关于').fontSize(28).fontWeight(FontWeight.Bold)
        Text(`幽默输入法 ${this.version}`).fontSize(16).id('about-version')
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
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
