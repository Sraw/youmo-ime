// 开源软件许可: what the app and the text pack are made of, each with its licence, whose text a tap opens.
import { util } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Credit, CreditSection, creditsOf, paragraphs } from '../common/Credits';
import { BLUE, GREY, INSETS, MAX_WIDTH, PageBar } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

@Entry
@ComponentV2
struct Licenses {
  @Local sections: CreditSection[] = [];
  @Local failed: boolean = false;
  @Local open: Credit | undefined = undefined;
  @Local text: string[] = [];

  aboutToAppear(): void {
    try {
      const raw = this.getUIContext().getHostContext()!.resourceManager.getRawFileContentSync('licenses.json');
      this.sections = creditsOf(new util.TextDecoder('utf-8').decodeToString(raw));
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'licences: %{public}s', (e as Error).message);
      this.failed = true;
    }
  }

  // Back from a text is to the list, where it was
  onBackPress(): boolean {
    const shown = this.open !== undefined;
    this.open = undefined;
    return shown;
  }

  @Builder
  heading(title: string) {
    Text(title).fontSize(14).fontColor(BLUE).fontWeight(FontWeight.Medium).margin({ top: 16, bottom: 4 })
  }

  @Builder
  list() {
    List() {
      if (this.failed) {
        ListItem() {
          Text('读不到').fontSize(15)
        }
      }
      ForEach(this.sections, (s: CreditSection) => {
        if (s.title.length > 0) {
          ListItem() {
            this.heading(s.title)
          }
        }
        ForEach(s.credits, (c: Credit) => {
          ListItem() {
            Column({ space: 2 }) {
              Text(c.name).fontSize(15)
              Text(c.licence).fontSize(13).fontColor(GREY)
            }
            .alignItems(HorizontalAlign.Start)
            .width('100%')
            .padding({ top: 6, bottom: 6 })
          }
          .onClick(() => {
            this.text = paragraphs(c.text);
            this.open = c;
          })
        }, (c: Credit) => c.name)
      }, (s: CreditSection) => s.title)
    }
    .contentStartOffset(24)
    .contentEndOffset(24)
    .padding({ left: 24, right: 24 })
    .width('100%')
    .height('100%')
    .visibility(this.open === undefined ? Visibility.Visible : Visibility.Hidden)
    .id('licenses')
  }

  @Builder
  licence(c: Credit) {
    List({ space: 10 }) {
      ListItem() {
        Column({ space: 6 }) {
          Text(c.name).fontSize(20).fontWeight(FontWeight.Bold)
          Text(c.licence).fontSize(13).fontColor(GREY)
          Text(c.url).fontSize(12).fontColor(GREY).copyOption(CopyOptions.LocalDevice)
        }
        .alignItems(HorizontalAlign.Start)
      }
      Repeat<string>(this.text)
        .each((p: RepeatItem<string>) => {
          ListItem() {
            Text(p.item).fontSize(13).copyOption(CopyOptions.LocalDevice)
          }
        })
        .key((_: string, i: number) => `${i}`)
        .virtualScroll()
    }
    .contentStartOffset(24)
    .contentEndOffset(24)
    .padding({ left: 24, right: 24 })
    .width('100%')
    .height('100%')
    .id('licence-text')
  }

  build() {
    Column() {
      PageBar({ title: '开源软件许可', onBack: () => this.onBackPress() })
      Stack() {
        this.list()
        if (this.open !== undefined) {
          this.licence(this.open)
        }
      }
      .width('100%')
      .layoutWeight(1)
      .constraintSize({ maxWidth: MAX_WIDTH })
      // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
      .backgroundColor($r('sys.color.background_primary'))
    }
    .width('100%')
    .height('100%')
    .padding({ left: INSETS.left, right: INSETS.right, bottom: INSETS.bottom })
    // opaque: a page under it that the system has not hidden yet (a transition cut short) must not show through
    .backgroundColor($r('sys.color.background_primary'))
  }
}
