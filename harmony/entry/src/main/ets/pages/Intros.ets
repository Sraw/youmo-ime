// 关于 → 版本介绍: each version's intro, newest first, opened whole.
import { GuideSaid, introVersions, versionIntro } from 'libyoumo_ohos.so';
import { GuideAsk, GUIDE_PAGE } from '../common/Guide';
import { CARD, Chevron, GREY, INSETS, MAX_WIDTH, PAGE, PageBar, TEXT } from '../common/Look';

@Entry
@ComponentV2
struct Intros {
  private readonly scroller: Scroller = new Scroller();
  private readonly versions: string[] = introVersions().reverse();

  build() {
    Column() {
      PageBar({ title: '版本介绍', scroller: this.scroller })
      Scroll(this.scroller) {
        Column() {
          Column() {
            ForEach(this.versions, (version: string) => {
              Row() {
                Column({ space: 2 }) {
                  Text(version).fontSize(16).fontColor(TEXT)
                  Text(versionIntro(version, false).map((p: GuideSaid) => p.title).join('、')).fontSize(13).fontColor(GREY)
                }
                .alignItems(HorizontalAlign.Start)
                .layoutWeight(1)
                Chevron()
              }
              .width('100%')
              .constraintSize({ minHeight: 52 })
              .padding({ top: 8, bottom: 8 })
              .onClick(() => this.getUIContext().getRouter().pushUrl({ url: GUIDE_PAGE, params: { version: version } as GuideAsk }))
              .id(`intro-${version}`)
            }, (version: string) => version)
          }
          .attributeModifier(CARD)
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
    .backgroundColor(PAGE)
  }
}
