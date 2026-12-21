import { describe, expect, it } from '@ohos/hypium';
import { AskedPage } from '../main/ets/common/AskedPage';
import { KEY_SWIPES_PAGE, SETTINGS_PAGE } from '../main/ets/common/InputMethods';
import { PanelAsk } from '../main/ets/common/QuickPhrases';

const NONE = new PanelAsk(undefined, undefined);

export default function askedPageTest() {
  describe('AskedPage', () => {
    it('waitsForTheFirstPage', 0, () => {
      const log: string[] = [];
      const asked = new AskedPage((page: string, ask: PanelAsk) => {
        log.push(`${page} ${ask.scroll}`);
      });
      asked.want(KEY_SWIPES_PAGE, new PanelAsk(undefined, undefined, 'nine'));
      log.push('first page');
      asked.firstShows();
      expect(log.join()).assertEqual(`first page,${KEY_SWIPES_PAGE} nine`);
    });

    it('askedTwiceBeforeItOpensTheLast', 0, () => {
      const log: string[] = [];
      const asked = new AskedPage((page: string) => {
        log.push(page);
      });
      asked.want(KEY_SWIPES_PAGE, NONE);
      asked.want(SETTINGS_PAGE, NONE);
      asked.firstShows();
      asked.firstShows();
      expect(log.join()).assertEqual(SETTINGS_PAGE);
    });

    it('opensAtOnceWhileTheAppRuns', 0, () => {
      const log: string[] = [];
      const asked = new AskedPage((page: string) => {
        log.push(page);
      });
      asked.firstShows();
      asked.want('', NONE);
      asked.want(SETTINGS_PAGE, NONE);
      asked.want(SETTINGS_PAGE, NONE);
      expect(log.join()).assertEqual(`${SETTINGS_PAGE},${SETTINGS_PAGE}`);
    });

    // another app's start asks for none: what the keyboard asked for before it is dropped
    it('droppedByAStartWithNoPage', 0, () => {
      const log: string[] = [];
      const asked = new AskedPage((page: string) => {
        log.push(page);
      });
      asked.want(SETTINGS_PAGE, NONE);
      asked.want('', NONE);
      asked.firstShows();
      expect(log.length).assertEqual(0);
    });

    it('waitsAgainInANewWindow', 0, () => {
      const log: string[] = [];
      const asked = new AskedPage((page: string) => {
        log.push(page);
      });
      asked.firstShows();
      asked.gone();
      asked.want(SETTINGS_PAGE, NONE);
      expect(log.length).assertEqual(0);
      asked.firstShows();
      expect(log.join()).assertEqual(SETTINGS_PAGE);
    });
  });
}
