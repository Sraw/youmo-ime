import { describe, expect, it } from '@ohos/hypium';
import { GuideKept, GuidePicks, GuideShows, introVersions } from 'libyoumo_ohos.so';
import { updatedAt } from '../../../main/ets/common/AppVersion';
import { GuideAsk, guideKept, guideOpens, GuideTurn, GuideWalk, picksNow } from '../../../main/ets/common/Guide';
import { ENABLED_METHODS, ENGLISH, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME, storedAs, STROKE, WUBI } from '../../../main/ets/common/InputMethods';
import { PINYIN_KEYBOARD } from '../../../main/ets/common/Layouts';
import { Settings } from '../../../main/ets/common/Settings';
import { harnessCase } from './Strict';

type Puts = [string, string | boolean][];

const NEWEST = introVersions().pop() ?? '';
const FEATURES = ['f:stroke_filter', 'f:chaizi', 'f:swipe_keys'];

function now(): GuidePicks {
  return picksNow(new Settings());
}

function opens(kept: GuideKept, enabled: boolean, selected: boolean, skipped: boolean = false, by: string = 'launcher'): GuideShows {
  return guideOpens(kept, now(), enabled, selected, skipped, by, () => 'full');
}

function judged(s: Settings, enabled: boolean, puts: Puts = [], updated: boolean = false): GuideKept {
  return guideKept(s, enabled, updated, false, (all: Puts) => {
    puts.push(...all);
  });
}

function walked(ask: GuideAsk, enabled: boolean = false): GuideWalk {
  return new GuideWalk(ask, now(), 'full', enabled);
}

export default function guideHarnessTest() {
  describe('GuideHarness', () => {
    // @Uat("GD-01", "GD-05", "GD-12", "GD-15", "SET-01")
    it('aNewInstallIsLedAndAnUpdateToldWhatIsNew', 0, async () => harnessCase('GuideHarness/aNewInstallIsLedAndAnUpdateToldWhatIsNew', () => {
      const puts: Puts = [];
      const fresh = judged(new Settings(), false, puts);
      expect(JSON.stringify(puts)).assertEqual(JSON.stringify([['guide_pending', true], ['guide_step', ''], ['intro_seen', NEWEST]]));
      expect(opens(fresh, false, false).kind).assertEqual('full');
      expect(`${updatedAt(1798253945386, 1798253946450)} ${updatedAt(1798253945386, 1798340346450)}`).assertEqual('false true');
      // the keyboard turned on in the system's settings, and typed with, before the app was ever opened
      const keyboard = new Settings();
      keyboard.imeWritten = true;
      expect(judged(keyboard, true).guidePending).assertTrue();
      expect(judged(new Settings(), false, [], true).guidePending).assertTrue();
      // a setting written, the keyboard on in an app updated, words answered: each a sign of use before
      const wrote = new Settings();
      wrote.written = true;
      const typed = new Settings();
      typed.words = JSON.stringify({ at: 5 });
      [judged(wrote, false), judged(typed, false), judged(keyboard, false, [], true), judged(new Settings(), true, [], true)].forEach((kept: GuideKept) => {
        const shows = opens(kept, true, true);
        expect(`${shows.kind} ${shows.pages.map((p) => p.id).join()} ${shows.seen}`).assertEqual(`intro expanded_zones ${NEWEST}`);
      });
      // judged once: what appears later changes nothing
      const led = new Settings();
      led.introSeen = NEWEST;
      led.guidePending = true;
      led.written = true;
      const again: Puts = [];
      expect(judged(led, true, again).guidePending).assertTrue();
      expect(again.length).assertEqual(0);
    }));

    // @Uat("GD-11", "GD-13")
    it('nothingComesOverThePageAskedForNorAfterSkipping', 0, async () => harnessCase('GuideHarness/nothingComesOverThePageAskedForNorAfterSkipping', () => {
      const fresh = judged(new Settings(), false);
      expect(opens(fresh, false, false, false, 'keyboardRoute').kind).assertEqual('none');
      expect(opens(fresh, false, false, true).kind).assertEqual('none');
      const updated: GuideKept = { introSeen: '0.7.0', introNever: true, guidePending: false, guideStep: '' };
      expect(opens(updated, true, true).kind).assertEqual('none');
      GuideTurn.opened(true);
      expect(GuideTurn.take()).assertEqual('keyboardRoute');
      // the next return to the front is the launcher's
      expect(`${GuideTurn.due} ${GuideTurn.take()}`).assertEqual('false launcher');
    }));

    // @Uat("GD-01", "GD-06", "GD-07")
    it('theGuidesPagesInOrder', 0, async () => harnessCase('GuideHarness/theGuidesPagesInOrder', () => {
      const walk = walked({ shows: opens(judged(new Settings(), false), false, false) });
      expect(walk.pages().join()).assertEqual(['welcome', 'enable', 'select', 'ims'].concat(FEATURES).join());
      const seen: string[] = walk.pages().map((page: string) => {
        walk.page = page;
        return `${walk.title().length > 0} ${walk.skipSays(false, false)} ${walk.skipEnds()}`;
      });
      expect(seen.join('|')).assertEqual('true 跳过引导 true|true 跳过 false|true 跳过 false|true 跳过 false|' +
        'true 跳过介绍 true|true 跳过介绍 true|true 跳过介绍 true');
      expect(walk.isLast()).assertTrue();
      expect(JSON.stringify(walk.shown(undefined))).assertEqual('[["guide_step","f:swipe_keys"]]');
      expect(JSON.stringify(walk.ended())).assertEqual(JSON.stringify([['guide_pending', false], ['intro_seen', NEWEST]]));
      // a step done has nothing to skip
      walk.page = 'enable';
      expect(walk.skipSays(true, false)).assertEqual('');
      const back: GuideKept = { introSeen: NEWEST, introNever: false, guidePending: true, guideStep: 'ims' };
      expect(walked({ shows: opens(back, true, true) }).page).assertEqual('ims');
      expect(walked({ shows: opens(back, false, false) }).page).assertEqual('enable');
    }));

    // @Uat("GD-02", "GD-03", "GD-04", "GD-18", "GD-21")
    it('theTicksAreWrittenInTheirOrder', 0, async () => harnessCase('GuideHarness/theTicksAreWrittenInTheirOrder', () => {
      const ask: GuideAsk = { shows: opens(judged(new Settings(), false), false, false) };
      const walk = walked(ask);
      const choose = (k: string): [string, string][] => [[PINYIN_KEYBOARD, k]];
      expect(walk.writes(choose).length).assertEqual(0);
      walk.toggle(SHUANGPIN);
      walk.picks.scheme = 'Shoudao';
      walk.toggle(PINYIN);
      walk.toggle(WUBI);
      walk.page = 'ims';
      expect(`${walk.heard()} ${walk.tickSays(WUBI)} ${walk.tickSays(PINYIN)}`)
        .assertEqual(`第 4 页，共 ${walk.pages().length} 页，选中文输入法 已选，第 2 个 `);
      expect(JSON.stringify(walk.writes(choose))).assertEqual(JSON.stringify([[ENABLED_METHODS, JSON.stringify([SHUANGPIN, WUBI, ENGLISH])],
        [storedAs(SHUANGPIN_SCHEME), 'Shoudao']]));
      const nine = walked(ask);
      nine.picks.keyboard = 'NineKeys';
      expect(JSON.stringify(nine.writes(choose))).assertEqual('[["pinyin_keyboard","NineKeys"]]');
      expect(nine.pages().includes('f:chaizi_keys')).assertTrue();
      const none = walked(ask);
      none.toggle(PINYIN);
      expect(none.writes(choose).length).assertEqual(0);
    }));

    // @Uat("GD-08")
    it('aRestoreTakesTheTicksPlace', 0, async () => harnessCase('GuideHarness/aRestoreTakesTheTicksPlace', () => {
      const ask: GuideAsk = { shows: opens(judged(new Settings(), false), false, false) };
      const before = now();
      const restored: GuidePicks = { ims: [STROKE, PINYIN, ENGLISH], keyboard: 'NineKeys', scheme: 'Shoudao' };
      const touched = walked(ask);
      touched.toggle(SHUANGPIN);
      // the page come back to, nothing restored
      touched.read(now(), 'full');
      expect(touched.picks.ims.join()).assertEqual(`${PINYIN},${SHUANGPIN}`);
      // the ticks' own write
      touched.wrote({ ims: [PINYIN, SHUANGPIN, ENGLISH], keyboard: 'Text', scheme: before.scheme }, 'full');
      touched.toggle(WUBI);
      expect(touched.picks.ims.join()).assertEqual(`${PINYIN},${SHUANGPIN},${WUBI}`);
      [touched, walked(ask)].forEach((walk: GuideWalk) => {
        walk.read(restored, 'full');
        expect(`${walk.picks.ims.join()} ${walk.picks.keyboard} ${walk.picks.scheme}`).assertEqual(`${STROKE},${PINYIN} NineKeys Shoudao`);
        expect(walk.writes(() => []).length).assertEqual(0);
      });
    }));

    it('aSecondTapDoesNotTurnTwice', 0, async () => harnessCase('GuideHarness/aSecondTapDoesNotTurnTwice', async () => {
      const walk = walked({ version: '0.7.0' });
      let written: () => void = () => {
      };
      let turns = 0;
      const first = walk.alone(async () => {
        await new Promise<void>((done: () => void) => {
          written = done;
        });
        turns++;
      });
      const second = walk.alone(async () => {
        turns++;
      });
      written();
      await Promise.all([first, second]);
      expect(turns).assertEqual(1);
      await walk.alone(async () => {
        turns++;
      });
      expect(turns).assertEqual(2);
    }));

    // @Uat("GD-13")
    it('aVersionsIntroIsSeenOnItsOwnPageAlone', 0, async () => harnessCase('GuideHarness/aVersionsIntroIsSeenOnItsOwnPageAlone', () => {
      const old: GuideKept = { introSeen: '0.7.0', introNever: false, guidePending: false, guideStep: '' };
      const shows = opens(old, false, false);
      const walk = walked({ shows: shows });
      expect(walk.pages().join()).assertEqual('enable,select,f:expanded_zones');
      expect(walk.shown(shows.seen ?? undefined).length).assertEqual(0);
      expect(walked({ shows: shows }, true).page).assertEqual('select');
      walk.page = 'f:expanded_zones';
      expect(JSON.stringify(walk.shown(shows.seen ?? undefined))).assertEqual(JSON.stringify([['intro_seen', NEWEST]]));
      const about = walked({ version: '0.7.0' });
      expect(about.pages().join()).assertEqual('f:long_phrase,f:voice_fun,f:sp_chaizi,f:keys_chaizi');
      expect(`${about.skipSays(true, true)}${about.shown(undefined).length}${about.ended().length}`).assertEqual('00');
    }));
  });
}
