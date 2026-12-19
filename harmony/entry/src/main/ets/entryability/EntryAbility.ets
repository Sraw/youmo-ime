import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { process } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { router as routing, window } from '@kit.ArkUI';
import { shareClip } from '../common/ClipShare';
import { HOME_PAGE, KEYBOARD_PAGES } from '../common/InputMethods';
import { PanelAsk, takesPlace, TopPage } from '../common/QuickPhrases';
import { Restores } from '../common/Restores';
import { SettingsStore, Writer } from '../common/Settings';
import { asksUat, uatDo, uatPage, uatTurn } from './UatReset';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class EntryAbility extends UIAbility {
  private stage: window.WindowStage | undefined = undefined;
  // the keyboard's 输入法 and its gate ask for a page
  private page: string = '';
  private params: PanelAsk = new PanelAsk(undefined, undefined);
  // started to clear or set the data (UatReset), with no page: one would hold the settings as they were and write them back
  private resetting: boolean = false;
  private first: string = 'pages/Index';

  // the data directory found (only asynchronously) before a page reads the phrases
  onCreate(want: Want, _launch: AbilityConstant.LaunchParam): void {
    if (asksUat(want)) {
      this.resetting = true;
      uatDo(this.context, want).then((did: string) => hilog.info(DOMAIN, TAG, 'uat: %{public}s', did))
        .catch((e: Error) => hilog.error(DOMAIN, TAG, 'uat: not reset: %{public}s', e.message))
        // its page stays blank
        .finally(() => this.context.terminateSelf());
      return;
    }
    this.first = uatPage(want, this.first);
    this.asked(want);
    SettingsStore.of(this.context, Writer.APP).migrate()
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
    Restores.start(this.context);
  }

  onNewWant(want: Want, _launch: AbilityConstant.LaunchParam): void {
    this.asked(want);
    this.openPage();
    uatTurn(want, this.stage);
  }

  private asked(want: Want): void {
    // the keyboard's asks alone: another app could put the user's clips up to share or on their pages. The system
    // fills the caller in; the keyboard is this app's, so its uid
    if (want.parameters?.['ohos.aafwk.param.callerUid'] !== process.uid) {
      this.page = '';
      this.params = new PanelAsk(undefined, undefined);
      return;
    }
    const page = want.parameters?.['page'];
    this.page = KEYBOARD_PAGES.find((p: string) => p === page) ?? '';
    this.params = new PanelAsk(want.parameters?.['clip'], want.parameters?.['add'], want.parameters?.['scroll'],
      want.parameters?.['folder']);
    const share = want.parameters?.['share'];
    if (typeof share === 'number') {
      shareClip(this.context, share);
    }
  }

  private openPage(): void {
    const stage = this.stage;
    if (this.page.length === 0 || stage === undefined) {
      return;
    }
    const page = this.page;
    this.page = '';
    try {
      const ui = stage.getMainWindowSync().getUIContext();
      const router = ui.getRouter();
      const top = router.getState().path + router.getState().name;
      const ask = this.params;
      if (ask.clip !== undefined || ask.add || ask.scroll !== undefined) {
        const to: routing.RouterOptions = { url: page, params: ask };
        (takesPlace(top, TopPage.changed()) ? router.replaceUrl(to) : router.pushUrl(to)).catch((e: Error) => {
          hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message);
          ui.getPromptAction().showToast({ message: '没能打开：先返回，关掉几个没存的编辑页' });
        });
      } else if (top !== page) {
        // the home page brought up from under the others, which stay as they are
        router.pushUrl({ url: page }, page === HOME_PAGE ? routing.RouterMode.Single : routing.RouterMode.Standard)
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message));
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
    windowStage.loadContent(this.first, (err) => {
      if (err.code) {
        hilog.error(DOMAIN, TAG, 'page: %{public}s', JSON.stringify(err));
        return;
      }
      this.stage = windowStage;
      this.openPage();
    });
  }
}
