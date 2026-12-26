import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { image } from '@kit.ImageKit';
import { LengthMetricsUnit } from '@kit.ArkUI';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase, present } from './Strict';
import { Box, KeyNode, NineSliceOp, PictureOp, Shape } from '../../../main/ets/ime/scene/SceneBytes';
import { IconData, NoAssets, nineSliceCut, Picture, ScenePainter } from '../../../main/ets/ime/scene/ScenePainter';
import { barIconVp } from '../../../main/ets/ime/CandidateBar';
import { PANEL_ROOM } from '../../../main/ets/ime/PanelRoom';
import { customPhrases, formatPhrases, importCustomPhrases, phraseOrderTyped, MenuLine, SceneBarLook, keyStyle, putList, windowScenes } from 'libyoumo_ohos.so';
import { Typing } from '../../../main/ets/ime/Typing';
import { Credit, creditsOf } from '../../../main/ets/common/Credits';
import { textOf } from '../../../main/ets/ime/KeyboardActs';
import { COMMON_WORDS } from '../../../main/ets/common/CommonWords';
import { importSaid, PhraseItem, PHRASES, phraseTyped, putOver } from '../../../main/ets/common/Phrases';
import { utf8 } from '../../../main/ets/common/Files';
import { AUTO_PAIRS, ENGLISH_AUTO_CAPS, SPACE_MOVES } from '../../../main/ets/common/Settings';

const UP = -1.5;
const LEFT = -1;

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

// a theme of one red image, its picture too
class RedAssets extends NoAssets {
  private readonly red: image.PixelMap = image.createPixelMapSync(new Uint8Array(16 * 16 * 4).map((_v, i) =>
    i % 4 === 0 || i % 4 === 3 ? 255 : 0).buffer as ArrayBuffer,
    { size: { width: 16, height: 16 }, srcPixelFormat: image.PixelMapFormat.RGBA_8888, pixelFormat: image.PixelMapFormat.RGBA_8888 });

  image(_file: string): Picture | undefined {
    return { image: this.red, width: 16, height: 16, shrunk: 1 };
  }

  picture(_blurDp: number | undefined, _brightness: number | undefined, _width: number, _height: number,
    _density: number): ImageBitmap | undefined {
    return new ImageBitmap(this.red);
  }
}

function filled(text: string): FakeField {
  const field = new FakeField();
  field.text = text;
  field.start = text.length;
  field.end = text.length;
  return field;
}

function taps(h: KeyboardHarness, keys: string[]): void {
  for (const k of keys) {
    h.tap(k);
    h.settle();
  }
}

// a finger over the keys of [word]'s letters
function glide(h: KeyboardHarness, word: string): void {
  const width = h.key('w').hit.bounds.left - h.key('q').hit.bounds.left;
  const at = (c: string): number[] => {
    const b = h.key(c).hit.bounds;
    return [(b.left + b.right) / 2, (b.top + b.bottom) / 2];
  };
  const from = at(word[0]);
  h.slide(word[0], word.substring(1).split('').map((c: string) => [(at(c)[0] - from[0]) / width, (at(c)[1] - from[1]) / width]));
}

function fieldWith(text: string, pattern: number = inputMethodEngine.PATTERN_TEXT): FakeField {
  const f = new FakeField(pattern);
  f.text = text;
  f.start = text.length;
  f.end = text.length;
  return f;
}

// what people do every day, a case or two each
export default function commonHarnessTest() {
  describe('CommonHarness', () => {
    // @Uat("WD-136")
    it('aPhraseTurnedOffStaysOffWhenItIsEdited', 0,
      async () => harnessCase('CommonHarness/aPhraseTurnedOffStaysOffWhenItIsEdited', () => {
        const off = phraseTyped({ key: 'bjs', order: -2, value: '北京市' }, 'bjs', 2, '上海市');
        const on = phraseTyped({ key: 'bjs', order: 2, value: '北京市' }, 'bjs', 3, '上海市');
        expect(`${off.order} ${off.value} ${on.order}`).assertEqual('-2 上海市 3');
      }));
    // @Uat("ST-654")
    it('theLicencesListTheRustLibrariesAndTheKeysIcons', 0,
      async () => harnessCase('CommonHarness/theLicencesListTheRustLibrariesAndTheKeysIcons', () => {
        const all = creditsOf(textOf(abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager, 'licenses.json'));
        const named = (name: string): Credit | undefined => {
          for (const s of all) {
            const c = s.credits.find((one: Credit) => one.name.startsWith(name));
            if (c !== undefined) {
              return c;
            }
          }
          return undefined;
        };
        expect(named('ed25519-dalek:')?.text.includes('Redistribution and use')).assertTrue();
        expect(named('ed25519-dalek:')?.url.startsWith('https://')).assertTrue();
        expect(named('键盘图标：Material Icons')?.text.includes('Apache License')).assertTrue();
      }));
    // @Uat("ST-694")
    it('imagesAreWholeAfterAPressFadedOne', 0,
      async () => harnessCase('CommonHarness/imagesAreWholeAfterAPressFadedOne', () => {
        const ctx = new OffscreenCanvasRenderingContext2D(100, 100, new RenderingContextSettings(true), LengthMetricsUnit.PX);
        const painter = new ScenePainter(ctx, new Map<string, IconData>(), 1);
        painter.assets = new RedAssets();
        painter.width = 30;
        painter.height = 30;
        const all = new Shape(new Box(0, 0, 30, 30), undefined, undefined);
        const cap = new NineSliceOp(all, 'cap.png', [4, 4, 4, 4], 1, undefined);
        const alphaAt = (): number => ctx.getImageData(15, 15, 1, 1).data[3];
        // KeyboardPage.drawMoved's last frame of a key let go
        const fade = (): void => {
          ctx.clearRect(0, 0, 30, 30);
          ctx.save();
          ctx.globalAlpha = 0.1;
          painter.alpha = 0.1;
          painter.draw(cap);
          ctx.restore();
          painter.alpha = 1;
        };
        fade();
        const faded = alphaAt();
        ctx.clearRect(0, 0, 30, 30);
        painter.draw(cap);
        const capped = alphaAt();
        fade();
        ctx.clearRect(0, 0, 30, 30);
        painter.draw(new PictureOp(all, undefined, undefined, undefined));
        expect(`${faded > 15 && faded < 40} ${capped} ${alphaAt()}`).assertEqual('true 255 255');
      }));
    // @Uat("ST-656")
    it('aPictureDecodedSmallerIsCutAtTheSameCorners', 0,
      async () => harnessCase('CommonHarness/aPictureDecodedSmallerIsCutAtTheSameCorners', () => {
        const cut = (shrunk: number): string => {
          const p = nineSliceCut(200 * shrunk, 200 * shrunk, shrunk, [20, 20, 20, 20], 4, new Box(0, 0, 300, 150), 3)[0];
          return `${p.src.right / shrunk} ${p.src.bottom / shrunk} ${p.dst.right} ${p.dst.bottom}`;
        };
        expect(cut(1)).assertEqual('20 20 15 15');
        expect(cut(0.5)).assertEqual('20 20 15 15');
      }));
    // @Uat("KB-08", "KB-39")
    it('shiftTwiceLocksAndTheLettersShowIt', 0, async () => harnessCase('CommonHarness/shiftTwiceLocksAndTheLettersShowIt', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      taps(h, ['lang']);
      const low = h.key('a').label;
      h.tap('shift');
      h.tap('shift');
      h.settle();
      const high = ['q', 'a', 'm'].map((k: string) => h.key(k).label).join('');
      taps(h, ['o', 'k', 'shift', 'a']);
      const text = field.text;
      h.close();
      expect(low).assertEqual('a');
      expect(high).assertEqual('QAM');
      expect(text).assertEqual('OKa');
    }));
    // @Uat("KB-10")
    it('backspaceTakesAnEmojiWhole', 0, async () => harnessCase('CommonHarness/backspaceTakesAnEmojiWhole', async () => {
      const field = fieldWith('好👍🏽');
      const h = await KeyboardHarness.typing(field);
      taps(h, ['backspace']);
      const text = field.text;
      h.close();
      expect(text).assertEqual('好');
    }));
    // @Uat("KB-12", "KB-13")
    it('backspaceSwipedLeftDeletesTheSelectedOrTheCode', 0, async () => harnessCase('CommonHarness/backspaceSwipedLeftDeletesTheSelectedOrTheCode',
      async () => {
        const field = fieldWith('今天天气很好');
        const h = await KeyboardHarness.typing(field);
        h.swipe('backspace', LEFT * 1.5);
        h.settle();
        const left = field.text;
        h.type('zhongguo');
        h.swipe('backspace', LEFT * 1.5);
        h.settle();
        const cleared = `${h.preedit()}|${Typing.shown.candidates.length}|${field.text === left}`;
        h.close();
        expect('今天天气很好'.startsWith(left) && left.length < 6).assertTrue();
        expect(cleared.startsWith('|0|')).assertTrue();
        expect(cleared.endsWith('true')).assertTrue();
      }));
    // @Uat("KB-106", "KB-107")
    it('shiftIsTheSeparatorWhilePinyinIsTyped', 0, async () => harnessCase('CommonHarness/shiftIsTheSeparatorWhilePinyinIsTyped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('xi');
      const separates = (): KeyNode | undefined => h.scene().keys.find((k: KeyNode) => k.role === 'apostrophe');
      const key = present(separates(), 'separator');
      const label = key.label;
      taps(h, [key.id]);
      h.type('an');
      const code = h.preedit().replace(/[ |]/g, '');
      const at = Typing.shown.candidates.indexOf('西安');
      Typing.pick(at, '西安');
      h.settle();
      const after = `${field.text} ${separates() === undefined} ${h.key('shift').id} ${h.key('a').label}`;
      taps(h, ['lang']);
      h.type('he');
      const english = separates() !== undefined;
      h.close();
      expect(label).assertEqual('分词');
      expect(code).assertEqual("xi'an");
      expect(after).assertEqual('西安 true shift a');
      expect(english).assertFalse();
    }));
    // @Uat("KB-62", "KB-64")
    it('backspaceUpClearsAndDownPutsBack', 0, async () => harnessCase('CommonHarness/backspaceUpClearsAndDownPutsBack', async () => {
      const field = fieldWith('hello world');
      const h = await KeyboardHarness.typing(field);
      taps(h, ['backspace', 'backspace', 'backspace']);
      const short = field.text;
      h.swipe('backspace', 0, -UP);
      h.settle();
      const back = field.text;
      h.swipe('backspace', 0, UP);
      h.settle();
      const cleared = field.text;
      h.swipe('backspace', 0, -UP);
      h.settle();
      const again = field.text;
      h.close();
      expect(short).assertEqual('hello wo');
      expect(back).assertEqual('hello world');
      expect(cleared).assertEqual('');
      expect(again).assertEqual('hello world');
    }));
    // @Uat("ST-18")
    it('spaceSlideTurnedOffMovesNothing', 0, async () => harnessCase('CommonHarness/spaceSlideTurnedOffMovesNothing', async () => {
      const field = fieldWith('abcdef');
      const h = await KeyboardHarness.typing(field, settings([SPACE_MOVES, false]));
      h.swipe('space', LEFT);
      h.settle();
      const at = field.start;
      h.close();
      expect(at >= 6).assertTrue();
    }));
    // @Uat("ST-19")
    it('bracketsAloneWithPairsOff', 0, async () => harnessCase('CommonHarness/bracketsAloneWithPairsOff', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([AUTO_PAIRS, false]));
      h.swipe('k', 0, UP);
      h.settle();
      const text = field.text;
      h.close();
      expect(text).assertEqual('（');
    }));
    // @Uat("T9-11", "T9-103")
    it('nineKeysStartOver', 0, async () => harnessCase('CommonHarness/nineKeysStartOver', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys']));
      taps(h, ['reset']);
      const empty = field.text;
      taps(h, ['6', '4', '4', '2', '6', 'reset']);
      const cleared = `${field.text}|${h.preedit()}|${Typing.shown.syllables.length}`;
      taps(h, ['6', '4', '4', '2', '6']);
      const word = Typing.shown.candidates[0];
      Typing.pick(0, word);
      h.settle();
      taps(h, ['reset', 'reset']);
      const text = field.text;
      h.close();
      expect(empty).assertEqual('');
      expect(cleared).assertEqual('||0');
      expect(text).assertEqual(word);
    }));
    // @Uat("PAN-19", "PAN-32")
    it('numberFieldsTheFullPadPhoneBracketsAlone', 0, async () => harnessCase('CommonHarness/numberFieldsTheFullPadPhoneBracketsAlone', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const boards: string[] = [];
      for (const p of [inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_NUMBER_DECIMAL, inputMethodEngine.PATTERN_PHONE,
        inputMethodEngine.PATTERN_DATETIME]) {
        const field = new FakeField(p);
        h.switchField(field);
        taps(h, ['1', '.', '5']);
        // the column's item
        Typing.key('-');
        h.settle();
        boards.push(`${h.acts.board} ${field.text}`);
      }
      const phone = new FakeField(inputMethodEngine.PATTERN_PHONE);
      h.switchField(phone);
      Typing.key('(');
      h.settle();
      const text = phone.text;
      h.close();
      expect(boards.join()).assertEqual('Number 1.5-,Number 1.5-,Number 1.5-,Number 1.5-');
      expect(text).assertEqual('(');
    }));
    // @Uat("EN-62")
    it('englishIsOfferedInANumberFieldAndGoesInAsItIsInAPassword', 0,
      async () => harnessCase('CommonHarness/englishIsOfferedInANumberFieldAndGoesInAsItIsInAPassword', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENGLISH_AUTO_CAPS, true]));
        taps(h, ['lang']);
        const goes = (pattern: number, digits: string[]): string => {
          const field = new FakeField(pattern);
          h.switchField(field);
          digits.forEach((d: string) => Typing.key(d));
          h.settle();
          // the pad first, but in a password and a code
          if (h.acts.board === 'Number') {
            taps(h, ['back']);
          }
          h.type('hel');
          const offered = Typing.shown.candidates.some((w: string) => /^hel[a-z]/i.test(w));
          taps(h, ['space']);
          return `${field.text}|${offered}`;
        };
        const seen = [inputMethodEngine.PATTERN_NUMBER, inputMethodEngine.PATTERN_PHONE, inputMethodEngine.PATTERN_ONE_TIME_CODE,
          inputMethodEngine.PATTERN_PASSWORD].map((p: number) => goes(p, []));
        // against a digit, as anywhere
        const after = [inputMethodEngine.PATTERN_TEXT, inputMethodEngine.PATTERN_NUMBER].map((p: number) => goes(p, ['1', '2']));
        // a code's: as typed, nothing learned of it, no capital; a number's as any other
        const kept = [inputMethodEngine.PATTERN_ONE_TIME_CODE, inputMethodEngine.PATTERN_NUMBER].map((p: number) => {
          const field = new FakeField(p);
          h.switchField(field);
          if (h.acts.board === 'Number') {
            taps(h, ['back']);
          }
          const caps = Typing.shown.wantsCaps;
          h.type('teh');
          taps(h, ['space']);
          return `${field.text}|${caps}`;
        });
        h.close();
        expect(kept.join()).assertEqual('teh |false,The |true');
        expect(seen.join()).assertEqual('Hel |true,Hel |true,hel |true,hel |false');
        expect(after[1]).assertEqual(after[0]);
      }));
    // @Uat("EN-10", "EN-41", "EN-42")
    it('capitalsAtASentenceStartButInAddresses', 0, async () => harnessCase('CommonHarness/capitalsAtASentenceStartButInAddresses', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([ENGLISH_AUTO_CAPS, true]));
      taps(h, ['lang']);
      const seen: string[] = [];
      for (const p of [inputMethodEngine.PATTERN_TEXT, inputMethodEngine.PATTERN_URI, inputMethodEngine.PATTERN_EMAIL]) {
        const field = new FakeField(p);
        h.switchField(field);
        h.type('teh');
        const offered = p === inputMethodEngine.PATTERN_TEXT && Typing.shown.candidates.includes('The');
        taps(h, ['space']);
        seen.push(`${field.text}${offered ? '+' : ''}`);
      }
      h.close();
      expect(seen.join('|')).assertEqual('The +|teh |teh ');
    }));
    // @Uat("KB-36")
    it('noGlideInAPasswordOrAnAddress', 0, async () => harnessCase('CommonHarness/noGlideInAPasswordOrAnAddress', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings(['key_drawing', 'Glide']));
      taps(h, ['lang']);
      const seen: string[] = [];
      // the plain one glides: the path is a word's
      for (const p of [inputMethodEngine.PATTERN_TEXT, inputMethodEngine.PATTERN_PASSWORD, inputMethodEngine.PATTERN_URI,
        inputMethodEngine.PATTERN_EMAIL]) {
        const field = new FakeField(p);
        h.switchField(field);
        glide(h, 'helo');
        seen.push(`${Typing.glides()} ${field.text.length > 1 ? field.text : ''}`);
      }
      h.close();
      expect(seen.join()).assertEqual('true hello ,false ,false ,false ');
    }));
    // @Uat("HW-47")
    it('handwritingStaysOnOverPanelsAndMethods', 0, async () => harnessCase('CommonHarness/handwritingStaysOnOverPanelsAndMethods', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      Typing.flipHandwriting();
      h.settle();
      const seen: boolean[] = [Typing.shown.handwriting];
      taps(h, ['numbers', 'back']);
      seen.push(Typing.shown.handwriting);
      taps(h, ['lang', 'lang']);
      seen.push(Typing.shown.handwriting);
      Typing.flipHandwriting();
      h.close();
      expect(seen.join()).assertEqual('true,true,true');
    }));
    it('theLastPhraseDeletedIsGone', 0, async () => harnessCase('CommonHarness/theLastPhraseDeletedIsGone', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const seen: boolean[] = [];
      for (const phrases of ['dz,1=上海市\n', '']) {
        await h.put(PHRASES, phrases);
        h.switchField(new FakeField());
        h.type('dz');
        seen.push(Typing.shown.candidates.includes('上海市'));
        taps(h, ['backspace', 'backspace']);
      }
      h.close();
      expect(seen.join()).assertEqual('true,false');
    }));

    // @Uat("WD-43")
    it('aHeldPhraseOrCommonWordIsDeletedFromItsList', 0, async () => harnessCase('CommonHarness/aHeldPhraseOrCommonWordIsDeletedFromItsList', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      await h.put(PHRASES, 'dz,1=上海市\nyx,1=邮箱\n');
      await h.put(COMMON_WORDS, "# youmo-common-words 1\n米字旁[mi'zi'pang]\t米\t糸\n");
      h.switchField(new FakeField());
      const seen: string[] = [];
      const cases = [['dz', '上海市', '从自定义短语中删除'], ['mzp', '糸', '从常用词中删除']];
      for (const c of cases) {
        h.type(c[0]);
        const at = Typing.shown.candidates.indexOf(c[1]);
        const line = Typing.menu(at, c[1], false).find((l: MenuLine) => l.label === c[2]);
        Typing.menuAct(present(line, c[2]).id);
        h.settle();
        seen.push(`${Typing.shown.said} ${Typing.shown.undoable} ${Typing.shown.candidates.includes(c[1])}`);
        taps(h, Array.from(c[0]).map(() => 'backspace'));
      }
      const s = h.store().read();
      // told the lists anew by the next field: still gone
      h.switchField(new FakeField());
      h.type('dz');
      seen.push(`${Typing.shown.candidates.includes('上海市')}`);
      h.close();
      expect(seen.join()).assertEqual('已从自定义短语中删除「上海市」 false false,已从常用词中删除「糸」 false false,false');
      expect(s.phrases).assertEqual('yx,1=邮箱\n');
      expect(s.commonWords).assertEqual("# youmo-common-words 1\n米字旁[mi'zi'pang]\t米\n");
    }));

    it('aPhraseFileAddsWhatTheListLacks', 0, async () => harnessCase('CommonHarness/aPhraseFileAddsWhatTheListLacks', () => {
      const list = customPhrases('dz,-1=北京\n');
      const file = utf8('dz,1=北京\ndz,2=上海\r\nDZ,2=上海\nml,-1="一\\n二"\n');
      const made = importCustomPhrases(list, file);
      expect(formatPhrases(made.added)).assertEqual('dz,2=上海\nml,-1="一\\n二"\n');
      expect(importSaid(made)).assertEqual('导入了 2 条短语');
      expect(['3', '-2', '１２', '0', '2abc'].map((t: string) => phraseOrderTyped(t)).join()).assertEqual('3,-2,12,1,1');
      const full: PhraseItem[] = [];
      for (let i = 1; i < made.most; i++) {
        full.push({ key: 'a', order: i, value: 'x' });
      }
      expect(importSaid(importCustomPhrases(full, file))).assertEqual('导入了 1 条短语；另有 2 条没导入：导入最多加到 5000 条');
    }));

    // @Uat("WD-43")
    it('aBuiltInDateDeletedFirstStaysDeletedAndTheAppSavesOverIt', 0, async () => harnessCase('CommonHarness/aBuiltInDateDeletedFirstStaysDeletedAndTheAppSavesOverIt', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      h.type('xq');
      const dates = Typing.shown.candidates.slice();
      let gone = '';
      for (const word of dates.slice(0, 10)) {
        const line = Typing.menu(dates.indexOf(word), word, false).find((l: MenuLine) => l.label === '从自定义短语中删除');
        if (line !== undefined) {
          gone = word;
          Typing.menuAct(line.id);
          break;
        }
      }
      h.settle();
      taps(h, ['backspace', 'backspace']);
      const read = h.store().read().phrases;
      const next = `${read}yx,1=邮箱\n`;
      await h.store().put(PHRASES, next, (home: string) => putOver(putList(`${home}/host`, false, read, next)));
      h.switchField(new FakeField());
      h.type('xq');
      const back = Typing.shown.candidates.includes(gone);
      taps(h, ['backspace', 'backspace']);
      h.type('yx');
      const added = Typing.shown.candidates.includes('邮箱');
      h.close();
      expect(`${gone.length > 0} ${read.includes('xq,')} ${back} ${added}`).assertEqual('true true false true');
    }));

    // @Uat("PY-64")
    it('aWordGoneBackToAndTypedAgainIsLearnedAsChosenThere', 0, async () => harnessCase('CommonHarness/aWordGoneBackToAndTypedAgainIsLearnedAsChosenThere', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const pick = (keys: string, word: string): void => {
        h.type(keys);
        const at = Typing.shown.candidates.indexOf(word);
        expect(at >= 0).assertTrue();
        Typing.pick(at, word);
        h.settle();
      };
      const first = (): string => {
        h.switchField(filled('他'));
        h.type('dl');
        const word = Typing.shown.candidates[0];
        taps(h, ['backspace', 'backspace']);
        return word;
      };
      const wrong = first();
      expect(wrong !== '点了').assertTrue();
      for (let i = 0; i < 2; i++) {
        const field = filled('他');
        h.switchField(field);
        pick('dl', wrong);
        pick('ma', '吗');
        field.selectByRangeSync({ start: 1 + wrong.length, end: 1 + wrong.length });
        h.settle();
        taps(h, Array.from(wrong).map(() => 'backspace'));
        pick('dianle', '点了');
        expect(field.text).assertEqual('他点了吗');
      }
      const now = first();
      h.close();
      expect(now).assertEqual('点了');
    }));

    // @Uat("TB-444")
    it('eachToolbarIconHasItsOwnSizeWithinItsSlot', 0, async () => harnessCase('CommonHarness/eachToolbarIconHasItsOwnSizeWithinItsSlot', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const look = JSON.parse('{"iconPercent":80,"iconPercents":[{"name":"voice","percent":140}]}') as SceneBarLook;
      const slot = 44 * PANEL_ROOM.density;
      const near = (a: number, b: number): boolean => Math.abs(a - b) < 1;
      expect(near(barIconVp(undefined, 'voice', slot), 20)).assertTrue();
      expect(near(barIconVp(look, 'voice', slot), 28)).assertTrue();
      expect(near(barIconVp(look, 'emoji', slot), 16)).assertTrue();
      expect(near(barIconVp(look, 'voice', 30 * PANEL_ROOM.density), 24)).assertTrue();
      // the scenes the page asks the look with: turned, 紧凑, 按键边框 off
      expect(windowScenes(true, true, keyStyle('Off', '', '', '') ?? undefined).join()).assertEqual('compact,landscape,flat');
      expect(windowScenes(false, false).length).assertEqual(0);
      h.close();
    }));
  });
}
