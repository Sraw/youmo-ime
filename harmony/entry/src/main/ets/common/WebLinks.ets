// A web page the app sends the user to (the theme and layout makers, the privacy policy).
import { common, Want } from '@kit.AbilityKit';
import { UIContext } from '@kit.ArkUI';
import { pasteboard } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** [url] in the system's browser, by the want HarmonyOS documents for one (openLink looks for an app that claims the
 *  link first); then by openLink; where neither opens, the address is offered to copy. */
export function openWeb(ui: UIContext, url: string): void {
  const context = ui.getHostContext() as common.UIAbilityContext;
  const want: Want = { action: 'ohos.want.action.viewData', entities: ['entity.system.browsable'], uri: url };
  context.startAbility(want)
    .catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'browser: %{public}s', e.message);
      return context.openLink(url);
    })
    .catch((e: Error) => {
      hilog.warn(DOMAIN, TAG, 'link: %{public}s', e.message);
      offerCopy(ui, url);
    });
}

function offerCopy(ui: UIContext, url: string): void {
  try {
    ui.showAlertDialog({
      title: '打不开浏览器',
      message: `复制网址，到浏览器里打开：\n${url}`,
      primaryButton: { value: '取消', action: () => {} },
      secondaryButton: {
        value: '复制网址', action: () => {
          pasteboard.getSystemPasteboard().setData(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, url))
            .then(() => ui.getPromptAction().showToast({ message: '已复制' }))
            .catch((e: Error) => ui.getPromptAction().showToast({ message: `没能复制：${e.message}` }));
        }
      }
    });
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'link dialog: %{public}s', (e as Error).message);
  }
}
