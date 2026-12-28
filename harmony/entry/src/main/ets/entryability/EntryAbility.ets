import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { process } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { router as routing, uiObserver, window } from '@kit.ArkUI';
import { AskedPage } from '../common/AskedPage';
import { shareClip } from '../common/ClipShare';
import { GuideTurn } from '../common/Guide';
import { CategoryAsk, HOME_PAGE, KEYBOARD_PAGES } from '../common/InputMethods';
import { openJournal } from '../common/Journal';
import { kindOf } from '../common/OpenedKind';
import { inGroup, linked, NOT_ONE, OpenedFiles, openedUri, pageFor, pathOf } from '../common/OpenedFiles';
import { PanelAsk, takesPlace, TopPage } from '../common/QuickPhrases';
import { Restores } from '../common/Restores';
import { SettingsStore, Writer } from '../common/Settings';
import { GROUP } from '../common/SettingsFiles';
import { asksUat, uatDo, uatLook, uatPage, uatTurn } from './UatReset';
import { INSETS } from '../common/Look';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export default class EntryAbility extends UIAbility {
  private stage: window.WindowStage | undefined = undefined;
  // the keyboard's 输入法 and its gate ask for a page
  private page: AskedPage = new AskedPage((page: string, ask: PanelAsk) => this.openPage(page, ask));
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
    uatLook(want, this.context);
    this.asked(want);
    const store = SettingsStore.of(this.context, Writer.APP);
    store.migrate().then(() => openJournal(store, false))
      .catch((e: Error) => hilog.error(DOMAIN, TAG, 'settings: move: %{public}s', e.message));
    Restores.start(this.context);
  }

  onNewWant(want: Want, _launch: AbilityConstant.LaunchParam): void {
    this.asked(want);
    uatTurn(want, this.stage);
    uatLook(want, this.context);
  }

  private asked(want: Want): void {
    GuideTurn.opened(false);
    const uri = openedUri(want.action, want.uri, this.context.abilityInfo.bundleName, pathOf, linked);
    if (uri !== undefined) {
      GuideTurn.opened(true);
      this.context.getGroupDir(GROUP).catch(() => '').then((group: string) => {
        if (inGroup(pathOf(uri), group ?? '')) {
          return;
        }
        const page = pageFor(kindOf(uri));
        OpenedFiles.give(page, uri);
        this.page.want(page, new PanelAsk(undefined, undefined));
      });
      return;
    }
    // the keyboard's asks alone: another app could put the user's clips up to share or on their pages. The system
    // fills the caller in; the keyboard is this app's, so its uid
    if (want.parameters?.['ohos.aafwk.param.callerUid'] !== process.uid) {
      this.page.want('', new PanelAsk(undefined, undefined));
      return;
    }
    const page = want.parameters?.['page'];
    GuideTurn.opened(KEYBOARD_PAGES.some((p: string) => p === page) || want.parameters?.['share'] !== undefined);
    this.page.want(KEYBOARD_PAGES.find((p: string) => p === page) ?? '', new PanelAsk(want.parameters?.['clip'],
      want.parameters?.['add'], want.parameters?.['scroll'], want.parameters?.['folder'],
      want.parameters?.['phrase'], want.parameters?.['key'], want.parameters?.['note'],
      want.parameters?.['list'], want.parameters?.['layout']));
    const share = want.parameters?.['share'];
    if (typeof share === 'number') {
      shareClip(this.context, share);
    }
  }

  private openPage(page: string, ask: PanelAsk): void {
    const stage = this.stage;
    if (stage === undefined) {
      return;
    }
    try {
      const ui = stage.getMainWindowSync().getUIContext();
      const router = ui.getRouter();
      const top = router.getState().path + router.getState().name;
      if (page === NOT_ONE) {
        ui.getPromptAction().showToast({ message: '不是能导入的文件' });
      } else if (OpenedFiles.waits(page) && page === HOME_PAGE) {
        (top === page ? Promise.resolve() : router.pushUrl({ url: page }, routing.RouterMode.Single)).then(() => OpenedFiles.home())
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message));
      } else if (ask.clip !== undefined || ask.add || ask.folder !== undefined || ask.scroll !== undefined || ask.list !== undefined || ask.phrase !== undefined ||
        OpenedFiles.waits(page)) {
        const to: routing.RouterOptions = { url: page, params: ask };
        (takesPlace(top, TopPage.changed(), top === page && OpenedFiles.waits(page)) ? router.replaceUrl(to) : router.pushUrl(to)).catch((e: Error) => {
          hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message);
          ui.getPromptAction().showToast({ message: '没能打开：先返回，关掉几个没存的编辑页' });
        });
      } else if (page.includes('?')) {
        const at = page.split('?');
        const ask: CategoryAsk = { cat: at[1] };
        if (top !== at[0] || (router.getState().params as CategoryAsk | undefined)?.cat !== ask.cat) {
          router.pushUrl({ url: at[0], params: ask }).catch((e: Error) => hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message));
        }
      } else if (top !== page) {
        // the home page brought up from under the others, which stay as they are
        router.pushUrl({ url: page }, page === HOME_PAGE ? routing.RouterMode.Single : routing.RouterMode.Standard)
          .catch((e: Error) => hilog.error(DOMAIN, TAG, 'page: %{public}s', e.message));
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'page: %{public}s', (e as Error).message);
    }
  }

  // back at the front: a start by the keyboard or with a file has said so itself
  onForeground(): void {
    GuideTurn.due = true;
  }

  onWindowStageDestroy(): void {
    this.stage = undefined;
    this.page.gone();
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
      this.underBars(windowStage);
      this.whenFirstShows(windowStage);
    });
  }

  // loadContent may answer before the first page is made
  private whenFirstShows(stage: window.WindowStage): void {
    try {
      const ui = stage.getMainWindowSync().getUIContext();
      if (ui.getRouter().getLength() !== '0') {
        this.page.firstShows();
        return;
      }
      const observer = ui.getUIObserver();
      const shows = (page: uiObserver.RouterPageInfo): void => {
        if (page.state === uiObserver.RouterPageState.ON_PAGE_SHOW) {
          observer.off('routerPageUpdate', shows);
          this.page.firstShows();
        }
      };
      observer.on('routerPageUpdate', shows);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'first page: %{public}s', (e as Error).message);
      // else every page asked for later would be held
      this.page.firstShows();
    }
  }

  // laid out under the status bar and the gesture bar, each page padding itself by their heights (Look.ets's PageBar):
  // left to the system, a page's scroll drew under the clock
  private underBars(stage: window.WindowStage): void {
    try {
      const w = stage.getMainWindowSync();
      const vp = (px: number): number => w.getUIContext().px2vp(px);
      const take = (): void => {
        INSETS.top = vp(w.getWindowAvoidArea(window.AvoidAreaType.TYPE_SYSTEM).topRect.height);
        INSETS.bottom = vp(w.getWindowAvoidArea(window.AvoidAreaType.TYPE_NAVIGATION_INDICATOR).bottomRect.height);
        const cutout = w.getWindowAvoidArea(window.AvoidAreaType.TYPE_CUTOUT);
        INSETS.left = vp(cutout.leftRect.left + cutout.leftRect.width);
        INSETS.right = cutout.rightRect.width > 0 ? vp(w.getWindowProperties().windowRect.width - cutout.rightRect.left) : 0;
      };
      w.setWindowLayoutFullScreen(true).then(take).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'full screen: %{public}s', e.message));
      take();
      w.on('avoidAreaChange', () => take());
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'bars: %{public}s', (e as Error).message);
    }
  }
}
