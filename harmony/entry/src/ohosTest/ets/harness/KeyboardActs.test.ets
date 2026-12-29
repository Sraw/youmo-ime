import { describe, expect, it } from '@ohos/hypium';
import { KEY_MOTION } from '../../../main/ets/ime/KeyPressMotion';
import { Box, KeyNode, KeyTime, Lacking, PressMotion } from '../../../main/ets/ime/scene/SceneBytes';
import { FAMILY, measured } from '../../../main/ets/ime/scene/ScenePainter';
import { KeyboardHarness, realWait } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_KEYS, PAGE_WIDTH } from './PageKeys';
import { KeyboardStyle, STYLE } from '../../../main/ets/ime/KeyboardStyle';
import { preferences } from '@kit.ArkData';
import { LengthMetricsUnit } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { inputMethodEngine } from '@kit.IMEKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { FakeField } from './FakeField';
import { ENABLED_METHODS, ENGLISH, PINYIN, WUBI } from '../../../main/ets/common/InputMethods';
import { SPACE_LONG_PRESS } from '../../../main/ets/common/Settings';
import { BOARD_STYLES, styleKey } from '../../../main/ets/common/StyleSettings';
import { Typing } from '../../../main/ets/ime/Typing';
import { builtInLayout, Handwriting, KeyList, SceneLayout, SceneMeasurer, SceneTheme, TouchAct } from 'libyoumo_ohos.so';
import { Ink } from '../../../main/ets/ime/Ink';
import { SCENES } from '../../../main/ets/ime/scene/KeptScenes';
import { Env, textOf } from '../../../main/ets/ime/KeyboardActs';
import { KEYBOARD_PICKER } from '../../../main/ets/ime/KeyboardPicker';
import { Clock } from '../../../main/ets/ime/Touches';
import { VOICE } from '../../../main/ets/ime/Voice';
import { PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';
import { EDITING } from '../../../main/ets/ime/TextEditPanel';
import { TOOLBAR } from '../../../main/ets/ime/Toolbar';

// the screen at [vp], width and height
class ScreenAt extends KeyboardStyle {
  private readonly vp: number[];

  constructor(vp: number[]) {
    super();
    this.vp = vp;
  }

  protected screenVp(): number[] {
    return this.vp;
  }
}

function boxes(h: KeyboardHarness): string[] {
  return h.scene().keys.map((k: KeyNode) => {
    const b = k.hit.bounds;
    return `${k.id}=${Math.round(b.left)},${Math.round(b.top)},${Math.round(b.right)},${Math.round(b.bottom)}`;
  });
}

// writing not read yet: what waits behind it
class UnreadInk extends Ink {
  readonly waiting: (() => void)[] = [];

  constructor() {
    super((_: () => void) => new Object() as Handwriting, Clock.current, {
      engine: () => undefined, now: () => 0, pauseMs: () => 0, deliver: () => {}, unloadable: () => {}
    });
  }

  key(_: string, run: () => void): void {
    this.waiting.push(run);
  }
}

// typing, 长按空格 set to [behavior], with [methods] added
async function heldSpace(field: FakeField, behavior: string, methods: string[]): Promise<KeyboardHarness> {
  return KeyboardHarness.typing(field, new Map<string, preferences.ValueType>([[SPACE_LONG_PRESS, behavior],
    [ENABLED_METHODS, JSON.stringify(methods)]]));
}

// text measured in px as the page's canvas does it; the harness's own measures in vp
function pxText(h: KeyboardHarness): void {
  const ctx = new OffscreenCanvasRenderingContext2D(PAGE_WIDTH, PAGE_HEIGHT, new RenderingContextSettings(true), LengthMetricsUnit.PX);
  h.view.measure = (t: Lacking) => measured(ctx, t, FAMILY);
  h.acts.measurer = new SceneMeasurer();
}

// all its keys are drawn of
function drawn(h: KeyboardHarness): string {
  const s = h.scene();
  return JSON.stringify([s.width, s.height, s.base, s.slots]) + s.keys.map((k: KeyNode) =>
    JSON.stringify([k.id, k.role, k.label, k.a11y, k.bounds, Array.from(k.faces.entries()), Array.from(k.actions.entries())])).join();
}

export default function keyboardActsTest() {
  describe('KeyboardActs', () => {
    it('aSceneKeptIsTheOneMadeAnew', 0, async () => harnessCase('KeyboardActs/aSceneKeptIsTheOneMadeAnew', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([[ENABLED_METHODS,
        JSON.stringify([PINYIN, ENGLISH])]]));
      // no scene is kept for another measurer
      const anew = (): string => {
        h.acts.measurer = new SceneMeasurer();
        h.acts.rebuild();
        return drawn(h);
      };
      const light = present(h.acts.theme, 'theme');
      const res = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager;
      const dark = new SceneTheme(textOf(res, 'scene/pixel.xml'), true, {}, {}, undefined);
      const to = (run: () => void): () => void => () => {
        run();
        h.acts.rebuild();
      };
      const width = h.acts.pxWidth;
      const height = h.acts.pxHeight;
      const wrong: string[] = [];
      const row = (name: string, there: () => void, back: () => void): void => {
        const first = drawn(h);
        const scene = h.scene();
        there();
        const other = drawn(h);
        back();
        const again = drawn(h);
        // the point of it: not built again
        const kept = h.scene() === scene;
        there();
        const same = drawn(h) === other && anew() === other;
        back();
        const said = [other !== first, again === first, kept, same, anew() === first];
        if (said.includes(false)) {
          wrong.push(`${name} ${said.join()}`);
        }
      };
      row('typing', to(() => { h.type('n'); h.settle(); }), to(() => { h.tap('backspace'); h.settle(); }));
      row('Shift', to(() => h.acts.shift = 'once'), to(() => h.acts.shift = 'none'));
      row('board', to(() => h.acts.board = 'Number'), to(() => h.acts.board = 'Text'));
      row('language', to(() => { h.tap('lang'); h.settle(); }), to(() => { h.tap('lang'); h.settle(); }));
      row('theme', to(() => h.acts.theme = dark), to(() => h.acts.theme = light));
      row('width', to(() => h.acts.pxWidth = width - 60), to(() => h.acts.pxWidth = width));
      row('height', to(() => h.acts.pxHeight = height + 60), to(() => h.acts.pxHeight = height));
      row('compact', to(() => PANEL_ROOM.compact = true), to(() => PANEL_ROOM.compact = false));
      expect(wrong.join()).assertEqual('');
      h.close();
    }));
    it('scenesOfAThemeOrLayoutGoneAreLetGo', 0, async () => harnessCase('KeyboardActs/scenesOfAThemeOrLayoutGoneAreLetGo', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const turn = (): number => {
        ['once', 'none'].forEach((s: string) => {
          h.acts.shift = s;
          h.acts.rebuild();
        });
        return SCENES.count;
      };
      SCENES.clear();
      const seen: number[] = [turn()];
      h.acts.useTheme(present(h.acts.theme, 'theme'));
      seen.push(SCENES.count, turn());
      // built again at once
      h.acts.layoutsChanged();
      seen.push(SCENES.count);
      expect(seen.join()).assertEqual('2,0,2,1');
      h.close();
    }));
    // @Uat("ST-17")
    it('aHeldSpaceGoesToTheNextInputMethod', 0, async () => harnessCase('KeyboardActs/aHeldSpaceGoesToTheNextInputMethod', async () => {
      const field = new FakeField();
      const h = await heldSpace(field, 'Enumerate', [PINYIN, ENGLISH]);
      h.hold('space', 1000);
      const next = Typing.shown.im;
      h.close();
      const alone = await heldSpace(field, 'Enumerate', [ENGLISH]);
      alone.hold('space', 1000);
      const said = `${alone.view.picker.join()} ${alone.view.pickerAdds} ${Typing.shown.im}`;
      alone.close();
      expect(next).assertEqual(ENGLISH);
      expect(said).assertEqual(`${ENGLISH} true ${ENGLISH}`);
      expect(field.text).assertEqual('');
    }));
    // @Uat("ST-660")
    it('aHeldSpaceTakesTurnsWithTheFirst', 0, async () => harnessCase('KeyboardActs/aHeldSpaceTakesTurnsWithTheFirst', async () => {
      const field = new FakeField();
      const h = await heldSpace(field, 'ToggleActivate', [PINYIN, ENGLISH, WUBI]);
      Typing.chooseMethod(WUBI);
      h.settle();
      const seen: string[] = [];
      for (let i = 0; i < 3; i++) {
        h.hold('space', 1000);
        seen.push(Typing.shown.im);
      }
      h.close();
      const alone = await heldSpace(field, 'ToggleActivate', [PINYIN]);
      alone.hold('space', 1000);
      const rows = alone.view.picker.length;
      alone.close();
      expect(seen.join()).assertEqual([PINYIN, WUBI, PINYIN].join());
      expect(rows).assertEqual(0);
      expect(field.text).assertEqual('');
    }));
    // @Uat("ST-17", "ST-660")
    it('aHeldSpaceSwitchesAfterWhatIsWritten', 0, async () => harnessCase('KeyboardActs/aHeldSpaceSwitchesAfterWhatIsWritten', async () => {
      const seen: string[] = [];
      for (const behavior of ['Enumerate', 'ToggleActivate']) {
        const h = await heldSpace(new FakeField(), behavior, [PINYIN, ENGLISH]);
        const ink = new UnreadInk();
        const was = Typing.ink;
        Typing.ink = ink;
        h.acts.heldLong(0, h.key('space'));
        Typing.ink = was;
        const before = Typing.shown.im;
        ink.waiting.forEach((run: () => void) => run());
        h.settle();
        seen.push(`${ink.waiting.length} ${before} ${Typing.shown.im}`);
        h.close();
      }
      expect(seen.join()).assertEqual(`1 ${PINYIN} ${ENGLISH},1 ${PINYIN} ${ENGLISH}`);
    }));
    // a swipe's 编辑菜单 opens over its key; a sliding column's item, the pet and two fingers have none, and open the page
    // (KeyShortcutRunner.passOn)
    // @Uat("TB-484")
    it('editMenuWithNoKeyOpensThePage', 0, async () => harnessCase('KeyboardActs/editMenuWithNoKeyOpensThePage', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      EDITING.close();
      const seen: boolean[] = [];
      const run = (f: () => void): void => {
        f();
        h.settle();
        seen.push(EDITING.open);
        EDITING.close();
      };
      try {
        run(() => h.acts.itemInTurn('编辑菜单', 'command:edit_menu'));
        run(() => h.acts.boardAct({ kind: 'two-finger', key: -1, n: 0, text: 'edit_menu' } as TouchAct));
        TOOLBAR.more = true;
        run(() => h.acts.command('edit_menu'));
        seen.push(TOOLBAR.more);
        Typing.shown.quickList = true;
        run(() => h.acts.command('edit_menu'));
        seen.push(Typing.shown.quickList);
      } finally {
        EDITING.close();
        TOOLBAR.more = false;
        Typing.shown.quickList = false;
      }
      h.close();
      expect(seen.join()).assertEqual('true,true,true,false,true,false');
      expect(field.text).assertEqual('');
    }));
    // @Uat("TB-47")
    it('zhuyinSaysOnceItGoesWithTraditional', 0, async () => harnessCase('KeyboardActs/zhuyinSaysOnceItGoesWithTraditional', async () => {
      const said = (): string => {
        const s = Typing.shown.said;
        Typing.noticeTapped();
        return s;
      };
      const pick = (h: KeyboardHarness, value: string): string => {
        said();
        KEYBOARD_PICKER.open();
        KEYBOARD_PICKER.pick(value);
        h.settle();
        h.clock.advance(1);
        return said();
      };
      const h = await KeyboardHarness.typing(new FakeField());
      Typing.flipToggle('trad_simp');
      h.settle();
      const seen: string[] = [pick(h, 'ZhuyinNine')];
      // 简体 turned on under 注音's keys does not say it
      Typing.flipToggle('trad_simp');
      h.settle();
      h.acts.rebuild();
      h.clock.advance(1);
      seen.push(said(), pick(h, 'ZhuyinFull'), pick(h, 'ZhuyinNine'));
      h.close();
      // the keyboard opened on them
      const on = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([['pinyin_keyboard', 'ZhuyinFull']]));
      on.clock.advance(1);
      seen.push(said());
      on.close();
      const hint = '注音一般配繁体字：要繁体，在 ⋯ 里点「繁体」。';
      expect(seen.join('|')).assertEqual(`||${hint}||${hint}`);
    }));
    // @Uat("KB-518")
    it('goingAwayPutsTheFirstCandidateIn', 0, async () => harnessCase('KeyboardActs/goingAwayPutsTheFirstCandidateIn', async () => {
      const seen: string[] = [];
      for (const name of ['hide_keyboard', 'choose_keyboard']) {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nihao');
        h.acts.command(name);
        h.settle();
        seen.push(`${field.text}|${h.preedit()}|${KEYBOARD_PICKER.rows.length > 0}`);
        KEYBOARD_PICKER.close();
        h.close();
      }
      expect(seen.join()).assertEqual('你好||false,你好||true');
    }));
    // @Uat("LC-68", "LC-14")
    it('anotherKeyboardPickedLeavesNothingBehind', 0, async () => harnessCase('KeyboardActs/anotherKeyboardPickedLeavesNothingBehind',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const pick = (value: string): string => {
          KEYBOARD_PICKER.open();
          KEYBOARD_PICKER.pick(value);
          h.settle();
          return `${field.text}${field.preview}|${h.preedit()}|${Typing.shown.candidates.length > 0}`;
        };
        const seen: string[] = [];
        h.type('ni');
        seen.push(pick('Full'));
        seen.push(pick('NineKeys'));
        h.tap('6');
        h.tap('4');
        seen.push(pick('Keys18'));
        h.tap('r3c4');
        seen.push(pick('Keys14'));
        h.tap('r3c3');
        seen.push(pick('Full'));
        h.type('nihao');
        h.tap('space');
        h.settle();
        seen.push(field.text);
        // English's word is the field's own
        Typing.chooseMethod(ENGLISH);
        h.settle();
        h.type('hel');
        seen.push(pick('NineKeys').split('|')[0]);
        h.close();
        expect(seen.join()).assertEqual('|ni|true,||false,||false,||false,||false,你好,你好hel');
      }));
    // @Uat("ST-661")
    it('aHeldSpaceShowsThePicker', 0, async () => harnessCase('KeyboardActs/aHeldSpaceShowsThePicker', async () => {
      const field = new FakeField();
      const h = await heldSpace(field, 'ShowPicker', [PINYIN, ENGLISH]);
      h.hold('space', 1000);
      const said = `${h.view.picker.join()} ${h.view.pickerAdds} ${Typing.shown.im}`;
      h.close();
      expect(said).assertEqual(`${PINYIN},${ENGLISH} false ${PINYIN}`);
      expect(field.text).assertEqual('');
    }));
    // SpaceLongPressBehavior.talks: the microphone on the space where a hold talks, and nowhere else
    // @Uat("ST-662")
    it('theSpaceShowsItsMicrophoneWhereAHoldTalks', 0, async () => harnessCase('KeyboardActs/theSpaceShowsItsMicrophoneWhereAHoldTalks',
      async () => {
        const drawn: number[] = [];
        for (const c of [['None', 'ready'], ['Voice', 'ready'], ['Voice', ''], ['Enumerate', 'ready']]) {
          const h = await heldSpace(new FakeField(), c[0], [PINYIN, ENGLISH]);
          VOICE.ready = c[1] === 'ready';
          h.acts.rebuild();
          drawn.push(h.key('space').ops(false).length);
          VOICE.ready = false;
          h.close();
        }
        expect(drawn[1] > drawn[0]).assertTrue();
        expect(`${drawn[2]} ${drawn[3]}`).assertEqual(`${drawn[0]} ${drawn[0]}`);
      }));
    // 选择输入法 by 🌐's hold is the list with one input method too: the other apps' keyboards are under it
    // @Uat("KB-145")
    it('theGlobesHoldIsTheListNotThePrompt', 0, async () => harnessCase('KeyboardActs/theGlobesHoldIsTheListNotThePrompt', async () => {
      const h = await heldSpace(new FakeField(), 'None', [PINYIN]);
      h.hold('lang', 1000);
      const held = `${h.view.picker.join()} ${h.view.pickerAdds}`;
      h.acts.command('choose_input_method');
      const more = `${h.view.picker.join()} ${h.view.pickerAdds}`;
      h.close();
      expect(held).assertEqual(`${PINYIN} false`);
      expect(more).assertEqual(held);
    }));
    // the boards a theme brings, with keys of another width: drawn while it is in use, the app's again after
    // @Uat("ST-682")
    it('aThemesOwnBoardsAreDrawn', 0, async () => harnessCase('KeyboardActs/aThemesOwnBoardsAreDrawn', () => {
      const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/theme-boards`;
      fileIo.mkdirSync(`${dir}/layouts`, true);
      const wider = (id: string, was: string, now: string): boolean => {
        const text = builtInLayout(id) ?? '';
        const f = fileIo.openSync(`${dir}/layouts/${id}.xml`, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.WRITE_ONLY);
        fileIo.writeSync(f.fd, text.replace(was, now));
        fileIo.closeSync(f);
        return text.includes(was);
      };
      const changed = wider('stroke', '<defaults kind="letter" text-size="26" width="22"/>', '<defaults kind="letter" text-size="26" width="18"/>') &&
        wider('emoji', 'kind="function" width="15" label="{back}"', 'kind="function" width="30" label="{back}"') &&
        wider('expanded-side', '<row>', '<row height="2">');
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const widths = (): number[] => [['Stroke', 'h'], ['Emoji', 'back']].map((k: string[]) => {
        h.acts.board = k[0];
        h.acts.rebuild();
        const b = h.key(k[1]).bounds;
        return b.right - b.left;
      });
      const app = widths();
      h.acts.brings(dir);
      const side = h.acts.ofTheme('expanded-side') !== undefined;
      const theirs = widths();
      h.acts.brings(undefined);
      const after = widths();
      h.close();
      fileIo.rmdirSync(dir);
      expect(changed && side).assertTrue();
      expect(theirs[0] < app[0]).assertTrue();
      expect(theirs[1] > app[1] * 1.5).assertTrue();
      expect(after.join()).assertEqual(app.join());
    }));
    // a side, a bar and a wide area of the theme's with a row of nothing, which makes no scene: the app's keys there, and
    // theirs not tried again
    // @Uat("ST-682")
    it('anAreaNoSceneCanBeMadeOfIsTheApps', 0, async () => harnessCase('KeyboardActs/anAreaNoSceneCanBeMadeOfIsTheApps', () => {
      const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().filesDir}/theme-areas`;
      fileIo.mkdirSync(`${dir}/layouts`, true);
      const areas = ['expanded-side', 'expanded-bottom', 'wide-pad'];
      areas.forEach((id: string) => {
        const f = fileIo.openSync(`${dir}/layouts/${id}.xml`, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.WRITE_ONLY);
        fileIo.writeSync(f.fd, (builtInLayout(id) ?? '').replace('</keyboard>', '<row><gap width="1" when="floating"/></row></keyboard>'));
        fileIo.closeSync(f);
      });
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const drawn = (id: string, asked: SceneLayout[]): string | undefined => {
        const env = new Env(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY, false, 'none', '', false, undefined);
        env.input.composing = true;
        return h.acts.areaScene(id, new SceneLayout(builtInLayout(id) ?? '', {}), (layout: SceneLayout) => {
          asked.push(layout);
          return env;
        })?.keys.map((k: KeyNode) => `${k.id} ${k.bounds.left} ${k.bounds.right}`).join();
      };
      const app = areas.map((id: string) => drawn(id, []));
      h.acts.brings(dir);
      const theirs = areas.map((id: string) => h.acts.ofTheme(id) !== undefined);
      const first: SceneLayout[] = [];
      const shown = areas.map((id: string) => drawn(id, first));
      const again: SceneLayout[] = [];
      areas.forEach((id: string) => drawn(id, again));
      h.close();
      fileIo.rmdirSync(dir);
      expect(theirs.join()).assertEqual('true,true,true');
      expect(app.every((k: string | undefined) => k !== undefined && k.length > 0)).assertTrue();
      expect(shown.join(';')).assertEqual(app.join(';'));
      expect(first.length).assertEqual(6);
      expect(again.length).assertEqual(3);
    }));
    // a sentence set on a key is cut to fit, and the menu's cells are the icons', not as wide as their words
    // @Uat("KB-531")
    it('aLongBubbleFitsAndTheMenuIsIcons', 0, async () => harnessCase('KeyboardActs/aLongBubbleFitsAndTheMenuIsIcons', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      pxText(h);
      const bubble = present(h.acts.bubbleOf(h.key('a'), '谢谢大家的支持与厚爱'.repeat(6), true), 'bubble').scene.width;
      const commits = ['select_all', 'cut', 'copy', 'paste', 'undo'].map((c: string) => `command:${c}`);
      const list: KeyList = { name: 'space', items: ['全选', '剪切', '复制', '粘贴', '撤销'], commits: commits, row: 0, first: -1, focus: 0 };
      h.acts.openPopup(1, h.key('space'), list, 3, [1]);
      const menu = present(Array.from(h.acts.popups.values())[0], 'menu');
      const drawn = JSON.stringify(present(menu.drawn, 'drawn').scene);
      h.close();
      expect(bubble > 0 && bubble < PAGE_WIDTH / 2).assertTrue();
      expect(menu.off?.join()).assertEqual('1');
      expect(drawn.includes('content_copy') || drawn.includes('copy')).assertTrue();
      expect(drawn.includes('"text":"复制"')).assertFalse();
    }));
    // the keys built with no page are those the keyboard's page built on the emulator, box for box
    it('sceneIsThePages', 0, async () => harnessCase('KeyboardActs/sceneIsThePages', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const built = boxes(h);
      h.close();
      expect(built.length).assertEqual(PAGE_KEYS.length);
      expect(built.join(' ')).assertEqual(PAGE_KEYS.join(' '));
    }));
    it('tapLandsOnTheSceneKey', 0, async () => harnessCase('KeyboardActs/tapLandsOnTheSceneKey', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      let missed = '';
      try {
        h.tap('nowhere');
      } catch (e) {
        missed = (e as Error).message;
      }
      const pressed = h.view.acts.filter((a: string) => a.startsWith('pressed ')).length;
      h.close();
      expect(missed).assertEqual('harness: no key nowhere to read');
      expect(pressed).assertEqual(0);
    }));
    // TextKeyboard.switchCapsState through the scene's own Shift: once, then off
    it('shiftTapsThroughTheScene', 0, async () => harnessCase('KeyboardActs/shiftTapsThroughTheScene', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      h.tap('shift');
      const once = h.acts.shift;
      // apart, not Shift's double tap
      h.clock.advance(1000);
      h.tap('shift');
      const off = h.acts.shift;
      h.close();
      expect(once).assertEqual('once');
      expect(off).assertEqual('none');
    }));
    // a fold lays the keys out anew at the other screen's size, the board as it was
    it('resizeBuildsAnew', 0, async () => harnessCase('KeyboardActs/resizeBuildsAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const builds = h.view.builds;
      const narrow = h.key('q').hit.bounds.right;
      h.resize(PAGE_WIDTH * 2, PAGE_HEIGHT);
      const wide = h.key('q').hit.bounds.right;
      h.close();
      expect(h.view.builds).assertEqual(builds + 1);
      expect(wide > narrow).assertTrue();
    }));
    // 悬浮键盘's width and place are kept by the style's shape: an unfolded foldable upright, wider than 600 vp and no
    // wider than high, is 横屏's (Android's FloatingStore), so a resize's width is the one placed after it
    // @Uat("LS-77")
    it('floatingKeysAreTheStylesShape', 0, async () => harnessCase('KeyboardActs/floatingKeysAreTheStylesShape', () => {
      const refloat = PANEL_ROOM.refloat;
      let keys: string[] = [];
      // put back whatever happens: a later case reads it
      try {
        keys = [[673, 841], [337, 841], [851, 393]].map((vp: number[]) => new ScreenAt(vp).floatKeys().join(' '));
      } finally {
        PANEL_ROOM.refloat = refloat;
      }
      expect(keys[0]).assertEqual('floating_landscape_width_dp floating_landscape_x floating_landscape_y');
      expect(keys[1]).assertEqual('floating_portrait_width_dp floating_portrait_x floating_portrait_y');
      expect(keys[2]).assertEqual(keys[0]);
    }));
    // a fold changes the screen's density and leaves the keys' size in vp: the scene is built at the new one
    // @Uat("LS-75")
    it('densityChangeBuildsAnew', 0, async () => harnessCase('KeyboardActs/densityChangeBuildsAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const builds = h.view.builds;
      const face = h.key('q').shape.bounds;
      const was = face.right - face.left;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY * 2);
      const now = h.key('q').shape.bounds;
      h.tap('q');
      h.close();
      expect(h.view.builds).assertEqual(builds + 1);
      expect(h.acts.px(10)).assertEqual(Math.floor(10 * PAGE_DENSITY * 2));
      expect(now.right - now.left < was).assertTrue();
    }));
    // the touches' slop and hold are px of the density they were made at: a fold's new one makes them anew
    // @Uat("LS-75")
    it('densityChangeMakesTheTouchesAnew', 0, async () => harnessCase('KeyboardActs/densityChangeMakesTheTouchesAnew', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const was = h.acts.fingers;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const same = h.acts.fingers === was;
      h.resize(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY * 2);
      const made = h.acts.fingers !== was;
      h.tap('w');
      h.close();
      expect(same).assertTrue();
      expect(made).assertTrue();
    }));
    // a fold under a finger: it lets go as the system's cancel, so the key it was on types nothing
    // @Uat("LS-74", "LS-62")
    it('foldLetsGoOfTheFinger', 0, async () => harnessCase('KeyboardActs/foldLetsGoOfTheFinger', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const b = h.key('q').hit.bounds;
      const fingers = h.acts.fingers!;
      const heard = h.view.acts.length;
      h.acts.beforeDown(0);
      fingers.down({ id: 1, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, h.clock.now(), [1]);
      h.clock.advance(40);
      h.acts.resized();
      fingers.up({ id: 1, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, h.clock.now());
      const after = h.view.acts.slice(heard);
      h.close();
      expect(after.includes('click q')).assertFalse();
    }));
    // 分体 as Android's: the letters split in halves by the scene, another board whole for the page to dock
    // @Uat("LS-68")
    it('splitLettersInHalvesOthersDock', 0, async () => harnessCase('KeyboardActs/splitLettersInHalvesOthersDock', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH * 2, PAGE_HEIGHT, PAGE_DENSITY);
      const whole = h.key('y').hit.bounds.left - h.key('t').hit.bounds.right;
      const styles = (to: string): void => [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), to));
      styles('SPLIT');
      try {
        h.acts.rebuild();
        const gap = h.key('y').hit.bounds.left - h.key('t').hit.bounds.right;
        const letters = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('Letters')}`;
        h.acts.board = 'Nine';
        h.acts.rebuild();
        const nine = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('OtherLayout')}`;
        // the nine keys' own style, both ways up: the letters stay whole
        styles('NORMAL');
        Typing.putStyle(BOARD_STYLES, 'portrait SPLIT nine\nlandscape SPLIT nine');
        const own = `${STYLE.splitsFor('nine')} ${STYLE.splitsFor('qwerty')}`;
        h.acts.board = 'Text';
        h.acts.rebuild();
        const alone = h.key('y').hit.bounds.left - h.key('t').hit.bounds.right;
        styles('SPLIT');
        Typing.putStyle(BOARD_STYLES, '');
        h.acts.board = 'Number';
        const number = `${h.acts.splitWindow(false, false, false)} ${h.acts.narrowShown('OtherLayout')}`;
        const panels = `${h.acts.splitWindow(true, false, false)} ${h.acts.splitWindow(false, true, false)} ${h.acts.splitWindow(false, false, true)}`;
        h.close();
        expect(gap > whole + 100).assertTrue();
        expect(`${own} ${Math.round(alone - whole)}`).assertEqual('true false 0');
        expect(letters).assertEqual('Letters false');
        expect(nine).assertEqual('OtherLayout true');
        expect(number).assertEqual('OtherLayout false');
        expect(panels).assertEqual('ExpandedCandidates Clipboard Other');
      } finally {
        styles('NORMAL');
        Typing.putStyle(BOARD_STYLES, '');
      }
    }));
    it('aPressDrawsNoKeyButItsOwn', 0, async () => harnessCase('KeyboardActs/aPressDrawsNoKeyButItsOwn', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      const draws = h.view.draws;
      const q = h.key('q');
      const at = q.drawnIn();
      h.tap('q');
      const own = draws.splice(0);
      // let go once other keys are drawn in its place: all of them
      const old = h.key('p');
      h.acts.keyAct(old, { key: 1, kind: 'pressed', x: 0, y: 0, n: 1, text: '' });
      h.resize(PAGE_WIDTH, PAGE_HEIGHT - 100);
      h.acts.acted();
      const built = draws.splice(0);
      h.acts.keyAct(old, { key: 1, kind: 'pressed', x: 0, y: 0, n: 0, text: '' });
      h.acts.acted();
      const after = draws.splice(0);
      h.close();
      expect(own.length).assertEqual(2);
      expect(own.every((b: Box | undefined) => b === at)).assertTrue();
      expect([at.left, at.top, at.right, at.bottom].every((n: number) => Number.isInteger(n))).assertTrue();
      expect(at.left <= q.bounds.left - q.reach() && at.right >= q.bounds.right + q.reach()).assertTrue();
      // the build drew it down
      expect(built.length).assertEqual(0);
      expect(after.length === 1 && after[0] === undefined).assertTrue();
    }));
    it('aPressThatEndsAnotherKeysFadeDrawsThemAll', 0, async () => harnessCase('KeyboardActs/aPressThatEndsAnotherKeysFadeDrawsThemAll', async () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      afterCase(() => KEY_MOTION.clear());
      const press = (id: string, n: number): (Box | undefined)[] => {
        h.acts.keyAct(h.key(id), { key: 1, kind: 'pressed', x: 0, y: 0, n: n, text: '' });
        h.acts.acted();
        return h.view.draws.splice(0);
      };
      // a theme that moves some keys only
      const moves = new PressMotion();
      moves.fade = new KeyTime(600, 'linear');
      moves.scale = 0.85;
      h.key('a').press = moves;
      // a press soon after another case's has no fade
      await realWait(650);
      press('a', 1);
      press('a', 0);
      const ends = press('q', 1);
      const alone = press('q', 0);
      h.close();
      expect(ends.length === 1 && ends[0] === undefined).assertTrue();
      expect(alone.length === 1 && alone[0] !== undefined).assertTrue();
    }));
    it('anotherInputMethodIsBuiltOnceWithItsCapitals', 0, async () => harnessCase('KeyboardActs/anotherInputMethodIsBuiltOnceWithItsCapitals', () => {
      const h = KeyboardHarness.open(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
      Typing.shown.wantsCaps = true;
      const builds = h.view.builds;
      h.acts.methodChanged();
      const shift = h.acts.shift;
      const built = h.view.builds - builds;
      Typing.shown.wantsCaps = false;
      h.close();
      expect(`${shift} ${built}`).assertEqual('once 1');
    }));
    it('memoryShortWithNoFieldLetsTheEngineGoTillTheNext', 0,
      async () => harnessCase('KeyboardActs/memoryShortWithNoFieldLetsTheEngineGoTillTheNext', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        Typing.restEngine();
        const inField = Typing.voiceEngine() !== null;
        Typing.detach();
        Typing.restEngine();
        const gone = Typing.voiceEngine() === null;
        h.switchField(new FakeField());
        h.type('ni');
        const typed = h.preedit();
        h.close();
        expect(`${inField} ${gone} ${typed}`).assertEqual('true true ni');
      }));
    // English opens the engine in a number's field, whose opening reads the settings, which set the method again
    // @Uat("EN-62")
    it('anEngineFirstOpenedInANumberFieldInEnglishOpensOnce', 0,
      async () => harnessCase('KeyboardActs/anEngineFirstOpenedInANumberFieldInEnglishOpensOnce', async () => {
        const seen: string[] = [];
        const enabled = (methods: string[]): Map<string, preferences.ValueType> => new Map<string, preferences.ValueType>([[ENABLED_METHODS, JSON.stringify(methods)]]);
        const typed = (h: KeyboardHarness): string => {
          if (h.acts.board === 'Number') {
            h.tap('back');
            h.settle();
          }
          h.type('hel');
          h.tap('space');
          h.settle();
          return `${Typing.shown.opens} ${present(h.field, 'field').text}`;
        };
        // the only method, in the first field of all
        let h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_NUMBER), enabled([ENGLISH]));
        seen.push(typed(h));
        // let go short of memory, then a code's field
        Typing.detach();
        Typing.restEngine();
        h.switchField(new FakeField(inputMethodEngine.PATTERN_ONE_TIME_CODE));
        seen.push(typed(h));
        h.close();
        // switched to there, where pinyin opens none
        h = await KeyboardHarness.typing(new FakeField(), enabled([PINYIN, ENGLISH]));
        Typing.detach();
        Typing.restEngine();
        h.switchField(new FakeField(inputMethodEngine.PATTERN_NUMBER));
        seen.push(`${Typing.shown.opens}`);
        Typing.chooseMethod(ENGLISH);
        h.settle();
        seen.push(typed(h));
        h.close();
        expect(seen.join()).assertEqual('1 hel ,2 hel ,1,2 hel ');
      }));
  });
}
