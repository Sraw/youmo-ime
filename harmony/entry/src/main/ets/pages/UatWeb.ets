// uat.py's web field, in its build alone (UatReset.uatPage): ArkWeb tells a deletion a character at a time and reads
// late, unlike ArkUI's fields. Each change of the field goes to hilog as `youmo-web: <text>|<after the cursor>`.
import { webview } from '@kit.ArkWeb';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { INSETS } from '../common/Look';

import { WEB_TYPE } from '../entryability/UatReset';

const PAGE = (type: string): string => '<!doctype html><meta name=viewport content="width=device-width"><body style="margin:0">' +
  `<input id=text type=${type} autocomplete=off style="display:block;box-sizing:border-box;width:100%;height:100vh;font-size:20px">` +
  '<script>const e=document.getElementById("text");for(const t of ["input","selectionchange"])e.addEventListener(t,()=>' +
  'console.log("youmo-web: "+e.value.slice(0,e.selectionStart)+"|"+e.value.slice(e.selectionStart)));</script>';

@Entry
@Component
struct UatWeb {
  private web: webview.WebviewController = new webview.WebviewController();

  build() {
    Column() {
      Web({ src: '', controller: this.web })
        .id('uat-web')
        .width('100%')
        .height('40%')
        .onControllerAttached(() => this.web.loadData(PAGE(AppStorage.get<string>(WEB_TYPE) ?? 'text'), 'text/html', 'UTF-8'))
        .onConsole((e: OnConsoleEvent) => {
          hilog.info(0x5971, 'youmo', '%{public}s', e.message.getMessage());
          return true;
        })
    }
    .padding({ top: INSETS.top })
    .width('100%')
    .height('100%')
    .backgroundColor($r('sys.color.background_primary'))
  }
}
