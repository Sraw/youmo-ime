// The app's one page: how to turn the input method on, and fields to try it in. The text pack comes in the HAP: the
// input method runs in a sandbox of its own and does not see what this page could import into the app's files.
@Entry
@ComponentV2
struct Index {
  build() {
    Column({ space: 16 }) {
      Text('幽默输入法').fontSize(28).fontWeight(FontWeight.Bold)
      Text('鸿蒙测试版：26 键全拼，候选和学词。文字包已在安装包里。').fontSize(16)
      Text('到「设置 → 系统 → 输入法」里打开幽默输入法，选「完整体验模式」，再选作当前输入法。')
        .fontSize(14)
        .fontColor('#57606A')
      Button('设置')
        .onClick(() => this.getUIContext().getRouter().pushUrl({ url: 'pages/Settings' }))
        .id('open-settings')
      Text('试一试').fontSize(16).fontWeight(FontWeight.Medium)
      // one field of each kind the keyboard treats apart: several lines, and those whose keys type themselves
      TextArea({ placeholder: '多行：打拼音，回车换行' }).height(96).id('try-lines')
      TextInput({ placeholder: '邮箱：字母和 . 原样' }).type(InputType.Email).id('try-email')
      TextInput({ placeholder: '网址' }).type(InputType.URL).id('try-url')
      TextInput({ placeholder: '数字' }).type(InputType.Number).id('try-number')
    }
    .padding(24)
    .width('100%')
    .height('100%')
    .alignItems(HorizontalAlign.Start)
  }
}
