import { UIAbility } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { window } from '@kit.ArkUI';
import { SettingsStore, Writer } from '../common/Settings';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class EntryAbility extends UIAbility {
  // the data directory found (only asynchronously) before a page reads the phrases, and old preferences moved
  onCreate(): void {
    SettingsStore.of(this.context, Writer.APP).migrate()
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
  }

  onWindowStageCreate(windowStage: window.WindowStage): void {
    windowStage.loadContent('pages/Index', (err) => {
      if (err.code) {
        hilog.error(DOMAIN, TAG, 'page: %{public}s', JSON.stringify(err));
      }
    });
  }
}
