// KB-370's, TB-352's and VO-82's fields, in uat.py's build alone (`--ps uat fields`, UatReset.uatPage), so a release
// carries none of their code; each reports to hilog.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { INSETS } from '../common/Look';

@Entry
@ComponentV2
struct UatFields {
  @Local chat: string = '';
  private chatController: TextAreaController = new TextAreaController();

  build() {
    Column({ space: 8 }) {
      // above the chat box: the keyboard leaves it in sight
      Button('UAT 清空').focusable(false).id('uat-clear').onClick(() => {
        hilog.info(0x5970, 'youmo', 'uat clear');
        // a text set while the keyboard's preview shows is not taken: the controller's delete is, as an app's send
        this.chatController.deleteText();
        this.chat = '';
      })
      TextArea({ placeholder: '聊天：回车发送', text: this.chat, controller: this.chatController }).height(72)
        .enterKeyType(EnterKeyType.Send)
        .id('uat-chat')
        .onChange((value: string) => {
          this.chat = value;
          hilog.info(0x5970, 'youmo', 'uat chat: %{public}s', JSON.stringify(value));
        })
        .onTextSelectionChange((start: number, end: number) => {
          hilog.info(0x5970, 'youmo', 'uat chat sel %{public}d-%{public}d', start, end);
        })
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat chat SENT');
        })
      TextInput({ placeholder: '一行：回车发送' }).enterKeyType(EnterKeyType.Send).id('uat-send-line')
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat line SENT');
        })
      TextInput({ placeholder: '搜索：回车搜索' }).enterKeyType(EnterKeyType.Search).id('uat-search')
        .onSubmit(() => {
          hilog.info(0x5970, 'youmo', 'uat search SEARCHED');
        })
      // an address bar's: all of it selected at a tap
      TextInput({ placeholder: '全选', text: 'example.com/page' }).selectAll(true).id('uat-selected')
      // as most web fields
      TextInput({ placeholder: '不支持预上屏' }).enablePreviewText(false).id('uat-no-preview')
      TextArea({ placeholder: '多行：打字，回车换行' }).height(72).id('uat-lines')
      TextInput({ placeholder: '邮箱' }).type(InputType.Email).id('uat-email')
    }
    .padding({ left: 24, right: 24, bottom: 24, top: 24 + INSETS.top })
    .width('100%')
    .height('100%')
    .alignItems(HorizontalAlign.Start)
    .backgroundColor($r('sys.color.background_primary'))
  }
}
