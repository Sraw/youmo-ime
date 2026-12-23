import { describe, expect, it } from '@ohos/hypium';
import { SceneSize } from 'libyoumo_ohos.so';
import { Box, Built, FillOp, GradientOp, KeyNode, Lacking, MAX_ROUNDS, NineSliceOp, Op, PictureOp, PopupAnswer, Scene, SceneBytes,
  ShadowOp, Shape, SlotNode, StrokeOp, TextOp, untilSized } from '../main/ets/ime/scene/SceneBytes';

// contract: youmo-scene's wire::popup for a preview of "q" over a 100 px key in the pixel theme (env 1080 by 720 at
// 2.625), as ffi-ohos answers it: first the texts it lacks, then, told their sizes (FixedMeasurer), the scene. Copied
// bytes: a change to the wire format is to be copied here too
// iOS's SceneBytesTests.swift reads these two constants by name
const LACKING_Q = '02020100000001000000710600000073797374656d900100000000000000304e400000000000000000';
const PREVIEW_Q =
  '02000000000000000059400000000000007340000000000100000007000000707265766965770000000007000000707265766965770000' +
  '00000000000000000000000000000000000000000000594000000000000073400000000000002540000000000000254000000000000025' +
  '40000000000000254000000000000000000000000000000000000000000000594000000000000073400000000000000000000000000000' +
  '00000000000000000059400000000000007340000000000000000000000000000000000000000000000000000000000000000000000000' +
  '0000494000000000000063400000000000000000000000000000f0bf000000000200000000000000030000000400000000000000000000' +
  '00000000000000000000000000594000000000005473400000000000002540000000000000254000000000000025400000000000002540' +
  '00000000000015400000003300000000000000000000000000000000000000000000000059400000000000007340000000000000254000' +
  '0000000000254000000000000025400000000000002540eeeeeeff000801000000713333333333e33f4000000000006955400600000073' +
  '797374656d900100000000000000304e40212121ff000000000000f03f00000000000000000000000000000000000001050000006c6162' +
  '656c0100000000030000000400000000000000000000000000000000000000000000005940000000000054734000000000000025400000' +
  '00000000254000000000000025400000000000002540000000000000154000000033000000000000000000000000000000000000000000' +
  '000000594000000000000073400000000000002540000000000000254000000000000025400000000000002540eeeeeeff000801000000' +
  '713333333333e33f4000000000006955400600000073797374656d900100000000000000304e40212121ff000000000000f03f00000000' +
  '000000000000000000000000000001050000006c6162656c01000000710000000001010000007100000000000000080000007374616e64' +
  '61726400000000000100000000000000000000000000000000000000000000000000000059400000000000007340000000000000000000' +
  '00000000000000000000000000594000000000000073400000000000000000000000000000000000000000000000000000594000000000' +
  '00007340010100000000';

// contract: youmo-scene's wire::build of two unlabelled keys, a and b, in the pixel theme with a sound of a's own: own.wav
const OWN_SOUND_A =
  '02000000000000e090400000000000808640010000000000000000000000000000000000000000000000000000e090400000000000808640' +
  '0000000000000000000000000000000000000000000000000000000000000000eeeeeeff0002000000010000006100000000060000006c65' +
  '7474657200000000000000801f4000000000006032400000000000a180400000000000ed8540000000000000254000000000000025400000' +
  '0000000025400000000000002540000000000000000000000000000000000000000000e08040000000000080864000000000000000000000' +
  '000000000000000000000000e080400000000000808640000000000000000000000000000000000000000000000000000000000000000000' +
  '00000000e0704000000000008076400000000000000000000000000000f0bf0000000002000000000000000200000004000000000000801f' +
  '4000000000006032400000000000a18040000000000002864000000000000025400000000000002540000000000000254000000000000025' +
  '400000000000000000c2c2c2ff00000000000000801f4000000000006032400000000000a180400000000000ed8540000000000000254000' +
  '0000000000254000000000000025400000000000002540ffffffff0001000000000300000004000000000000801f40000000000060324000' +
  '00000000a18040000000000002864000000000000025400000000000002540000000000000254000000000000025400000000000000000c2' +
  'c2c2ff00000000000000801f4000000000006032400000000000a180400000000000ed854000000000000025400000000000002540000000' +
  '00000025400000000000002540ffffffff0000000000000000801f4000000000006032400000000000a180400000000000ed854000000000' +
  '000025400000000000002540000000000000254000000000000025400000001f0000000000010000000400000073656e6401000000610000' +
  '000000000000080000007374616e6461726401070000006f776e2e7761760000000001000000000000000000000000000000000000000000' +
  '0000000000e0804000000000008086400000000000801f4000000000006032400000000000a180400000000000ed85400100000062000000' +
  '00060000006c6574746572000000000000001f814000000000006032400000000080c090400000000000ed85400000000000002540000000' +
  '0000002540000000000000254000000000000025400000000000e0804000000000000000000000000000e090400000000000808640000000' +
  '000000e0804000000000000000000000000000e0904000000000008086400000000000000000000000000000000000000000000000000000' +
  '000000000000000000000050894000000000008076400000000000000000000000000000f0bf000000000200000000000000020000000400' +
  '00000000001f814000000000006032400000000080c090400000000000028640000000000000254000000000000025400000000000002540' +
  '00000000000025400000000000000000c2c2c2ff000000000000001f814000000000006032400000000080c090400000000000ed85400000' +
  '000000002540000000000000254000000000000025400000000000002540ffffffff00010000000003000000040000000000001f81400000' +
  '0000006032400000000080c09040000000000002864000000000000025400000000000002540000000000000254000000000000025400000' +
  '000000000000c2c2c2ff000000000000001f814000000000006032400000000080c090400000000000ed8540000000000000254000000000' +
  '0000254000000000000025400000000000002540ffffffff00000000000000001f814000000000006032400000000080c090400000000000' +
  'ed854000000000000025400000000000002540000000000000254000000000000025400000001f0000000000010000000400000073656e64' +
  '01000000620000000000000000080000007374616e6461726400000000000100000000000000000000e08040000000000000000000000000' +
  '00e09040000000000080864000000000001f814000000000006032400000000080c090400000000000ed8540000000000000000000000000' +
  '00000000000000000000000000e090400000000000808640010100000000';

function bytesOf(hex: string): ArrayBuffer {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.substring(i * 2, i * 2 + 2), 16);
  }
  return out.buffer;
}

// UTF-8 by hand: the local runner's util.TextDecoder gives ''
function utf8(bytes: Uint8Array): string {
  let out = '';
  let i = 0;
  while (i < bytes.length) {
    const b = bytes[i];
    const n = b < 0x80 ? 1 : b < 0xE0 ? 2 : b < 0xF0 ? 3 : 4;
    let c = n === 1 ? b : b & (0xFF >> (n + 1));
    for (let k = 1; k < n; k++) {
      c = (c << 6) | (bytes[i + k] & 0x3F);
    }
    out += String.fromCodePoint(c);
    i += n;
  }
  return out;
}

function sizeOf(t: Lacking): SceneSize {
  const s: SceneSize = {
    text: t.text, font: t.font, weight: t.weight, size: t.size, letterSpacing: t.letterSpacing, advance: 10,
    inkLeft: 0, inkTop: -8, inkRight: 10, inkBottom: 0, top: -10, bottom: 3
  };
  return s;
}

function rect(l: number, t: number, r: number, b: number): Shape {
  return new Shape(new Box(l, t, r, b), [0, 0, 0, 0], undefined);
}

function at(b: Box): string {
  return `${b.left},${b.top},${b.right},${b.bottom}`;
}

// a key's name, role, top and bottom
type Placed = [string, string | undefined, number, number];

function sceneOf(keys: Placed[]): Scene {
  const s = new Scene();
  s.keys = keys.map((k: Placed) => {
    const n = new KeyNode();
    n.id = k[0];
    n.role = k[1];
    n.bounds = new Box(0, k[2], 100, k[3]);
    return n;
  });
  return s;
}

function thrown(f: () => void): string {
  try {
    f();
  } catch (e) {
    return (e as Error).message;
  }
  return '';
}

export default function sceneBytesTest() {
  describe('SceneBytes', () => {
    it('a_popup_lacking_sizes_names_each_text_and_answers_nothing_yet', 0, () => {
      const lacking: Lacking[] = [];
      expect(SceneBytes.readPopup(bytesOf(LACKING_Q), lacking, utf8)).assertUndefined();
      expect(lacking.length).assertEqual(1);
      expect(lacking[0].text).assertEqual('q');
      expect(lacking[0].font).assertEqual('system');
      expect(lacking[0].weight).assertEqual(400);
      expect(lacking[0].size).assertEqual(60.375);
      expect(lacking[0].letterSpacing).assertEqual(0);
    });

    it('its_scene_once_told_is_the_key_with_its_letter', 0, () => {
      const lacking: Lacking[] = [];
      const a = SceneBytes.readPopup(bytesOf(PREVIEW_Q), lacking, utf8) as PopupAnswer;
      expect(lacking.length).assertEqual(0);
      expect(a.problems.length).assertEqual(0);
      const scene = a.scene!;
      expect(scene.width > 0 && scene.height > 0).assertTrue();
      const texts = scene.keys.flatMap((k) => k.ops(false)).concat(scene.base)
        .filter((o: Op) => o instanceof TextOp).map((o: Op) => (o as TextOp).text);
      expect(texts.includes('q')).assertTrue();
    });

    // contract: the press plays it before its class's
    it('a_keys_own_sound_is_read', 0, () => {
      const scene = (SceneBytes.read(bytesOf(OWN_SOUND_A), [], utf8) as Built).scene!;
      expect(scene.keys.map((k: KeyNode) => `${k.id} ${k.ownSound}`).join()).assertEqual('a own.wav,b undefined');
    });

    // youmo-scene's Scene::backspace_on_top
    it('backspace_is_on_top_only_in_the_top_row', 0, () => {
      expect(sceneOf([['1', undefined, 4, 104], ['backspace', 'backspace', 4, 104], ['0', undefined, 304, 404]]).backspaceOnTop).assertTrue();
      // a row a little lower than its neighbours is the top row still
      expect(sceneOf([['1', undefined, 0, 100], ['backspace', 'backspace', 49, 149]]).backspaceOnTop).assertTrue();
      expect(sceneOf([['1', undefined, 0, 100], ['backspace', 'backspace', 50, 150]]).backspaceOnTop).assertFalse();
      expect(sceneOf([['q', undefined, 0, 100], ['backspace', 'backspace', 200, 300]]).backspaceOnTop).assertFalse();
      // by its role, not its name
      expect(sceneOf([['x', 'backspace', 0, 100], ['backspace', undefined, 200, 300]]).backspaceOnTop).assertTrue();
      expect(sceneOf([['q', undefined, 0, 100]]).backspaceOnTop).assertFalse();
      expect(sceneOf([]).backspaceOnTop).assertFalse();
    });

    it('another_format_is_refused', 0, () => {
      const b = bytesOf(PREVIEW_Q);
      new Uint8Array(b)[0] = 1;
      expect(thrown(() => SceneBytes.readPopup(b, [], utf8))).assertEqual("the popup's bytes are format 1, not 2");
      expect(thrown(() => SceneBytes.read(b, [], utf8))).assertEqual("the scene's bytes are format 1, not 2");
    });

    it('bytes_left_over_are_refused', 0, () => {
      const hex = PREVIEW_Q + '00';
      expect(thrown(() => SceneBytes.readPopup(bytesOf(hex), [], utf8))).assertEqual("1 of the popup's bytes not read");
      expect(thrown(() => SceneBytes.read(bytesOf(LACKING_Q + '0000'), [], utf8))).assertEqual("2 of the scene's bytes not read");
    });

    it('problems_and_numbers_are_answers_too', 0, () => {
      // tag 1: one problem, line 3, "x"
      const refused = SceneBytes.readPopup(bytesOf('0201' + '01000000' + '03000000' + '01000000' + '78'), [], utf8);
      expect(refused?.problems.length).assertEqual(1);
      expect(refused?.problems[0].line).assertEqual(3);
      expect(refused?.problems[0].message).assertEqual('x');
      // tag 0, kind 2: the numbers 1.5 and 2
      const numbers = SceneBytes.readPopup(bytesOf('020002' + '02000000' + '000000000000f83f' + '0000000000000040'), [], utf8);
      expect(numbers?.numbers.join(',')).assertEqual('1.5,2');
    });

    it('asked_again_with_the_sizes_told_until_answered', 0, () => {
      const answers = [LACKING_Q, PREVIEW_Q];
      let asked = 0;
      const told: string[] = [];
      const a = untilSized((lacking: Lacking[]) => SceneBytes.readPopup(bytesOf(answers[asked++]), lacking, utf8),
        (sizes: SceneSize[]) => sizes.forEach((s: SceneSize) => told.push(s.text)), sizeOf);
      expect(a?.scene !== undefined).assertTrue();
      expect(asked).assertEqual(2);
      expect(told.join(',')).assertEqual('q');
    });

    // the nine keys' column drew its syllables in the keys' gap around its face (T9-115)
    it('a_slots_face_is_its_fills_not_its_shadow_nor_its_text', 0, () => {
      const slot = new SlotNode();
      slot.bounds = new Box(0, 100, 60, 400);
      // the shadow wider, the depth's fill under the face's, a label
      slot.ops = [new ShadowOp(rect(-4, 96, 64, 410), 4, 0),
        new FillOp(rect(5, 110, 55, 395), 1, rect(5, 110, 55, 390)), new FillOp(rect(5, 110, 55, 390), 2, undefined),
        new TextOp()];
      expect(at(slot.face())).assertEqual('5,110,55,395');
      slot.ops = [new ShadowOp(rect(-4, 96, 64, 410), 4, 0)];
      expect(at(slot.face())).assertEqual('0,100,60,400');
    });

    it('a_slots_face_is_any_kind_of_fill_cut_to_the_slot', 0, () => {
      const slot = new SlotNode();
      slot.bounds = new Box(0, 100, 60, 400);
      slot.ops = [new GradientOp(rect(5, 110, 55, 395), 0, [1, 2], [0, 1])];
      expect(at(slot.face())).assertEqual('5,110,55,395');
      slot.ops = [new NineSliceOp(rect(4, 108, 56, 396), 'key.9.png', [1, 1, 1, 1], 3, undefined)];
      expect(at(slot.face())).assertEqual('4,108,56,396');
      // a picture past the slot's edge: the slot's edge
      slot.ops = [new PictureOp(rect(-10, 90, 50, 390), undefined, undefined, undefined)];
      expect(at(slot.face())).assertEqual('0,100,50,390');
    });

    // a borderless theme fills nothing: its border line, else the keys' gap
    it('a_slot_with_no_fill_has_its_border_or_the_keys_gap_for_its_face', 0, () => {
      const slot = new SlotNode();
      slot.bounds = new Box(0, 100, 60, 400);
      slot.ops = [new StrokeOp(rect(6, 111, 54, 394), 2, 1), new TextOp()];
      expect(at(slot.face())).assertEqual('6,111,54,394');
      const key = (l: number, t: number, r: number, b: number, face: Shape): KeyNode => {
        const k = new KeyNode();
        k.bounds = new Box(l, t, r, b);
        k.shape = face;
        return k;
      };
      // a letter inset 4 by 5 (its depth below), the space bar further in
      const keys = [key(60, 100, 160, 200, rect(64, 105, 156, 193)), key(60, 200, 260, 300, rect(90, 220, 230, 280))];
      slot.ops = [new TextOp()];
      expect(at(slot.face(keys))).assertEqual('4,105,56,395');
      expect(at(slot.face())).assertEqual('0,100,60,400');
    });

    it('an_answer_that_never_comes_gives_up_after_its_rounds', 0, () => {
      let asked = 0;
      const a = untilSized((lacking: Lacking[]) => {
        asked++;
        return SceneBytes.readPopup(bytesOf(LACKING_Q), lacking, utf8);
      }, (sizes: SceneSize[]) => {
      }, sizeOf);
      expect(a).assertUndefined();
      expect(asked).assertEqual(MAX_ROUNDS);
    });
  });
}
