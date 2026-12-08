import { describe, expect, it } from '@ohos/hypium';
import { lookForPack, OpenPack, PackDoors, PackFound, PackGate, PackLook, PackWatch } from '../main/ets/common/Packs';
import { NO_FILE } from '../main/ets/common/Files';
import { PackImports, PackRun, PART_NAME } from '../main/ets/common/PackImports';
import { PackImported } from 'libyoumo_ohos.so';
import { CodedError } from './Settings.test';

const NO_KEY = 13900012;
const FULL_DISK = 13900025;
const OVER_QUOTA = 13900041;

export class Doors implements PackDoors {
  found: boolean = true;
  group: boolean = true;
  // the group is there when asked again
  regroups: boolean = false;
  asked: number = 0;
  // the stamp of the pack there, or the code opening it throws
  there: string = '';
  fails: number = NO_FILE;
  probeFails: number = 0;
  open: number = 0;

  ready(): boolean {
    return this.found;
  }

  shared(): boolean {
    return this.group;
  }

  regroup(): boolean {
    this.asked++;
    this.group = this.regroups;
    this.found = !this.regroups;
    return this.regroups;
  }

  openShared(): OpenPack {
    if (this.there.length === 0) {
      throw new CodedError(this.fails);
    }
    this.open++;
    return new OpenPack(3, 0, 10, this.there, '/group/text.youmopack', () => {
      this.open--;
    });
  }

  openOwn(): OpenPack {
    return this.openShared();
  }

  probe(): void {
    if (this.probeFails !== 0) {
      throw new CodedError(this.probeFails);
    }
  }
}

// an import that ends when the test says
class Run implements PackRun {
  cancelled: boolean = false;
  end: (made: PackImported) => void = () => {};

  run(_fd: number, _dir: string, _free: number): Promise<PackImported> {
    return new Promise<PackImported>((done: (made: PackImported) => void) => {
      this.end = done;
    });
  }

  progress(): number {
    return 0.5;
  }

  cancel(): void {
    this.cancelled = true;
  }
}

function look(d: Doors): PackLook {
  const l = lookForPack(d);
  l.pack?.close();
  return l;
}

export default function packsTest() {
  describe('Packs', () => {
    it('only_a_missing_file_in_an_open_directory_is_no_pack', 0, () => {
      const d = new Doors();
      expect(look(d).found).assertEqual(PackFound.NONE);
      d.probeFails = FULL_DISK;
      expect(look(d).found).assertEqual(PackFound.NONE);
      d.probeFails = OVER_QUOTA;
      expect(look(d).found).assertEqual(PackFound.NONE);
      // before the first unlock the names are not there, and none can be made
      d.probeFails = NO_KEY;
      expect(look(d).found).assertEqual(PackFound.LATER);
      d.probeFails = 0;
      d.fails = NO_KEY;
      expect(look(d).found).assertEqual(PackFound.LATER);
      d.there = 'a';
      expect(look(d).found).assertEqual(PackFound.THERE);
      d.found = false;
      expect(look(d).found).assertEqual(PackFound.LATER);
      expect(d.open).assertEqual(0);
    });

    it('the_keyboard_takes_a_replaced_pack_at_the_next_field_and_keeps_its_engine_while_it_cannot_tell', 0, () => {
      const d = new Doors();
      const w = new PackWatch();
      const tried = (gate: PackGate | undefined): void => {
        const pack = lookForPack(d).pack;
        if (pack !== undefined) {
          w.tried(pack, gate);
          pack.close();
        }
      };
      expect(w.changed(look(d), true)).assertTrue();
      expect(w.gate?.title).assertEqual('需要导入文字包才能打字');
      d.there = 'a';
      expect(w.changed(look(d), true)).assertTrue();
      expect(w.gate).assertUndefined();
      tried(undefined);
      expect(w.changed(look(d), true)).assertFalse();
      d.there = '';
      d.fails = NO_KEY;
      expect(w.changed(look(d), true)).assertFalse();
      expect(w.gate).assertUndefined();
      d.there = 'b';
      expect(w.changed(look(d), true)).assertTrue();
      // a pack refused stays so until another is there
      tried(PackGate.refused('damaged', 0));
      expect(w.changed(look(d), true)).assertFalse();
      expect(w.gate?.title).assertEqual('文字包已损坏，请重新导入');
      d.there = 'c';
      expect(w.changed(look(d), true)).assertTrue();
      expect(w.gate).assertUndefined();
      tried(undefined);
      // deleted by the app
      d.there = '';
      d.fails = NO_FILE;
      expect(w.changed(look(d), true)).assertTrue();
      expect(w.gate !== undefined).assertTrue();
    });

    it('a_gate_names_the_version', 0, () => {
      expect(PackGate.refused('needsUpdate', 2)?.title).assertEqual('文字包需要更新到 v2');
      expect(PackGate.refused('needsNewerApp', 9)?.title).assertContain('v9');
      expect(PackGate.refused('damaged', 0)?.title).assertEqual('文字包已损坏，请重新导入');
      expect(PackGate.refused('later', 0)).assertUndefined();
    });

    it('one_import_runs_at_a_time_and_nothing_touches_its_files_meanwhile', 0, async (done: Function) => {
      const imports = new PackImports();
      const run = new Run();
      let closed = 0;
      const dropped: string[] = [];
      const first = imports.start(run, 3, () => {
        closed++;
      }, '/group', 1);
      expect(imports.running).assertTrue();
      expect(closed).assertEqual(1);
      expect(await imports.start(new Run(), 4, () => {
        closed++;
      }, '/group', 1)).assertFalse();
      expect(closed).assertEqual(2);
      imports.dropPartial((name: string) => dropped.push(name));
      expect(imports.delete(() => dropped.push('pack'))).assertFalse();
      expect(dropped.length).assertEqual(0);
      imports.cancel();
      expect(run.cancelled).assertTrue();
      run.end({ outcome: 'cancelled', version: 0, said: '' });
      await first;
      expect(imports.running).assertFalse();
      expect(imports.packs).assertEqual(0);
      imports.dropPartial((name: string) => dropped.push(name));
      expect(dropped.join()).assertEqual(PART_NAME);
      const next = new Run();
      const second = imports.start(next, 5, () => {
        throw new Error('not closed');
      }, '/group', 1);
      expect(imports.running).assertTrue();
      next.end({ outcome: 'imported', version: 2, said: '' });
      await second;
      expect(imports.said).assertEqual('已导入文字包 v2');
      expect(imports.packs).assertEqual(1);
      done();
    });
  });
}
