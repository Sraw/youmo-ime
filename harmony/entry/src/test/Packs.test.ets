import { describe, expect, it } from '@ohos/hypium';
import {
  lookForPack, OpenPack, PACK_PAGES, PackDoors, PackFound, PackGate, packLine, PackLook, packToUse, PackTries, PackWatch
} from '../main/ets/common/Packs';
import { NO_FILE } from '../main/ets/common/Files';
import { PackImports, PackRun, PART_NAME } from '../main/ets/common/PackImports';
import { PackImported, PacksSwept, PackState } from 'libyoumo_ohos.so';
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
  // it is asked for as the build's to have or not (SettingsStore.regroup)
  regroupable: boolean = true;
  // the stamp of the pack there, or the code opening it throws
  there: string = '';
  fails: number = NO_FILE;
  probeFails: number = 0;
  open: number = 0;
  // the app's own pack: its version, 0 for a build without; what checking it says
  own: number = 0;
  ownGate: string = '';
  // what checking the imported one says, or that it throws
  gate: string = '';
  version: number = 2;
  standing: string = 'newer';
  checkFails: boolean = false;
  dropped: number[] = [];
  sweeps: number = 0;
  sweepFails: boolean = false;
  // an import running holds what it writes
  held: boolean = false;
  noted: string = '';
  notes: number = 0;
  noteFails: boolean = false;

  ready(): boolean {
    return this.found;
  }

  shared(): boolean {
    return this.group;
  }

  regroup(): boolean {
    this.asked++;
    if (!this.regroupable) {
      return false;
    }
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
    if (this.own === 0) {
      throw new CodedError(1);
    }
    this.open++;
    return new OpenPack(4, 100, 10, 'own', '', () => {
      this.open--;
    });
  }

  checkOwn(_pack: OpenPack): PackState {
    return { gate: this.ownGate, version: this.own, size: 328e6, said: '', standing: '' };
  }

  check(_pack: OpenPack, _own: number): PackState {
    if (this.checkFails) {
      throw new Error('check');
    }
    return { gate: this.gate, version: this.version, size: 311e6, said: '', standing: this.standing };
  }

  sweep(own: number): Promise<PacksSwept> {
    this.sweeps++;
    if (this.sweepFails) {
      return Promise.reject(new Error('sweep'));
    }
    if (this.there.length === 0 || this.standing !== 'spare') {
      return Promise.resolve({ pack: false, part: false, held: this.held } as PacksSwept);
    }
    this.dropped.push(own);
    this.there = '';
    return Promise.resolve({ pack: true, part: false, held: false } as PacksSwept);
  }

  note(stamp: string): void {
    this.notes++;
    if (this.noteFails) {
      throw new Error('note');
    }
    this.noted = stamp;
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

  run(_fd: number, _dir: string, _free: number, _own: number): Promise<PackImported> {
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
    // @Uat("SET-18")
    it('a_pack_is_downloaded_from_either_page', 0, () => {
      expect(Array.from(PACK_PAGES.entries()).map((p: [string, string]) => p.join(' ')).join('|')).assertEqual(
        'GitHub 下载 https://github.com/Sraw/youmo-ime/releases|123 云盘下载 https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB#');
    });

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

    it('the_apps_own_pack_is_used_but_for_a_newer_import_that_works', 0, () => {
      // [the imported one, its standing and gate, passed over, the stamp used, beside it]
      const rows: [string, string, string, boolean, string, string][] = [
        ['', '', '', false, 'own', ''],
        ['a', 'newer', '', false, 'a', ''],
        ['a', 'newer', '', true, 'own', 'newer'],
        ['a', 'spare', '', false, 'own', 'spare'],
        ['a', 'spare', 'needsUpdate', false, 'own', 'spare'],
        ['a', 'spare', 'damaged', false, 'own', 'spare'],
        ['a', 'kept', 'needsNewerApp', false, 'own', 'kept'],
        ['a', 'kept', 'later', false, 'own', 'kept']
      ];
      const wrong: string[] = [];
      for (const r of rows) {
        const d = new Doors();
        d.own = 4;
        d.there = r[0];
        d.standing = r[1];
        d.gate = r[2];
        const l = lookForPack(d, r[3] ? 'a' : '');
        const used = l.pack?.stamp;
        l.pack?.close();
        if (used !== r[4] || (l.beside?.standing ?? '') !== r[5] || l.own !== 4 || l.imported() !== (r[4] === 'a') || d.open !== 0) {
          wrong.push(`${r.join()}: ${used}, ${l.beside?.standing}, ${d.open} open`);
        }
      }
      expect(wrong.join('\n')).assertEqual('');
    });

    it('trouble_with_the_imported_pack_never_stops_the_apps_own', 0, () => {
      const d = new Doors();
      d.own = 4;
      // the file does not read, the directory does
      d.fails = 13900012;
      expect(look(d).pack?.stamp).assertEqual('own');
      // before the first unlock: the settings and the learning do not read either
      d.probeFails = NO_KEY;
      expect(look(d).found).assertEqual(PackFound.LATER);
      d.probeFails = 0;
      d.there = 'a';
      d.checkFails = true;
      expect(look(d).pack?.stamp).assertEqual('own');
      // no data group: nothing is imported
      d.group = false;
      d.checkFails = false;
      expect(look(d).pack?.stamp).assertEqual('own');
      expect(d.open).assertEqual(0);
    });

    it('an_own_pack_that_fails_its_check_leaves_the_imported_one', 0, () => {
      const d = new Doors();
      d.own = 4;
      d.ownGate = 'damaged';
      expect(look(d).state?.gate).assertEqual('damaged');
      d.there = 'a';
      d.standing = 'spare';
      const l = look(d);
      expect(l.pack?.stamp).assertEqual('a');
      expect(l.own).assertEqual(0);
      expect(d.open).assertEqual(0);
    });

    it('the_apps_own_version_is_told_before_the_data_directory_is_found', 0, () => {
      const d = new Doors();
      d.found = false;
      d.own = 4;
      const l = look(d);
      expect(l.found).assertEqual(PackFound.LATER);
      expect(l.pack === undefined).assertTrue();
      expect(l.own).assertEqual(4);
      expect(d.open).assertEqual(0);
    });

    it('the_app_uses_an_import_only_once_it_opened_and_else_its_own', 0, () => {
      const d = new Doors();
      let tries = new PackTries();
      let ends = 'opens';
      let opened: string[] = [];
      const wrong: string[] = [];
      // [the pack used, those an engine was opened on]
      const step = (why: string, wants: string, noted: string = '') => {
        opened = [];
        const l = packToUse(d, noted, tries, (pack: OpenPack) => {
          opened.push(pack.stamp);
          if (ends === 'throws') {
            throw new Error('open');
          }
          return ends === 'opens';
        });
        l.pack?.close();
        const got = `${l.pack?.stamp ?? 'none'} ${opened.join()}`;
        if (got !== wants || d.open !== 0 || d.notes !== 0) {
          wrong.push(`${why}: ${got}, open ${d.open}, marks ${d.notes}`);
        }
      };
      step('no pack at all', 'none ');
      d.there = 'v5';
      step('no pack of its own: nothing to use instead', 'v5 ');
      d.own = 4;
      step('opens', 'v5 v5');
      step('opened before: not again', 'v5 ');
      d.there = 'v6';
      ends = 'does not';
      step('another in its place that does not open', 'own v6');
      ends = 'opens';
      step('not tried again in this process', 'own ');
      d.there = 'v7';
      ends = 'throws';
      step('one whose opening throws', 'own v7');
      ends = 'opens';
      step('one that threw is not tried again in this process', 'own ');
      tries = new PackTries();
      step('a process that starts tries it anew', 'v7 v7');
      tries = new PackTries();
      step('one the keyboard could not open', 'own ', 'v7');
      step('a mark of an earlier pack', 'v7 v7', 'v6');
      d.standing = 'spare';
      step('no newer than its own', 'own ');
      expect(wrong.join('\n')).assertEqual('');
    });

    it('a_delete_says_what_is_used_after_it', 0, () => {
      for (const own of [0, 4]) {
        const imports = new PackImports();
        expect(imports.delete(() => {}, own)).assertTrue();
        expect(imports.said).assertEqual(own > 0 ? '已删除导入的文字包，用回自带的 v4；空间过一会儿才腾出来' : '已删除文字包，空间过一会儿才腾出来');
      }
    });

    it('the_home_page_says_which_pack_is_used', 0, () => {
      const d = new Doors();
      d.there = 'a';
      expect(packLine(look(d))).assertEqual('文字包 v2（311 MB）');
      d.own = 4;
      d.version = 5;
      expect(packLine(look(d))).assertEqual('正在用导入的 v5（311 MB），应用自带 v4');
      d.standing = 'spare';
      expect(packLine(look(d))).assertEqual('随应用自带，v4（328 MB）。以前导入的用不上了，键盘下次打开时自动删掉');
      d.gate = 'damaged';
      expect(packLine(look(d))).assertEqual('随应用自带，v4（328 MB）。导入的那份已损坏，要用请重新导入');
      d.standing = 'kept';
      d.gate = 'needsNewerApp';
      expect(packLine(look(d))).assertEqual('随应用自带，v4（328 MB）。导入的 v5 是给更新版应用的，先留着');
      d.gate = 'later';
      expect(packLine(look(d))).assertEqual('随应用自带，v4（328 MB）。导入的那份现在读不了，先留着');
      d.gate = '';
      d.standing = 'newer';
      const passed = lookForPack(d, 'a');
      passed.pack?.close();
      expect(packLine(passed)).assertEqual('导入的 v5 打不开，正在用自带的 v4（328 MB），可以删掉导入的');
      d.there = '';
      expect(packLine(look(d))).assertEqual('随应用自带，v4（328 MB）');
    });

    it('a_gate_names_the_version', 0, () => {
      expect(PackGate.refused('needsUpdate', 2)?.title).assertEqual('文字包需要更新到 v2');
      expect(PackGate.refused('needsNewerApp', 9)?.title).assertContain('v9');
      expect(PackGate.refused('damaged', 0)?.title).assertEqual('文字包已损坏，请重新导入');
      expect(PackGate.refused('later', 0)).assertUndefined();
    });

    // @Uat("SET-48")
    it('one_import_runs_at_a_time_and_nothing_touches_its_files_meanwhile', 0, async (done: Function) => {
      const imports = new PackImports();
      const run = new Run();
      let closed = 0;
      const dropped: string[] = [];
      const first = imports.start(run, 3, () => {
        closed++;
      }, '/group', 1, 0);
      expect(imports.running).assertTrue();
      expect(closed).assertEqual(1);
      expect(await imports.start(new Run(), 4, () => {
        closed++;
      }, '/group', 1, 0)).assertFalse();
      expect(closed).assertEqual(2);
      imports.dropPartial((name: string) => dropped.push(name));
      expect(imports.delete(() => dropped.push('pack'), 0)).assertFalse();
      expect(dropped.length).assertEqual(0);
      imports.cancel();
      expect(run.cancelled).assertTrue();
      run.end({ outcome: 'cancelled', version: 0, newer: 0, said: '' });
      await first;
      expect(imports.running).assertFalse();
      expect(imports.packs).assertEqual(0);
      imports.dropPartial((name: string) => dropped.push(name));
      expect(dropped.join()).assertEqual(PART_NAME);
      const next = new Run();
      const second = imports.start(next, 5, () => {
        throw new Error('not closed');
      }, '/group', 1, 0);
      expect(imports.running).assertTrue();
      next.end({ outcome: 'imported', version: 2, newer: 3, said: '' });
      await second;
      expect(imports.said).assertEqual('文字包：已用 v2 替换了更新的 v3');
      imports.kept(3, 2);
      expect(imports.said).assertEqual('文字包：保留了更新的 v3，没有导入 v2');
      expect(imports.packs).assertEqual(1);
      done();
    });
  });
}
