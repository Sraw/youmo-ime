// The clipboard's 分享 (Android's ClipboardWindow.onShare): the system's share panel opens only from an ability's
// context, not the keyboard's, so the keyboard asks the app to show it.
import { common } from '@kit.AbilityKit';
import { uniformTypeDescriptor as utd } from '@kit.ArkData';
import { window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { systemShare } from '@kit.ShareKit';
import { Clips, keptTrouble } from 'libyoumo_ohos.so';
import { clipTrouble } from './ClipTroubles';
import { CLIPBOARD_DIR } from './RestoreFiles';
import { SettingsStore, Writer } from './Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const GONE = 'gone';

/** The clip [id] to the share panel, once the data directory is found; said where it is gone. */
export function shareClip(context: common.UIAbilityContext, id: number): void {
  const store = SettingsStore.of(context, Writer.APP);
  store.migrate().then(() => {
    const clip = new Clips(store.dataFiles.path(CLIPBOARD_DIR)).get(id);
    if (clip === null) {
      throw new Error(GONE);
    }
    const data = new systemShare.SharedData({ utd: utd.UniformDataType.PLAIN_TEXT, content: clip.text });
    return new systemShare.ShareController(data).show(context, {
      previewMode: systemShare.SharePreviewMode.DEFAULT,
      selectionMode: systemShare.SelectionMode.SINGLE
    });
  }).catch((e: Error) => {
    hilog.error(DOMAIN, TAG, 'share: %{public}s', e.message);
    const kind = keptTrouble(e.message);
    if (e.message === GONE || kind !== '') {
      // the app came up for this and would show nothing
      window.getLastWindow(context).then((w: window.Window) => {
        w.getUIContext().getPromptAction().showToast({ message: kind === '' ? '这一条已经删除' : clipTrouble(kind).said });
      }).catch((err: Error) => hilog.warn(DOMAIN, TAG, 'toast: %{public}s', err.message));
    }
  });
}
