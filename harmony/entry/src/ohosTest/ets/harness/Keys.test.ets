import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { Want } from '@kit.AbilityKit';
import { LengthMetricsUnit } from '@kit.ArkUI';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { AddressOffer, SceneTheme } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { BAR_FOLD } from '../../../main/ets/ime/SumOffer';
import { barNow } from '../../../main/ets/ime/ClipWatch';
import { LIVE, LiveVariables } from '../../../main/ets/ime/LiveVariables';
import { ADDRESSES } from '../../../main/ets/ime/AddressOffers';
import { DrawnPop, OpenPopup, textOf } from '../../../main/ets/ime/KeyboardActs';
import { KeyNode, Lacking, TextOp, TextShadow } from '../../../main/ets/ime/scene/SceneBytes';
import { FAMILY, ScenePainter, measured } from '../../../main/ets/ime/scene/ScenePainter';

const UP = -1.5;
// held past the long press's 按多久才算长按
const HELD_MS = 600;

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[]): void {
  for (const k of keys) {
    h.tap(k);
    h.settle();
  }
}

function fieldWith(text: string, start: number = text.length, end: number = start): FakeField {
  const f = new FakeField();
  f.text = text;
  f.start = start;
  f.end = end;
  return f;
}

// the key a named list belongs to, whatever its layout calls it
function keyOf(h: KeyboardHarness, shortcut: string): string {
  return present(h.scene().keys.find((k: KeyNode) => k.shortcut === shortcut), shortcut).id;
}

// a key held till its popup opens, the popup read, then let go: what it shows, its item under the finger in [ ]
function heldList(h: KeyboardHarness, id: string): string {
  const f = h.press(id);
  h.clock.advance(HELD_MS);
  const open = Array.from(h.acts.popups.values());
  const popup: OpenPopup | undefined = open[0];
  const shown = popup === undefined ? 'none' :
    popup.labels.map((l: string, i: number) => i === popup.open.picked() ? `[${l}]` : l).join(' ');
  h.lift(f, id);
  return shown;
}

// the app's pages asked for: which, the key's name and the layout it is on
function asked(): string[] {
  const pages: string[] = [];
  afterCase(() => {
    Typing.pageStarter = undefined;
  });
  Typing.pageStarter = async (want: Want) => {
    pages.push(`${want.parameters?.['page']} ${want.parameters?.['list']} ${want.parameters?.['layout']}`);
  };
  return pages;
}

// swiped up by its own height: the nine keys have no q and w for h.swipe to measure by
function swipeUp(h: KeyboardHarness, id: string): void {
  const b = h.key(id).hit.bounds;
  const fingers = present(h.acts.fingers, 'fingers');
  const x = (b.left + b.right) / 2;
  const y = (b.top + b.bottom) / 2;
  h.acts.beforeDown(0);
  fingers.down({ id: 701, x: x, y: y }, h.clock.now(), [701]);
  for (let i = 1; i <= 10; i++) {
    h.clock.advance(20);
    fingers.moved([{ id: 701, x: x, y: y - (b.bottom - b.top) * i / 10 }], [], h.clock.now());
    h.settle();
  }
  fingers.up({ id: 701, x: x, y: y - (b.bottom - b.top) }, h.clock.now());
  h.settle();
}

// the offer reading [text] tapped: what is offered after it
function offered(): string {
  return ADDRESSES.offers.map((o: AddressOffer) => o.shown).join(' ');
}

function takeOffer(h: KeyboardHarness, text: string): void {
  Typing.takeAddress(present(ADDRESSES.offers.find((o: AddressOffer) => o.shown === text), text));
  h.settle();
}

// the popups drawn now: each its scale, how far below its place and its alpha
function popsNow(h: KeyboardHarness): string {
  return h.view.pops.map((p: DrawnPop) => (p.motion?.at(h.clock.now()) ?? [1, 0, 1]).map((v: number) => v.toFixed(2)).join('/')).join(' ');
}

// the built-in theme with [styles], its popups' motion
function movingTheme(h: KeyboardHarness): void {
  const styles = '<style select="preview" appear="rise 100ms" transition="100ms ease-out"/><style select="popup" appear="scale 100ms" transition="100ms ease-out"/></theme>';
  const res = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager;
  h.acts.theme = new SceneTheme(textOf(res, 'scene/pixel.xml').replace('</theme>', styles), false, {}, {}, undefined);
  h.acts.rebuild();
}

export default function keysHarnessTest() {
  describe('KeysHarness', () => {
    // @Uat("MN-102")
    it('aBubbleRisesInAndFadesOutAndNeverWaitsForTheLast', 0, async () =>
      harnessCase('KeysHarness/aBubbleRisesInAndFadesOutAndNeverWaitsForTheLast', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['popup_on_key_press', true]));
        movingTheme(h);
        h.clock.advance(1000);
        const q = h.press('q');
        const came = popsNow(h);
        h.clock.advance(150);
        const there = popsNow(h);
        h.lift(q, 'q');
        const leaving = popsNow(h);
        const w = h.press('w');
        const next = popsNow(h);
        // sooner than the motion takes: neither moves
        const e = h.press('e');
        const fast = popsNow(h);
        h.lift(w, 'w');
        h.lift(e, 'e');
        // a quick tap's bubble is seen for its least time, then gone with no fade
        const kept = h.view.pops.length;
        h.clock.advance(300);
        const gone = h.view.pops.length;
        h.close();
        expect(came).assertEqual('1.00/12.00/0.00');
        expect(there).assertEqual('1.00/0.00/1.00');
        expect(leaving).assertEqual('1.00/0.00/1.00');
        expect(next).assertEqual('1.00/12.00/0.00');
        expect(fast.endsWith(' 1.00/0.00/1.00')).assertTrue();
        expect(kept).assertEqual(2);
        expect(gone).assertEqual(1);
      }));
    // @Uat("MN-102")
    it('aLongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce', 0, async () =>
      harnessCase('KeysHarness/aLongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce', async () => {
        const held = async (moves: boolean, ...pairs: [string, preferences.ValueType][]): Promise<string> => {
          const h = await KeyboardHarness.typing(new FakeField(), settings(['popup_on_key_press', false], ...pairs));
          if (moves) {
            movingTheme(h);
          }
          h.clock.advance(1000);
          const f = h.press('q');
          let last = '';
          // to the frame it opens in
          for (let i = 0; i < HELD_MS && h.view.pops.length === 0; i++) {
            h.clock.advance(1);
          }
          last = popsNow(h);
          h.clock.advance(200);
          last += ` ${popsNow(h)}`;
          h.lift(f, 'q');
          last += ` ${h.view.pops.length}`;
          h.close();
          return last;
        };
        const themed = await held(true);
        const plain = await held(false);
        const themeOff = await held(true, ['keyboard_motion', false]);
        const still = await held(true, ['disable_animation', true]);
        expect(themed).assertEqual('0.60/0.00/0.00 1.00/0.00/1.00 1');
        expect(plain).assertEqual('0.90/0.00/0.00 1.00/0.00/1.00 0');
        expect(themeOff).assertEqual(plain);
        expect(still).assertEqual('1.00/0.00/1.00 1.00/0.00/1.00 0');
      }));
    // @Uat("MN-102")
    it('aPopupLetGoWhileItComesFadesFromWhereItWas', 0, async () =>
      harnessCase('KeysHarness/aPopupLetGoWhileItComesFadesFromWhereItWas', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['popup_on_key_press', false]));
        movingTheme(h);
        h.clock.advance(1000);
        const f = h.press('q');
        for (let i = 0; i < HELD_MS && h.view.pops.length === 0; i++) {
          h.clock.advance(1);
        }
        h.clock.advance(10);
        const now = (): number[] => h.view.pops[0].motion?.at(h.clock.now()) ?? [];
        const coming = now();
        h.lift(f, 'q');
        const leaving = now();
        h.clock.advance(50);
        const later = now();
        h.close();
        expect(coming[0] > 0.6 && coming[0] < 1).assertTrue();
        expect(coming[2] > 0 && coming[2] < 1).assertTrue();
        expect(leaving.join()).assertEqual(coming.join());
        expect(later[0]).assertEqual(coming[0]);
        expect(later[2] < coming[2]).assertTrue();
      }));
    // @Uat("MN-102")
    it('aFadingBubblesVariablesAreNoLongerFollowed', 0, async () =>
      harnessCase('KeysHarness/aFadingBubblesVariablesAreNoLongerFollowed', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['popup_on_key_press', true]));
        movingTheme(h);
        const from = h.clock.now();
        LiveVariables.wall = () => new Date(2026, 11, 25, 14, 5, 0, h.clock.now() - from);
        afterCase(() => {
          LIVE.gone();
          LiveVariables.wall = () => new Date();
        });
        LIVE.seen(true);
        h.clock.advance(1000);
        h.acts.bubble(0, h.key('q'), '05:00', true, '$minute:$second');
        h.clock.advance(300);
        const shown = LIVE.waits;
        h.acts.bubbleGone(0);
        const fading = `${h.view.pops.length} ${LIVE.waits}`;
        h.close();
        expect(`${shown} ${fading}`).assertEqual('true 1 false');
      }));
    // @Uat("MN-102")
    it('aTurnedTextsShadowStaysWithItAsItGrows', 0, async () =>
      harnessCase('KeysHarness/aTurnedTextsShadowStaysWithItAsItGrows', async () => {
        const inked = (rotation: number, grown: number, squeezed: number = 1): number => {
          const ctx = new OffscreenCanvasRenderingContext2D(200, 200, new RenderingContextSettings(true), LengthMetricsUnit.PX);
          const painter = new ScenePainter(ctx, new Map(), 1);
          const t = new TextOp();
          t.text = '国';
          t.x = 100;
          t.baseline = 100;
          t.size = 60;
          t.rotation = rotation;
          t.scaleX = squeezed;
          t.shadow = new TextShadow(0, 0, 4, 0xFF000000 | 0);
          ctx.save();
          ctx.scale(grown, grown);
          painter.drawAll([t]);
          ctx.restore();
          const data = ctx.getImageData(0, 0, 200, 200).data;
          let n = 0;
          for (let i = 3; i < data.length; i += 4) {
            n += data[i] > 60 ? 1 : 0;
          }
          return n;
        };
        const straight = inked(0, 0.9);
        const turned = [90, 180, 270].map((r: number) => inked(r, 0.9));
        const narrow = inked(0, 1, 0.7);
        expect(`${straight > 100} ${turned.every((n: number) => n > straight / 2)} ${narrow > straight / 2}`)
          .assertEqual('true true true');
      }));
    // @Uat("KB-01", "KB-18", "TB-01")
    it('lettersShowTheCodeAndCandidatesSpaceTakesTheFirst', 0, async () =>
      harnessCase('KeysHarness/lettersShowTheCodeAndCandidatesSpaceTakesTheFirst', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const idle = Typing.shown.candidates.length;
        h.type('ni');
        const typing = `${field.text}|${field.preview}|${h.preedit()}`;
        const you = Typing.shown.candidates.includes('你');
        taps(h, ['backspace', 'backspace']);
        const deleted = `${h.preedit()}|${Typing.shown.candidates.length}`;
        h.type('shijian');
        const first = Typing.shown.candidates[0];
        taps(h, ['space']);
        const after = `${h.preedit()}|${Typing.shown.candidates.length === 0 || Typing.shown.predicting}`;
        h.close();
        expect(idle).assertEqual(0);
        expect(typing).assertEqual('||ni');
        expect(you).assertTrue();
        expect(deleted).assertEqual('|0');
        expect(field.text).assertEqual(first);
        expect(first.length > 0).assertTrue();
        expect(after).assertEqual('|true');
      }));
    // @Uat("KB-02", "KB-07")
    it('englishLettersTypeAndShiftCapitalisesTheNext', 0, async () =>
      harnessCase('KeysHarness/englishLettersTypeAndShiftCapitalisesTheNext', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        taps(h, ['lang', 'o', 'k', 'space']);
        const ok = field.text;
        taps(h, ['shift', 'h', 'i']);
        const first = Typing.shown.candidates[0];
        taps(h, ['space']);
        h.close();
        expect(ok).assertEqual('ok ');
        expect(first).assertEqual('Hi');
        expect(field.text).assertEqual('ok Hi ');
      }));
    // @Uat("KB-03")
    it('aLetterSwipedUpTypesItsCorner', 0, async () => harnessCase('KeysHarness/aLetterSwipedUpTypesItsCorner', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.swipe('w', 0, UP);
      const typed = `${field.text}|${h.preedit()}|${Typing.shown.candidates.length === 0 || Typing.shown.predicting}`;
      h.close();
      expect(typed).assertEqual('2||true');
    }));
    // @Uat("KB-09", "KB-11")
    it('backspaceOnceAndHeldFasterTillLetGo', 0, async () => harnessCase('KeysHarness/backspaceOnceAndHeldFasterTillLetGo',
      async () => {
        const field = fieldWith('你好');
        const h = await KeyboardHarness.typing(field);
        taps(h, ['backspace']);
        const one = field.text;
        const long = '春夏秋冬'.repeat(100);
        const many = fieldWith(long);
        h.switchField(many);
        const b = h.key('backspace').hit.bounds;
        const x = (b.left + b.right) / 2;
        const y = (b.top + b.bottom) / 2;
        const fingers = present(h.acts.fingers, 'fingers');
        // the finger wavering within the key all the while
        const held = (id: number): number[] => {
          fingers.down({ id: id, x: x, y: y }, h.clock.now(), [id]);
          const left: number[] = [many.text.length];
          for (let i = 1; i <= 40; i++) {
            h.clock.advance(50);
            fingers.moved([{ id: id, x: x + (i % 2 === 0 ? 12 : -12), y: y }], [], h.clock.now());
            h.settle();
            left.push(many.text.length);
          }
          fingers.up({ id: id, x: x, y: y }, h.clock.now());
          h.settle();
          return left;
        };
        const lefts = [held(901), held(902)];
        const stopped = many.text.length;
        h.clock.advance(1000);
        h.settle();
        const later = many.text.length;
        const cursor = `${many.start} ${many.end}`;
        h.close();
        expect(one).assertEqual('你');
        lefts.forEach((l: number[]) => {
          // the second second takes more than the first
          expect(l[0] - l[20] > 3).assertTrue();
          expect(l[20] - l[40] > l[0] - l[20]).assertTrue();
        });
        expect(later).assertEqual(stopped);
        expect(cursor).assertEqual(`${stopped} ${stopped}`);
        expect(long.startsWith(many.text)).assertTrue();
      }));
    // @Uat("KB-14", "KB-19")
    it('chineseMarksAfterChineseAndReturnPutsTheLettersIn', 0, async () =>
      harnessCase('KeysHarness/chineseMarksAfterChineseAndReturnPutsTheLettersIn', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        taps(h, ['space', 'comma', 'period']);
        const marks = field.text;
        const next = new FakeField();
        h.switchField(next);
        h.type('abc');
        taps(h, ['enter']);
        const actions = next.calls.filter((c: string) => c.startsWith('keyFunction')).length;
        h.close();
        expect(marks).assertEqual('你好，。');
        expect(next.text).assertEqual('abc');
        expect(actions).assertEqual(0);
      }));
    // @Uat("KB-22", "KB-24")
    it('anAddressFieldsKeysAndTheLettersBeforeThem', 0, async () =>
      harnessCase('KeysHarness/anAddressFieldsKeysAndTheLettersBeforeThem', async () => {
        const url = new FakeField(inputMethodEngine.PATTERN_URI);
        const h = await KeyboardHarness.typing(url);
        const row = h.scene().keys.filter((k: KeyNode) => k.bounds.top === h.key('space').bounds.top)
          .map((k: KeyNode) => k.id).join(' ');
        taps(h, ['domain']);
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        h.switchField(email);
        h.type('xiaoming');
        taps(h, ['at', 'q', 'q', 'domain']);
        h.close();
        expect(row).assertEqual('symbols numbers slash space dot domain lang enter');
        expect(url.text).assertEqual('.com');
        expect(email.text).assertEqual('xiaoming@qq.com');
      }));
    // @Uat("KB-26")
    it('aBracketHeldComesInAPair', 0, async () => harnessCase('KeysHarness/aBracketHeldComesInAPair', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const f = h.press('k');
      h.clock.advance(HELD_MS);
      const popup = present(Array.from(h.acts.popups.values())[0], 'popup');
      const at = popup.labels.indexOf('（');
      h.lift(f, 'k');
      const own = field.text;
      field.clear();
      h.settle();
      h.acts.typeItem(popup.items[at], popup.commits[at], true);
      h.settle();
      h.close();
      expect(at >= 0).assertTrue();
      expect(own.length > 0).assertTrue();
      expect(`${field.text} ${field.start} ${field.end}`).assertEqual('（） 1 1');
    }));
    // @Uat("KB-550")
    it('thePencilOverAListOpensItsEditor', 0, async () => harnessCase('KeysHarness/thePencilOverAListOpensItsEditor', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const pages = asked();
      const at = (id: string, up: number, lift: boolean): string => {
        const b = h.key(id).hit.bounds;
        const x = (b.left + b.right) / 2;
        const y = (b.top + b.bottom) / 2;
        const f = h.press(id);
        h.clock.advance(HELD_MS);
        const popup = present(Array.from(h.acts.popups.values())[0], 'popup');
        const key = h.acts.px(40);
        // up: keys over the key's top, the list's rows and then the pencil
        const to = b.top - h.acts.px(6) - key * (popup.open.rows().length - 2 + up);
        const fingers = present(h.acts.fingers, 'fingers');
        const go = (to: number): void => fingers.moved([{ id: f, x: x, y: to }], [], h.clock.now());
        go(y);
        go(to);
        const seen = `${popup.open.rows().slice(-1).join()} ${popup.open.picked() === -2}`;
        if (!lift) {
          go(y);
        }
        fingers.up({ id: f, x: x, y: lift ? to : y }, h.clock.now());
        h.settle();
        return seen;
      };
      const short = at('b', 0.95, false);
      const first = field.text;
      const back = at('b', 1.1, false);
      const twice = field.text;
      const picked = at('b', 1.1, true);
      const opened = pages.join();
      const f = h.press('enter');
      h.clock.advance(HELD_MS);
      const other = Array.from(h.acts.popups.values()).some((p: OpenPopup) => p.open.rows().slice(-1).join() === '-2');
      h.lift(f, 'enter');
      h.close();
      expect(short).assertEqual('-2 false');
      expect(back).assertEqual('-2 true');
      expect(twice).assertEqual(first + first);
      expect(picked).assertEqual('-2 true');
      expect(field.text.startsWith(twice)).assertTrue();
      expect(opened).assertEqual('pages/KeySwipes full/b ');
      expect(other).assertFalse();
    }));
    // @Uat("KB-551")
    it('offTheHeldKeyNothingIsPickedAndBackOnItPicksAgain', 0, async () => harnessCase('KeysHarness/offTheHeldKeyNothingIsPickedAndBackOnItPicksAgain', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const held = (back: boolean): string => {
        const b = h.key('b').hit.bounds;
        const x = (b.left + b.right) / 2;
        const y = (b.top + b.bottom) / 2;
        const f = h.press('b');
        h.clock.advance(HELD_MS);
        const popup = present(Array.from(h.acts.popups.values())[0], 'popup');
        const fingers = present(h.acts.fingers, 'fingers');
        const seen: number[] = [popup.open.selected()];
        for (const to of [y, b.bottom + h.acts.px(60)].concat(back ? [y] : [])) {
          fingers.moved([{ id: f, x: x, y: to }], [], h.clock.now());
          seen.push(popup.open.selected());
        }
        const up = h.acts.popups.size;
        fingers.up({ id: f, x: x, y: back ? y : b.bottom + h.acts.px(60) }, h.clock.now());
        h.settle();
        return `${seen.map((i: number) => i < 0 ? '-' : 'x').join('')} ${up} ${h.acts.popups.size}`;
      };
      const out = held(false);
      const none = field.text;
      const again = held(true);
      const one = field.text;
      h.close();
      expect(out).assertEqual('xx- 1 0');
      expect(none).assertEqual('');
      expect(again).assertEqual('xx-x 1 0');
      expect(one.length).assertEqual(1);
    }));
    // @Uat("AX-45")
    it('theReaderEditsAListFromItsKey', 0, async () => harnessCase('KeysHarness/theReaderEditsAListFromItsKey', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const pages = asked();
      const offered = ['q', 'enter', 'space', 'backspace'].map((id: string) => h.acts.listEdited(h.key(id))).join(' ');
      h.acts.editList('full/q');
      h.close();
      expect(offered).assertEqual('true false false false');
      expect(pages.join()).assertEqual('pages/KeySwipes full/q ');
    }));
    // @Uat("KB-44", "KB-45")
    it('anEmailFieldOffersItsSuffixes', 0, async () => harnessCase('KeysHarness/anEmailFieldOffersItsSuffixes', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const plain = offered();
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      h.switchField(email);
      const empty = offered();
      takeOffer(h, '@gmail.com');
      const taken = `${email.text} ${email.start}`;
      taps(h, ['lang', 'a', 'b']);
      const before = email.text;
      const named = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      h.switchField(named);
      h.type('zhang');
      takeOffer(h, '@163.com');
      const whole = `${named.text} ${named.start === named.text.length} ${offered()}`;
      h.close();
      expect(plain).assertEqual('');
      expect(empty).assertEqual('@qq.com @163.com @gmail.com @outlook.com @126.com @foxmail.com @icloud.com');
      expect(taken).assertEqual('@gmail.com 0');
      expect(before).assertEqual('ab@gmail.com');
      expect(whole).assertEqual('zhang@163.com true ');
    }));
    // @Uat("KB-47")
    it('aUrlFieldOffersItsStartsThenSuffixes', 0, async () => harnessCase('KeysHarness/aUrlFieldOffersItsStartsThenSuffixes',
      async () => {
        const url = new FakeField(inputMethodEngine.PATTERN_URI);
        const h = await KeyboardHarness.typing(url, settings(['english_auto_caps', false]));
        const empty = offered();
        takeOffer(h, 'https://');
        const started = offered();
        taps(h, ['lang']);
        h.type('www');
        taps(h, ['dot']);
        h.type('example');
        const host = offered();
        takeOffer(h, '.cn');
        const whole = `${url.text} ${url.start === url.text.length} ${offered()}`;
        const chinese = new FakeField(inputMethodEngine.PATTERN_URI);
        h.switchField(chinese);
        taps(h, ['lang']);
        h.type('tianqi');
        taps(h, ['space']);
        const words = `${chinese.text}|${offered()}`;
        h.close();
        expect(empty).assertEqual('https:// www.');
        expect(started).assertEqual('www.');
        expect(host).assertEqual('.com .cn .com.cn .net .org');
        expect(whole).assertEqual('https://www.example.cn true ');
        expect(words).assertEqual('天气|');
      }));
    // @Uat("KB-73")
    it('theCommasListOnEveryKeyboard', 0, async () => harnessCase('KeysHarness/theCommasListOnEveryKeyboard', async () => {
      const seen: string[] = [];
      for (const board of ['Full', 'Keys14', 'Keys18', 'ZhuyinFull', 'ZhuyinNine']) {
        const h = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', board]));
        const chinese = heldList(h, keyOf(h, 'fn/comma'));
        Typing.flipToggle('punctuation');
        h.settle();
        seen.push(`${board}: ${chinese} | ${heldList(h, keyOf(h, 'fn/comma'))}`);
        h.close();
      }
      const marks = '[。] ？ ！ ： ； “ ‘ （ ） ～ | [.] ? ! : ; " \' ( ) ~';
      expect(seen.join('\n')).assertEqual(['Full', 'Keys14', 'Keys18', 'ZhuyinFull', 'ZhuyinNine']
        .map((b: string) => `${b}: ${marks}`).join('\n'));
    }));
    // @Uat("KB-74")
    it('theCommaEditedOnceIsSoOnEveryKeyboard', 0, async () => harnessCase('KeysHarness/theCommaEditedOnceIsSoOnEveryKeyboard',
      async () => {
        const seen: string[] = [];
        for (const board of ['Full', 'Keys14', 'ZhuyinNine']) {
          const h = await KeyboardHarness.typing(new FakeField(),
            settings(['pinyin_keyboard', board], ['key_lists', '@2\nfn/comma\tset\t*\t.\t?\t!\t:\t;\t"\t\'\t(\t)\t…']));
          const edited = heldList(h, keyOf(h, 'fn/comma'));
          await h.put('key_lists', '@2');
          h.switchField(new FakeField());
          const back = heldList(h, keyOf(h, 'fn/comma'));
          seen.push(`${edited.includes('～')} ${edited.split(' ').pop()} ${back.endsWith('～')}`);
          h.close();
        }
        expect(seen.join()).assertEqual('false … true,false … true,false … true');
      }));
    // @Uat("KB-76")
    it('theNinesOneByTheMarksInBothLanguages', 0, async () => harnessCase('KeysHarness/theNinesOneByTheMarksInBothLanguages',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['english_keyboard', 'NineKeys']));
        const chinese = heldList(h, '1').replace(/[\[\]]/g, '');
        field.clear();
        h.settle();
        taps(h, ['6', '4']);
        const first = Typing.shown.candidates[0];
        swipeUp(h, '1');
        const picked = field.text;
        taps(h, ['lang']);
        const english = heldList(h, '1').replace(/[\[\]]/g, '');
        h.close();
        expect(chinese).assertEqual('1 ： ； ～ …… 、 “ @ - 。');
        expect(picked).assertEqual(`${first}1`);
        expect(english).assertEqual('1 : ; ~ ^ \\ " @ - .');
      }));
    // @Uat("KB-76", "KB-497")
    it('theNinesOneShowsAndTypesTheFirstOfItsLongPress', 0, async () => harnessCase('KeysHarness/theNinesOneShowsAndTypesTheFirstOfItsLongPress',
      async () => {
        const seen: string[] = [];
        for (const list of ['', '@2\nt9/1\tset\t*\t~\t@\t\\\\\t1', '@2\nt9/1\tset\t*\t,\t.\t?\t!\t1']) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'],
            ['english_keyboard', 'NineKeys'], ['key_lists', list]));
          const chinese = h.key('1').label;
          taps(h, ['1']);
          const typed = field.text;
          taps(h, ['6']);
          const typing = h.key('1').label;
          taps(h, ['backspace', 'lang']);
          seen.push(`${chinese} ${typed} ${typing} ${h.key('1').label}`);
          h.close();
        }
        expect(seen.join(' | ')).assertEqual('：；～ ： 分词 :;~^ | ～@、 ～ 分词 ~@\\ | ，。？！ ， 分词 ,.?!');
      }));
    // the bar's marks in the place of 1's, till anything else is done
    // @Uat("KB-498")
    it('theNinesOneOffersTheRestOfItsList', 0, async () => harnessCase('KeysHarness/theNinesOneOffersTheRestOfItsList',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys']));
        const seen: string[] = [];
        const see = (): void => {
          seen.push(`${field.text} ${Typing.shown.candidates.slice(0, 2).join('')}`);
        };
        taps(h, ['1']);
        see();
        Typing.pick(1, '～');
        h.settle();
        see();
        Typing.pick(1, '；');
        h.settle();
        see();
        taps(h, ['1']);
        see();
        taps(h, ['backspace']);
        see();
        taps(h, ['1']);
        Typing.dropPredictions();
        see();
        taps(h, ['1']);
        Typing.text('好');
        see();
        h.close();
        expect(seen.join('|')).assertEqual('： ；～|～ ：；|； ：～|；： ；～|； |；： |；：：好 ');
      }));
    // @Uat("KB-498")
    it('aPairOnOneIsReplacedWhole', 0, async () => harnessCase('KeysHarness/aPairOnOneIsReplacedWhole', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['key_lists', '@2\nt9/1\tset\t*\t（）\t~']));
      taps(h, ['1']);
      const typed = field.text;
      Typing.pick(0, '～');
      h.settle();
      const picked = field.text;
      h.close();
      expect(`${typed} ${picked}`).assertEqual('（） ～');
    }));
    // @Uat("KB-498")
    it('aQuickSecondTapReplacesAPairWhole', 0, async () => harnessCase('KeysHarness/aQuickSecondTapReplacesAPairWhole', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['t9_multi_tap', 'Slow'],
        ['key_lists', '@2\nt9/1\tset\t*\t（）\t~']));
      taps(h, ['1', '1']);
      const typed = field.text;
      h.close();
      expect(typed).assertEqual('～');
    }));
    // drawn, then looked for in the pixels: one-handed, 1's （） ran over the key's right edge
    // @Uat("KB-497")
    it('aTextsInkIsWhereItIsDrawn', 0, async () => harnessCase('KeysHarness/aTextsInkIsWhereItIsDrawn', async () => {
      const ctx = new OffscreenCanvasRenderingContext2D(400, 100, new RenderingContextSettings(true));
      const wrong: string[] = [];
      for (const text of ['（', '（）', '【】', '，', '……']) {
        const asked = new Lacking(text, '', 400, 40, 0);
        const said = measured(ctx, asked, FAMILY);
        ctx.clearRect(0, 0, 400, 100);
        ctx.fillText(text, 100, 60);
        const pixels = ctx.getImageData(0, 0, 400, 100);
        let left = pixels.width;
        let right = -1;
        for (let i = 3; i < pixels.data.length; i += 4) {
          if (pixels.data[i] > 60) {
            const x = ((i - 3) / 4) % pixels.width;
            left = Math.min(left, x);
            right = Math.max(right, x);
          }
        }
        const scale = pixels.width / 400;
        if (Math.abs(left / scale - 100 - said.inkLeft) > 3 || Math.abs((right + 1) / scale - 100 - said.inkRight) > 3) {
          wrong.push(`${text} drawn ${left / scale - 100}..${right / scale - 100}, said ${said.inkLeft}..${said.inkRight}`);
        }
      }
      expect(wrong.join('; ')).assertEqual('');
    }));
    // a notice shown and gone; a sum's result, and what was just copied, in their place
    // @Uat("KB-498")
    it('aNoticeKeepsOnesMarksASumOrAClipDoesNot', 0, async () => harnessCase('KeysHarness/aNoticeKeepsOnesMarksASumOrAClipDoesNot', async () => {
      const field = fieldWith('3+3');
      const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['key_lists', '@2\nt9/1\tset\t*\t~\t=']));
      taps(h, ['1']);
      Typing.tell('已复制');
      const told = Typing.shown.candidates[0];
      Typing.noticeTapped();
      const gone = Typing.shown.candidates[0];
      taps(h, ['backspace', '1']);
      Typing.pick(0, '=');
      h.settle();
      const sum = `${field.text} ${Typing.shown.candidates.length}`;
      h.switchField(new FakeField());
      BAR_FOLD.copied(false, barNow());
      // decided as the bar is drawn, which the harness does not
      BAR_FOLD.open(false);
      const copied = BAR_FOLD.clipShown();
      taps(h, ['1']);
      const clip = `${copied} ${Typing.shown.candidates.length}`;
      BAR_FOLD.copied(true, barNow());
      h.close();
      expect(`${told} ${gone} ${sum} ${clip}`).assertEqual('= = 3+3= 0 true 0');
    }));
    // @Uat("KB-497")
    it('theNinesOneKeepsTheFourInAnAddress', 0, async () => harnessCase('KeysHarness/theNinesOneKeepsTheFourInAnAddress',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_URI), settings(['english_keyboard', 'NineKeys'], ['pinyin_keyboard', 'NineKeys']));
        const face = h.key('1').label ?? '';
        h.close();
        expect(['，。？！', ',.?!'].includes(face)).assertTrue();
      }));
    // each key's popup, and the mark a swipe up of it types: the same in the popup, in the bubble and in the field
    // @Uat("KB-75", "KB-83")
    it('whatAHeldOrSwipedMarkShowsIsWhatItTypes', 0, async () => harnessCase('KeysHarness/whatAHeldOrSwipedMarkShowsIsWhatItTypes',
      async () => {
        const seen: string[] = [];
        for (const board of ['Full', 'NineKeys', 'ZhuyinNine']) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', board],
            ['key_swipes', '@1\tfirst-up\nfn/comma.up\tfirst']));
          const id = board === 'NineKeys' ? '1' : keyOf(h, 'fn/comma');
          for (const flipped of [false, true]) {
            if (flipped) {
              Typing.flipToggle('punctuation');
              h.settle();
            }
            field.clear();
            h.settle();
            const list = heldList(h, id);
            const focus = present(/\[(.+)\]/.exec(list), list)[1];
            seen.push(`${board} ${field.text === focus}`);
            if (board !== 'NineKeys') {
              field.clear();
              h.settle();
              const key = h.key(id);
              const face = h.acts.firstShown(key, present(h.acts.firstOf(key), 'first'));
              swipeUp(h, id);
              seen.push(`${field.text} ${field.text === face} ${field.text === focus}`);
            }
          }
          h.close();
        }
        expect(seen.join(', ')).assertEqual('Full true, 。 true true, Full true, . true true, NineKeys true, NineKeys true, ' +
          'ZhuyinNine true, 。 true true, ZhuyinNine true, . true true');
      }));
    // @Uat("KB-33")
    it('aGlideGoesInWithItsSpaceAndIsErasedWhole', 0, async () => harnessCase('KeysHarness/aGlideGoesInWithItsSpaceAndIsErasedWhole',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['key_drawing', 'Glide']));
        const over = (word: string): void => {
          const w = h.key('w').hit.bounds.left - h.key('q').hit.bounds.left;
          const at = (c: string): number[] => {
            const b = h.key(c).hit.bounds;
            return [(b.left + b.right) / 2, (b.top + b.bottom) / 2];
          };
          const from = at(word[0]);
          h.slide(word[0], word.substring(1).split('').map((c: string) => [(at(c)[0] - from[0]) / w, (at(c)[1] - from[1]) / w]));
        };
        taps(h, ['lang', 'o', 'k']);
        over('helo');
        const hello = field.text;
        over('world');
        const world = field.text;
        const other = Typing.shown.candidates.findIndex((c: string) => c !== 'world' && c.length > 0);
        const word = Typing.shown.candidates[other];
        Typing.pick(other, word);
        h.settle();
        const changed = field.text;
        over('helo');
        taps(h, ['backspace']);
        const erased = field.text;
        over('helo');
        taps(h, ['comma']);
        h.close();
        expect(hello).assertEqual('ok hello ');
        expect(world).assertEqual('ok hello world ');
        expect(changed.trimEnd()).assertEqual(`ok hello ${word}`);
        expect(erased.trimEnd()).assertEqual(`ok hello ${word}`);
        expect(field.text.trimEnd()).assertEqual(`ok hello ${word} hello,`);
      }));
  });
}
