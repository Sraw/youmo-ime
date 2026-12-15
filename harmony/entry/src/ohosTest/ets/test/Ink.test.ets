import { fileIo } from '@kit.CoreFileKit';
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { describe, it, expect, TestType } from '@ohos/hypium';
import { Handwriting, Opener } from 'libyoumo_ohos.so';

// ink/check's
const TOLERANCE = 0.05;
// of Android's 20: the last may be another's by the tolerance
const SHARED = 18;

// the test library's alone: the reading turn gave, each its text and score in one
interface Replayed {
  given(): string[];
}

// the app's files/ink (tools/replay.sh): each of ink/check's 520 inks written through the N-API Handwriting, the recognizer
// on its own thread and noticed back, as Android read it
export default function inkTest() {
  describe('Ink', () => {
    it('reads_the_480_inks_as_android', TestType.FUNCTION, async () => {
      const root = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir + '/ink';
      const lines = (name: string): string[] => fileIo.readTextSync(`${root}/${name}`).trimEnd().split('\n');
      const golden = lines('golden.tsv').filter((l: string) => !l.startsWith('# '));
      const engine = new Opener().open(`${root}/text.youmopack`, undefined, 0);
      let noticed = (): void => {};
      const pad = new Handwriting(() => noticed());
      pad.engine(engine);
      const off: string[] = [];
      let worst = 0;
      const inks = lines('inks.tsv');
      for (let i = 0; i < inks.length; i++) {
        pad.restart();
        // read after each stroke: the last reading is the whole character's
        const strokes = inks[i].split('\t')[1].split(';').map((s: string) => s.split(',').map((v: string) => Number(v)));
        for (const s of strokes) {
          pad.down(engine, s[0], s[1]);
          pad.moved(s.slice(2));
          pad.up(0);
        }
        const read = await new Promise<string[]>((done) => {
          let last: string[] = [];
          let quiet = -1;
          const take = (): void => {
            for (let t = pad.turn(); t !== null; t = pad.turn()) {
              if (t.kind === 'reading' && engine !== null) {
                last = (pad as Object as Replayed).given();
                pad.deliver(engine, false);
              }
            }
            clearTimeout(quiet);
            // no key is held once all is read
            if (pad.press(engine, 1)) {
              done(last);
            } else {
              quiet = setTimeout(take, 5);
            }
          };
          noticed = take;
          take();
        });
        noticed = () => {};
        const of = (r: string): [string, number] => {
          const c = String.fromCodePoint(r.codePointAt(0) as number);
          return [c, Number(r.substring(c.length))];
        };
        const here = new Map<string, number>(read.map(of));
        const android = golden[i].split(' ').map(of);
        const shared = android.filter((a) => here.has(a[0]));
        const apart = Math.max(...shared.map((a) => Math.abs(a[1] - (here.get(a[0]) as number))));
        worst = Math.max(worst, apart);
        if (read.length === 0 || of(read[0])[0] !== android[0][0] || shared.length < SHARED || apart > TOLERANCE) {
          off.push(`${i}: ${read[0]} here, ${android[0][0]} on Android, ${shared.length} shared, ${apart} apart`);
        }
      }
      pad.close();
      console.info(`youmo ink: ${inks.length} read, scores at most ${worst.toFixed(4)} apart`);
      expect(inks.length).assertEqual(520);
      expect(golden.length).assertEqual(520);
      expect(off.join('\n')).assertEqual('');
    });
  });
}
