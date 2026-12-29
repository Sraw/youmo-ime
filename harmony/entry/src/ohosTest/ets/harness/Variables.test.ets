import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { LiveWord, QuickPhrase, QuickPhrases, SwipeItem, SwipePageDoor, SwipeSlotData } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness, realWait } from './KeyboardHarness';
import { afterCase, harnessCase } from './Strict';
import { LIVE, LiveVariables, NOW } from '../../../main/ets/ime/LiveVariables';
import { Box, KeyNode } from '../../../main/ets/ime/scene/SceneBytes';
import { Typing } from '../../../main/ets/ime/Typing';
import { storedOf } from '../../../main/ets/common/KeySwipes';
import { PHRASES } from '../../../main/ets/common/Phrases';
import { KEY_LISTS, KEY_SWIPES, Settings } from '../../../main/ets/common/Settings';

// half a second before 14:06
const WALL = new Date(2026, 11, 25, 14, 5, 59, 500).getTime();

// the wall clock on the harness's
function wallOf(h: KeyboardHarness): void {
  const from = h.clock.now();
  LiveVariables.wall = () => new Date(WALL + h.clock.now() - from);
  afterCase(() => {
    LIVE.gone();
    LiveVariables.wall = () => new Date();
  });
}

const NO_SLOT: SwipeSlotData = { kind: 'empty', text: '', variables: false, label: '', command: '', asText: false, key: '' };

function swipesUp(key: string, text: string): Map<string, preferences.ValueType> {
  const door = new SwipePageDoor(storedOf(new Settings()), {}, {});
  door.openKey(`full/${key}`, `full/${key}`, 'qwerty');
  door.saveKey(`full/${key}`, { kind: 'text', text: text, variables: true, label: '', command: '', asText: false, key: '' }, NO_SLOT);
  return new Map<string, preferences.ValueType>([[KEY_SWIPES, door.stored().swipes]]);
}

export default function variablesHarnessTest() {
  describe('VariablesHarness', () => {
    // @Uat("KB-540")
    it('noTimerWithoutAVariableInSight', 0, async () => harnessCase('VariablesHarness/noTimerWithoutAVariableInSight', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([[PHRASES, 'sj,1=#$fullhour:$minute']]));
      wallOf(h);
      LIVE.seen(true);
      const before = LIVE.wakeups;
      h.type('ni');
      h.settle();
      h.clock.advance(600000);
      expect(LIVE.wakeups - before).assertEqual(0);
      expect(LIVE.waits).assertFalse();
      h.tap('space');
      h.settle();
      h.type('sj');
      h.settle();
      const live = Typing.shown.live;
      expect(live.length).assertEqual(1);
      expect(Typing.shown.candidates[live[0].index]).assertEqual(live[0].text);
      NOW.candidates('bar', live, Typing.candidateNow, () => 1);
      // the turn at 14:06 and those of the nine minutes after
      h.clock.advance(9 * 60000 + 1000);
      expect(LIVE.wakeups - before).assertEqual(10);
      LIVE.seen(false);
      h.clock.advance(600000);
      expect(LIVE.wakeups - before).assertEqual(10);
      LIVE.seen(true);
      NOW.candidates('bar', [], Typing.candidateNow, () => 1);
      h.clock.advance(600000);
      expect(LIVE.wakeups - before).assertEqual(10);
    }));
    // @Uat("KB-541")
    it('onlyTheKeyOfVariablesIsDrawnAgain', 0, async () => harnessCase('VariablesHarness/onlyTheKeyOfVariablesIsDrawnAgain', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), swipesUp('q', '$minute:$second'));
      wallOf(h);
      LIVE.seen(true);
      const drawn: string[] = [];
      h.view.draw = (around?: Box) => {
        drawn.push(h.scene().keys.filter((k: KeyNode) => k.bounds === around).map((k: KeyNode) => k.id).join() || 'all');
      };
      h.acts.rebuild();
      const builds = h.view.builds;
      const q = h.key('q');
      const faces = JSON.stringify(q.ops(false));
      drawn.length = 0;
      h.clock.advance(3000);
      expect(drawn.join()).assertEqual('q,q,q');
      expect(h.view.builds).assertEqual(builds);
      expect(h.key('q') === q).assertTrue();
      const turned = JSON.stringify(q.ops(false));
      expect(turned === faces).assertFalse();
      // the scene turned in place is no longer the one its env was built into: at that time again, made anew
      LiveVariables.wall = () => new Date(WALL);
      h.acts.rebuild();
      expect(JSON.stringify(h.key('q').ops(false))).assertEqual(faces);
    }));
    // @Uat("KB-542")
    it('aPopupsItemTurnsUnderTheFinger', 0, async () => harnessCase('VariablesHarness/aPopupsItemTurnsUnderTheFinger', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map<string, preferences.ValueType>([[KEY_LISTS, '@3\nfull/q\tset\t*\tv|$minute:$second\t|q']]));
      wallOf(h);
      LIVE.seen(true);
      const f = h.press('q');
      h.clock.advance(600);
      const popup = Array.from(h.acts.popups.values())[0];
      const at = popup.open.picked();
      const drawn = JSON.stringify(popup.drawn!.scene);
      h.clock.advance(1000);
      expect(JSON.stringify(popup.drawn!.scene) === drawn).assertFalse();
      expect(popup.open.picked()).assertEqual(at);
      h.clock.advance(1000);
      h.lift(f, 'q');
      h.settle();
      expect(field.text).assertEqual('06:02');
    }));
    // @Uat("KB-542")
    it('aListOfVariablesTurnsUnderItsPencil', 0, async () => harnessCase('VariablesHarness/aListOfVariablesTurnsUnderItsPencil', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map<string, preferences.ValueType>([[KEY_LISTS, '@3\nfull/b\tset\t*\tv|$minute:$second\t|b']]));
      wallOf(h);
      LIVE.seen(true);
      // not q: the pencil has no room over the top row here, with no bar
      const b = h.key('b').hit.bounds;
      const x = (b.left + b.right) / 2;
      const y = (b.top + b.bottom) / 2;
      const f = h.press('b');
      h.clock.advance(600);
      const popup = Array.from(h.acts.popups.values())[0];
      const go = (to: number): void => h.acts.fingers!.moved([{ id: f, x: x, y: to }], [], h.clock.now());
      go(y);
      const first = popup.open.picked();
      // whether it turned, and what is picked after
      const turned = (to: number): string => {
        go(to);
        const drawn = JSON.stringify(popup.drawn!.scene);
        h.clock.advance(1000);
        return `${JSON.stringify(popup.drawn!.scene) !== drawn} ${popup.open.picked()}`;
      };
      const pencil = turned(b.top - h.acts.px(6) - h.acts.px(40) * (popup.open.rows().length - 0.9));
      const off = turned(b.bottom + h.acts.px(60));
      go(y);
      const back = popup.open.picked();
      h.lift(f, 'b');
      h.settle();
      expect(pencil).assertEqual('true -2');
      expect(off).assertEqual('true -1');
      expect(back).assertEqual(first);
      expect(field.text).assertEqual('06:02');
    }));
    // @Uat("ST-692")
    it('aColumnsEditorTakesVariables', 0, async () => harnessCase('VariablesHarness/aColumnsEditorTakesVariables', async () => {
      const door = new SwipePageDoor(storedOf(new Settings()), {}, {});
      door.openScroll('number');
      expect(door.editorState()!.items.some((i: SwipeItem) => i.mark === 'v')).assertFalse();
      door.editorAdd('$year年 $month月', 'v');
      expect(door.saveScroll()).assertTrue();
      const stored = door.stored().scroll;
      expect(stored.startsWith('@2\n')).assertTrue();
      expect(stored.includes('v|$year年 $month月')).assertTrue();
      door.openScroll('number');
      const items = door.editorState()!.items;
      expect(items[items.length - 1].mark).assertEqual('v');
      door.editorTap(items.length - 1);
      door.editorDelete();
      door.saveScroll();
      expect(door.stored().scroll.startsWith('@2')).assertFalse();
    }));
    // @Uat("QU-340")
    it('aPickOfVariablesTypesThatMoments', 0, async () => harnessCase('VariablesHarness/aPickOfVariablesTypesThatMoments', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, new Map<string, preferences.ValueType>([[PHRASES, 'sj,1=#$minute:$second']]));
      h.type('sj');
      h.settle();
      const word: LiveWord = Typing.shown.live[0];
      await realWait(1100);
      const now = Typing.candidateNow(word.index);
      expect(now === word.text).assertFalse();
      Typing.pick(word.index, word.text);
      h.settle();
      // the second may have turned since
      const typed = field.text;
      expect(typed === now || typed > now!).assertTrue();
      expect(typed === word.text).assertFalse();
    }));
    // @Uat("QU-341")
    it('quickInputKeepsItsTickAndFillsIn', 0, async () => harnessCase('VariablesHarness/quickInputKeepsItsTickAndFillsIn', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const files = new QuickPhrases(`${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/harness/host`);
      files.put(null, { key: 'jia', content: '共 $5', note: '', folder: '', variables: false }, 1);
      files.put(null, { key: 'jin', content: '$year年', note: '', folder: '', variables: true }, 2);
      expect(files.list().entries.map((e: QuickPhrase) => `${e.content} ${e.variables}`).sort().join()).assertEqual('$year年 true,共 $5 false');
      Typing.quickPhrase();
      h.settle();
      const page = Typing.candidatesFrom(0, 100);
      expect(page.words.includes('共 $5')).assertTrue();
      expect(page.words.includes(`${new Date().getFullYear()}年`)).assertTrue();
      expect(page.live.map((w: LiveWord) => w.template).join()).assertEqual('$year年');
    }));
  });
}
