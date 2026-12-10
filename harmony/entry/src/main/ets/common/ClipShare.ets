// The clipboard's 分享 (Android's ClipboardWindow.onShare): the system's share panel opens only from an ability's
// context, not the keyboard's, so the keyboard asks the app to show it.
import { common } from '@kit.AbilityKit';
import { uniformTypeDescriptor as utd } from '@kit.ArkData';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { systemShare } from '@kit.ShareKit';
import { Clips } from 'libyoumo_ohos.so';
import { CLIPBOARD_DIR } from './RestoreFiles';
import { SettingsStore, Writer } from './Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** The clip [id] to the share panel, once the data directory is found; said where it is gone. */
export function shareClip(context: common.UIAbilityContext, id: number): void {
  const store = SettingsStore.of(context, Writer.APP);
  store.migrate().then(() => {
    const clip = new Clips(store.dataFiles.path(CLIPBOARD_DIR)).get(id);
    if (clip === null) {
      throw new Error('gone');
    }
    const data = new systemShare.SharedData({ utd: utd.UniformDataType.PLAIN_TEXT, content: clip.text });
    return new systemShare.ShareController(data).show(context, {
      previewMode: systemShare.SharePreviewMode.DEFAULT,
      selectionMode: systemShare.SelectionMode.SINGLE
    });
  }).catch((e: Error) => hilog.error(DOMAIN, TAG, 'share: %{public}s', e.message));
}
