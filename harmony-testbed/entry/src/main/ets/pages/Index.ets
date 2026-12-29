// The testbed's pages: every kind of field a keyboard meets, each with an id and a label saying what it tests. Every
// event goes to the page's log and to hilog (tag Testbed) as one JSON a line; a password's field logs lengths only.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { inputMethod } from '@kit.IMEKit';
import { webview } from '@kit.ArkWeb';
import { BusinessError } from '@kit.BasicServicesKit';

const PAGES: string[] = ['types', 'enter', 'limits', 'behavior', 'chat', 'web', 'custom', 'quiet'];
const PAGE_NAMES: string[] = ['输入类型', '回车动作', '长度和过滤', '应用行为', '聊天', '网页', '自绘框（终端）', '不叫键盘的框'];
// the address bar's completions, as a browser's
const SITES: string[] = ['www.baidu.com', 'www.bilibili.com', 'github.com', 'example.com/中文路径'];

class Ev {
  page: string = '';
  field: string = '';
  event: string = '';
  t: number = 0;
  text?: string;
  before?: string;
  length?: number;
  selStart?: number;
  selEnd?: number;
  preview?: string;
  focused?: boolean;
  enterKey?: number;
  detail?: string;
}

class Spec {
  id: string = '';
  label: string = '';
  type?: InputType;
  enter?: EnterKeyType;
  password?: boolean;
  // the field an app's Next or Previous moves to: ArkUI moves no focus by itself, it only ends the editing
  to?: string;
}

@CustomDialog
struct FieldDialog {
  controller?: CustomDialogController;
  onText: (v: string) => void = () => {};

  build() {
    Column({ space: 8 }) {
      Text('dialog_field：对话框里的框')
      TextInput({ placeholder: 'dialog_field' }).id('dialog_field').onChange((v: string) => this.onText(v))
      Button('关闭').onClick(() => this.controller?.close())
    }.padding(16)
  }
}

@Entry
@Component
struct Index {
  @StorageLink('page') page: string = '';
  @State log: string[] = [];
  @State texts: Map<string, string> = new Map();
  @State chat: string[] = [];
  @State sheet: boolean = false;
  @State custom: string = '';
  private addressTyped: string = '';
  // the completion the app just set, whose own onChange is no typing
  private addressSet: string = '';
  @State refocusShown: boolean = true;
  private web: webview.WebviewController = new webview.WebviewController();
  private ctl: Map<string, TextInputController> = new Map();
  private ime?: inputMethod.InputMethodController;
  private dialog: CustomDialogController = new CustomDialogController({
    builder: FieldDialog({ onText: (v: string) => this.note('dialog_field', 'text', v, false) })
  });

  aboutToDisappear(): void {
    this.ime?.detach();
  }

  emit(e: Ev): void {
    e.page = this.page;
    e.t = Date.now();
    const line = JSON.stringify(e);
    hilog.info(0x7357, 'Testbed', '%{public}s', line);
    this.log = [line].concat(this.log.slice(0, 59));
  }

  note(field: string, event: string, text: string, password: boolean, preview?: string): void {
    const e = new Ev();
    e.field = field;
    e.event = event;
    const before = this.texts.get(field) ?? '';
    if (password) {
      e.length = text.length;
      e.detail = `before ${before.length}`;
    } else {
      e.text = text;
      e.before = before;
      e.preview = preview;
    }
    // what the app did is logged, not the field's text
    if (event === 'text') {
      this.texts.set(field, text);
    }
    this.emit(e);
  }

  controllerOf(id: string): TextInputController {
    let c = this.ctl.get(id);
    if (c === undefined) {
      c = new TextInputController();
      this.ctl.set(id, c);
    }
    return c;
  }

  selected(field: string, a: number, b: number): void {
    const e = new Ev();
    e.field = field;
    e.event = 'selection';
    e.selStart = a;
    e.selEnd = b;
    this.emit(e);
  }

  @Builder
  field(s: Spec) {
    Column() {
      Text(`${s.id}：${s.label}`).fontSize(12).fontColor('#666')
      TextInput({ placeholder: s.label, text: this.texts.get(s.id) ?? '', controller: this.controllerOf(s.id) })
        .id(s.id)
        .type(s.type ?? InputType.Normal)
        .enterKeyType(s.enter ?? EnterKeyType.Done)
        .onChange((v: string, preview?: PreviewText) => this.note(s.id, 'text', v, s.password === true, preview?.value))
        .onTextSelectionChange((a: number, b: number) => this.selected(s.id, a, b))
        .onEditChange((on: boolean) => {
          const e = new Ev();
          e.field = s.id;
          e.event = 'focus';
          e.focused = on;
          this.emit(e);
        })
        .onSubmit((k: EnterKeyType) => {
          const e = new Ev();
          e.field = s.id;
          e.event = 'action';
          e.enterKey = k;
          this.emit(e);
          if (s.to !== undefined) {
            this.getUIContext().getFocusController().requestFocus(s.to);
            this.note(s.id, 'app', `requestFocus ${s.to}`, false);
          }
        })
    }.alignItems(HorizontalAlign.Start).width('100%')
  }

  @Builder
  types() {
    this.field({ id: 'text', label: '普通文本 Normal' })
    this.field({ id: 'number', label: '数字 Number', type: InputType.Number })
    this.field({ id: 'decimal', label: '小数 NUMBER_DECIMAL', type: InputType.NUMBER_DECIMAL })
    this.field({ id: 'phone', label: '电话 PhoneNumber', type: InputType.PhoneNumber })
    this.field({ id: 'email', label: '邮箱 Email', type: InputType.Email })
    this.field({ id: 'url', label: '网址 URL（地址栏）', type: InputType.URL, enter: EnterKeyType.Go })
    this.field({ id: 'user_name', label: '用户名 USER_NAME', type: InputType.USER_NAME })
    this.field({ id: 'pw', label: '密码 Password（只记长度）', type: InputType.Password, password: true })
    this.field({ id: 'pw_new', label: '新密码 NEW_PASSWORD', type: InputType.NEW_PASSWORD, password: true })
    this.field({ id: 'pw_number', label: '数字密码 NUMBER_PASSWORD', type: InputType.NUMBER_PASSWORD, password: true })
    this.field({ id: 'otp', label: '验证码 ONE_TIME_CODE', type: InputType.ONE_TIME_CODE })
    Text('multiline：多行 TextArea（回车换行）').fontSize(12).fontColor('#666')
    TextArea({ placeholder: '多行' }).id('multiline').height(80)
      .onChange((v: string) => this.note('multiline', 'text', v, false))
  }

  @Builder
  enters() {
    this.field({ id: 'ime_go', label: '回车 Go', enter: EnterKeyType.Go })
    this.field({ id: 'ime_search', label: '回车 Search', enter: EnterKeyType.Search })
    this.field({ id: 'ime_send', label: '回车 Send', enter: EnterKeyType.Send })
    this.field({ id: 'ime_next', label: '回车 Next（应用把焦点给下一个框）', enter: EnterKeyType.Next, to: 'ime_previous' })
    this.field({ id: 'ime_previous', label: '回车 PREVIOUS（应用把焦点给上一个框）', enter: EnterKeyType.PREVIOUS, to: 'ime_next' })
    this.field({ id: 'ime_done', label: '回车 Done', enter: EnterKeyType.Done })
    this.field({ id: 'ime_newline', label: '回车 NEW_LINE（单行框）', enter: EnterKeyType.NEW_LINE })
  }

  @Builder
  limits() {
    Text('max10：maxLength 10').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '最多 10 个字' }).id('max10').maxLength(10)
      .onChange((v: string) => this.note('max10', 'text', v, false))
    Text('no_digits：inputFilter 不许数字').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '数字被滤掉' }).id('no_digits')
      .inputFilter('[^0-9]', (dropped: string) => this.note('no_digits', 'filtered', dropped, false))
      .onChange((v: string) => this.note('no_digits', 'text', v, false))
    Text('han_only：inputFilter 只许汉字').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '只留汉字' }).id('han_only')
      .inputFilter('[\\u4e00-\\u9fa5]', (dropped: string) => this.note('han_only', 'filtered', dropped, false))
      .onChange((v: string) => this.note('han_only', 'text', v, false))
  }

  // an address bar: what is typed is completed to a site, the completion selected, as a browser's
  rewriteAddress(v: string): void {
    // what was typed, not the completion: a key replacing the selected completion makes the text shorter, a backspace too
    this.note('address', 'text', v, false);
    if (v === this.addressSet) {
      this.addressSet = '';
      return;
    }
    const typed = this.addressTyped;
    this.addressTyped = v;
    if (v.length <= typed.length) {
      return;
    }
    const site = SITES.find((s: string) => s.startsWith(v) && s !== v);
    if (site !== undefined) {
      this.addressSet = site;
      this.texts.set('address', site);
      this.texts = new Map(this.texts);
      const c = this.controllerOf('address');
      // after the new text is laid out: a selection set in the same frame is lost to the caret the text update puts at the end
      setTimeout(() => c.setTextSelection(v.length, site.length), 100);
      this.note('address', 'app', site, false);
    }
  }

  rewrite(id: string, v: string, to: string): void {
    this.note(id, 'text', v, false);
    if (to !== v) {
      this.texts.set(id, to);
      this.texts = new Map(this.texts);
      this.note(id, 'app', to, false);
    }
  }

  @Builder
  behavior() {
    Text('address：像浏览器地址栏，打 www.b 补全成网址并选中补上的部分').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '地址栏', text: this.texts.get('address') ?? '', controller: this.controllerOf('address') })
      .id('address').type(InputType.URL).enterKeyType(EnterKeyType.Go)
      .onChange((v: string) => this.rewriteAddress(v))
      .onTextSelectionChange((a: number, b: number) => this.selected('address', a, b))
      .onSubmit(() => this.note('address', 'action', this.texts.get('address') ?? '', false))
    Text('upper：应用把字母改成大写').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '转大写', text: this.texts.get('upper') ?? '' }).id('upper')
      .onChange((v: string) => this.rewrite('upper', v, v.toUpperCase()))
    Text('phone_format：手机号改成 3-4-4 加空格').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '手机号', text: this.texts.get('phone_format') ?? '' }).id('phone_format').type(InputType.PhoneNumber)
      .onChange((v: string) => {
        const d = v.replace(/\D/g, '').slice(0, 11);
        this.rewrite('phone_format', v, [d.slice(0, 3), d.slice(3, 7), d.slice(7)].filter((p: string) => p.length > 0).join(' '));
      })
    Text('settext_echo：每次变化应用把同样的文字再设一次').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '设回同样文字', text: this.texts.get('settext_echo') ?? '' }).id('settext_echo')
      .onChange((v: string) => {
        this.note('settext_echo', 'text', v, false);
        this.texts = new Map(this.texts);
      })
    if (this.refocusShown) {
      this.field({ id: 'refocus', label: '按下面的按钮：失焦 2 秒再回来' })
    }
    Row({ space: 8 }) {
      Button('失焦 2 秒再聚焦').focusable(false).id('refocus_go').onClick(() => {
        this.getUIContext().getFocusController().clearFocus();
        this.note('refocus', 'app', 'clearFocus', false);
        setTimeout(() => {
          this.getUIContext().getFocusController().requestFocus('refocus');
          this.note('refocus', 'app', 'requestFocus', false);
        }, 2000);
      })
      Button('移走再放回').focusable(false).id('refocus_remove').onClick(() => {
        this.refocusShown = false;
        setTimeout(() => this.refocusShown = true, 1000);
      })
    }
    Row({ space: 8 }) {
      Button('对话框').focusable(false).id('open_dialog').onClick(() => this.dialog.open())
      Button('半模态').focusable(false).id('open_sheet').onClick(() => this.sheet = true)
    }
    .bindSheet($$this.sheet, this.sheetBody(), { height: 300, title: { title: 'sheet_field' } })
  }

  @Builder
  sheetBody() {
    Column() {
      this.field({ id: 'sheet_field', label: '半模态弹层里的框' })
    }.padding(16)
  }

  send(id: string, clearBy: string): void {
    const text = this.texts.get(id) ?? '';
    if (text.length === 0) {
      return;
    }
    this.chat = this.chat.concat([text]);
    this.note(id, 'send', text, false);
    if (clearBy === 'delete') {
      this.controllerOf(id).deleteText();
    }
    this.texts.set(id, '');
    this.texts = new Map(this.texts);
  }

  @Builder
  chats() {
    List() {
      ForEach(this.chat, (m: string) => ListItem() {
        Text(m).padding(6).backgroundColor('#DDEEFF').borderRadius(6).margin(2)
      })
    }.height(160).width('100%').border({ width: 1, color: '#CCC' })
    Text('chat_clear：回车发送，应用把框设成空').fontSize(12).fontColor('#666')
    Row({ space: 4 }) {
      TextInput({ placeholder: '聊天', text: this.texts.get('chat_clear') ?? '', controller: this.controllerOf('chat_clear') })
        .id('chat_clear').layoutWeight(1).enterKeyType(EnterKeyType.Send)
        .onChange((v: string) => this.note('chat_clear', 'text', v, false))
        // as a chat app's: ArkUI ends the editing at Send otherwise, and the keyboard goes with it
        .onSubmit((_: EnterKeyType, e?: SubmitEvent) => {
          e?.keepEditableState();
          this.send('chat_clear', 'set');
        })
      Button('发送').focusable(false).id('chat_send').onClick(() => this.send('chat_clear', 'set'))
    }
    Text('chat_delete：回车发送，应用用 controller.deleteText() 清空').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '聊天（deleteText）', text: this.texts.get('chat_delete') ?? '', controller: this.controllerOf('chat_delete') })
      .id('chat_delete').enterKeyType(EnterKeyType.Send)
      .onChange((v: string) => this.note('chat_delete', 'text', v, false))
      // as a chat app's: ArkUI ends the editing at Send otherwise, and the keyboard goes with it
      .onSubmit((_: EnterKeyType, e?: SubmitEvent) => {
        e?.keepEditableState();
        this.send('chat_delete', 'delete');
      })
    Text('chat_area：多行聊天框，回车发送（keepEditableState 不收键盘）').fontSize(12).fontColor('#666')
    TextArea({ placeholder: '多行聊天', text: this.texts.get('chat_area') ?? '' })
      .id('chat_area').height(64).enterKeyType(EnterKeyType.Send)
      .onChange((v: string) => this.note('chat_area', 'text', v, false))
      .onSubmit((_: EnterKeyType, e?: SubmitEvent) => {
        e?.keepEditableState();
        this.send('chat_area', 'set');
      })
  }

  @Builder
  webPage() {
    Web({ src: $rawfile('web.html'), controller: this.web })
      .id('web')
      .width('100%')
      .height(900)
      .onConsole((e: OnConsoleEvent) => {
        const line = e.message.getMessage();
        hilog.info(0x7357, 'Testbed', '%{public}s', line.replace('{', `{"page":"web","t":${Date.now()},`));
        this.log = [line].concat(this.log.slice(0, 59));
        return true;
      })
  }

  // a field of its own drawing, as a terminal's: the keyboard attached through InputMethodController, text and keys
  // taken from its callbacks
  async attachCustom(asks: boolean = true): Promise<void> {
    const ime = inputMethod.getController();
    this.ime = ime;
    const cfg: inputMethod.TextConfig = {
      inputAttribute: { textInputType: inputMethod.TextInputType.TEXT, enterKeyType: inputMethod.EnterKeyType.NONE }
    };
    // listeners only once attached: before, on() throws "input method client detached"
    try {
      await ime.attach(asks, cfg);
    } catch (e) {
      const err = e as BusinessError;
      this.note('terminal', 'app', `attach failed: ${err.code} ${err.message}`, false);
      return;
    }
    ime.off('insertText');
    ime.off('deleteLeft');
    ime.off('sendFunctionKey');
    ime.on('insertText', (t: string) => {
      this.custom += t;
      this.note('terminal', 'text', this.custom, false);
    });
    ime.on('deleteLeft', (n: number) => {
      this.custom = this.custom.slice(0, Math.max(0, this.custom.length - n));
      this.note('terminal', 'text', this.custom, false);
    });
    ime.on('sendFunctionKey', (k: inputMethod.FunctionKey) => {
      const e = new Ev();
      e.field = 'terminal';
      e.event = 'action';
      e.enterKey = k.enterKeyType;
      this.emit(e);
      this.custom += '\n$ ';
    });
    this.note('terminal', 'app', asks ? 'attach' : 'attach without the keyboard', false);
  }

  // fields an app focuses, or attaches to, without asking for a keyboard
  @Builder
  quietPage() {
    Text('quiet：enableKeyboardOnFocus(false)，按钮给焦点时不叫键盘；手指点它照常出来').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '不叫键盘' }).id('quiet').enableKeyboardOnFocus(false)
      .onChange((v: string) => this.note('quiet', 'text', v, false))
      .onEditChange((on: boolean) => this.note('quiet', 'app', on ? 'editing' : 'not editing', false))
    Button('给 quiet 焦点').focusable(false).id('quiet_focus').onClick(() => {
      this.getUIContext().getFocusController().requestFocus('quiet');
      this.note('quiet', 'app', 'requestFocus', false);
    })
    Text('own_keys：customKeyboard，应用自己的键盘').fontSize(12).fontColor('#666')
    TextInput({ placeholder: '自带键盘' }).id('own_keys').customKeyboard(this.ownKeys())
    Button('attach(false)').focusable(false).id('quiet_attach').onClick(() => { this.attachCustom(false); })
    Button('detach').focusable(false).id('quiet_detach').onClick(() => { this.ime?.detach(); })
  }

  @Builder
  ownKeys() {
    Text('应用自己的键盘').height(200).width('100%').backgroundColor('#EEE')
  }

  @Builder
  customPage() {
    Text('terminal：自绘的框（像终端），点一下用 InputMethodController.attach 叫键盘').fontSize(12).fontColor('#666')
    Text(this.custom.length > 0 ? this.custom : '$ ').id('terminal').width('100%').height(200).padding(8)
      .fontFamily('monospace').fontColor('#0F0').backgroundColor('#111').align(Alignment.TopStart)
      .onClick(() => { this.attachCustom(); })
    Button('收起（detach）').focusable(false).id('terminal_detach').onClick(() => {
      this.ime?.detach();
      this.note('terminal', 'app', 'detach', false);
    })
  }

  build() {
    Column() {
      Row({ space: 4 }) {
        if (this.page !== '') {
          Button('←').focusable(false).id('back').onClick(() => this.page = '')
        }
        Text(this.page === '' ? '输入测试台' : `${PAGE_NAMES[PAGES.indexOf(this.page)] ?? this.page}（${this.page}）`)
          .fontSize(18).fontWeight(FontWeight.Bold)
      }.width('100%').padding({ top: 36, left: 12, right: 12, bottom: 4 })
      Scroll() {
        Column({ space: 6 }) {
          if (this.page === '') {
            ForEach(PAGES, (p: string, i: number) => {
              Button(`${PAGE_NAMES[i]}（${p}）`).id(`page_${p}`).width('100%').onClick(() => this.page = p)
            })
          } else if (this.page === 'types') {
            this.types()
          } else if (this.page === 'enter') {
            this.enters()
          } else if (this.page === 'limits') {
            this.limits()
          } else if (this.page === 'behavior') {
            this.behavior()
          } else if (this.page === 'chat') {
            this.chats()
          } else if (this.page === 'web') {
            this.webPage()
          } else if (this.page === 'custom') {
            this.customPage()
          } else if (this.page === 'quiet') {
            this.quietPage()
          }
          if (this.page !== '') {
            Text('事件记录（新的在上面）').fontSize(12).margin({ top: 12 })
            Text(this.log.slice(0, 20).join('\n')).id('log').fontSize(10).fontColor('#444').width('100%')
            Blank().height(400)
          }
        }.padding(12).alignItems(HorizontalAlign.Start)
      }.layoutWeight(1).align(Alignment.Top)
    }.width('100%').height('100%')
  }
}
