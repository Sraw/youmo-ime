import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { router as routing, window } from '@kit.ArkUI';
import { HOME_PAGE, METHODS_PAGE } from '../common/InputMethods';
import { SettingsStore, Writer } from '../common/Settings';
import { asksUatReset, uatReset } from './UatReset';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class EntryAbility extends UIAbility {
  private stage: window.WindowStage | undefined = undefined;
  // the keyboard's 输入法 and its gate ask for a page
  private page: string = '';
  // started to clear the data (UatReset), with no page: one would hold the settings as they were and write them back
  private resetting: boolean = false;

  // the data directory found (only asynchronously) before a page reads the phrases
  onCreate(want: Want, _launch: AbilityConstant.LaunchParam): void {
    if (asksUatReset(want)) {
      this.resetting = true;
      uatReset(this.context).then(() => hilog.info(DOMAIN, TAG, 'uat: reset'))
        .catch((e: Error) => hilog.error(DOMAIN, TAG, 'uat: not reset: %{public}s', e.message))
        // its page stays blank
        .finally(() => this.context.terminateSelf());
      return;
    }
    this.asked(want);
    SettingsStore.of(this.context, Writer.APP).migrate()
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
  }

  onNewWant(want: Want, _launch: AbilityConstant.LaunchParam): void {
    this.asked(want);
    this.openPage();
  }

  private asked(want: Want): void {
    const page = want.parameters?.['page'];
    this.page = page === METHODS_PAGE ? METHODS_PAGE : page === HOME_PAGE ? HOME_PAGE : '';
  }

  private openPage(): void {
    const stage = this.stage;
    if (this.page.length === 0 || stage === undefined) {
      return;
    }
    const page = this.page;
    this.page = '';
    try {
      const router = stage.getMainWindowSync().getUIContext().getRouter();
      if (router.getState().path + router.getState().name !== page) {
        // the home page brought up from under the others, which stay as they are
        router.pushUrl({ url: page }, page === HOME_PAGE ? routing.RouterMode.Single : routing.RouterMode.Standard);
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'page: %{public}s', (e as Error).message);
    }
  }

  onWindowStageDestroy(): void {
    this.stage = undefined;
  }

  onWindowStageCreate(windowStage: window.WindowStage): void {
    if (this.resetting) {
      return;
    }
    windowStage.loadContent('pages/Index', (err) => {
      if (err.code) {
        hilog.error(DOMAIN, TAG, 'page: %{public}s', JSON.stringify(err));
        return;
      }
      this.stage = windowStage;
      this.openPage();
    });
  }
}
