// 关于: the version, the help, the privacy policy, the licences, what the build is made of and this phone's processor, 开发者, and 诊断 (VoiceSettings' diagnostics alone).

import { privacyManager } from '@kit.AppGalleryKit';
import BuildProfile from 'BuildProfile';
import { deviceSummary } from 'libyoumo_ohos.so';
import { appVersion, manualUrl, versionName } from '../common/AppVersion';
import { dateText } from '../common/Dates';
import { SOURCE_URL } from '../common/Packs';
import { PrivacyEntry, privacyUrl } from '../common/PrivacyLink';
import { openWeb } from '../common/WebLinks';
import { DiagAsk, VOICE_PAGE } from '../common/InputMethods';
import { CARD, Chevron, GREY, INSETS, MAX_WIDTH, PAGE, PageBar, TEXT } from '../common/Look';


// a string, not the build's own text as a type
const GIT_HASH: string = BuildProfile.GIT_HASH;

@Entry
@ComponentV2
struct About {
  private readonly scroller: Scroller = new Scroller();
  @Local version: string = '';
  @Local processor: string = '';

  aboutToAppear(): void {
    this.version = appVersion();
    this.processor = deviceSummary();
  }

  private openPrivacy(): void {
    openWeb(this.getUIContext(), privacyUrl(() => privacyManager.getAppPrivacyMgmtInfo().privacyInfo
      .map((l: privacyManager.AppPrivacyLink) => {
        const e: PrivacyEntry = { statement: l.type === privacyManager.AppPrivacyLinkType.PRIVACY_STATEMENT_LINK, url: l.url };
        return e;
      })));
  }

  // a build made without git names no commit
  private openCommit(): void {
    if (GIT_HASH !== 'N/A') {
      openWeb(this.getUIContext(), `${SOURCE_URL}/commit/${GIT_HASH}`);
    }
  }

  @Builder
  fact(title: string, value: string, id: string) {
    Column({ space: 2 }) {
      Text(title).fontSize(16).fontColor(TEXT)
      Text(value).fontSize(13).fontColor(GREY).copyOption(CopyOptions.LocalDevice).id(id)
    }
    .alignItems(HorizontalAlign.Start)
    .width('100%')
    .constraintSize({ minHeight: 52 })
    .padding({ top: 8, bottom: 8 })
  }

  @Builder
  link(title: string, summary: string, id: string, go: () => void) {
    Row() {
      Column({ space: 2 }) {
        Text(title).fontSize(16).fontColor(TEXT)
        if (summary.length > 0) {
          Text(summary).fontSize(13).fontColor(GREY)
        }
      }
      .alignItems(HorizontalAlign.Start)
      .layoutWeight(1)
      Chevron()
    }
    .width('100%')
    .constraintSize({ minHeight: 52 })
    .padding({ top: 8, bottom: 8 })
    .onClick(go)
    .id(id)
  }

  build() {
    Column() {
      PageBar({ title: '关于', scroller: this.scroller })
      Scroll(this.scroller) {
        Column() {
          Column({ space: 6 }) {
            Image($r('app.media.app_icon')).width(72).height(72).borderRadius(18).accessibilityLevel('no')
            Text('幽默输入法').fontSize(20).fontWeight(FontWeight.Medium).fontColor(TEXT)
            Text(`版本 ${this.version}`).fontSize(14).fontColor(GREY).id('about-version')
          }
          .width('100%')
          .padding({ top: 16, bottom: 24 })

          Column() {
            this.link('使用说明', '每个设置、每种输入法怎么用（在 GitHub 上，用浏览器打开）', 'about-help',
              () => openWeb(this.getUIContext(), manualUrl(versionName(), BuildProfile.DEBUG)))
            this.link('隐私政策', '', 'about-privacy', () => this.openPrivacy())
            this.link('开源软件许可', '第三方库许可证', 'about-licenses',
              () => this.getUIContext().getRouter().pushUrl({ url: 'pages/Licenses' }))
            this.link('源代码', 'LGPL-2.1-or-later · github.com/Sraw/youmo-ime', 'about-source',
              () => openWeb(this.getUIContext(), SOURCE_URL))
          }
          .attributeModifier(CARD)

          Column() {
            this.link('版本介绍', '每个版本的新功能', 'about-version_intros',
              () => this.getUIContext().getRouter().pushUrl({ url: 'pages/Intros' }))
            this.fact('基础数据', BuildProfile.DATA_RELEASES, 'about-data')
            this.fact('本机处理器', this.processor, 'about-processor')
            this.fact('提交时间', BuildProfile.COMMIT_TIME > 0 ? dateText(BuildProfile.COMMIT_TIME) : '不知道', 'about-commit-time')
            this.link('构建 Git 哈希', GIT_HASH, 'about-commit', () => this.openCommit())
          }
          .attributeModifier(CARD)
          .margin({ top: 16 })

          Column() {
            this.link('诊断', '上次语音识别用了多久、语音测速：语音慢时截图发给我们', 'about-diagnostics',
              () => this.getUIContext().getRouter().pushUrl({ url: VOICE_PAGE, params: { diag: true } as DiagAsk }))
            this.link('开发者', '日志、编辑器信息检查器、引擎出错次数', 'about-developer',
              () => this.getUIContext().getRouter().pushUrl({ url: 'pages/Developer' }))
          }
          .attributeModifier(CARD)
          .margin({ top: 16 })
        }
        .padding({ left: 16, right: 16, bottom: 24 })
        .width('100%')
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      .align(Alignment.Top)
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor(PAGE)
  }
}
