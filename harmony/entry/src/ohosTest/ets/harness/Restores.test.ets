import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { describe, expect, it } from '@ohos/hypium';
import { committed, RESTORE_DIR } from '../../../main/ets/common/RestoreFiles';
import { BACKUP_IN, BACKUP_OUT, importTemp, sweepTemps, THEME_IN } from '../../../main/ets/common/Restores';
import { afterCase, harnessCase } from './Strict';

const RESTORE = '3f0c1a52-7d1e-4b7c-9a53-0c8f6f1d2e4b';

// a data group with nothing in it but [dirs] of restores, each with its files
function groupOf(dirs: Record<string, string[]>): string {
  const group = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/restores-group`;
  const clear = (): void => {
    if (fileIo.accessSync(group)) {
      fileIo.rmdirSync(group);
    }
  };
  clear();
  afterCase(clear);
  Object.keys(dirs).forEach((name: string) => {
    fileIo.mkdirSync(`${group}/${RESTORE_DIR}/${name}`, true);
    dirs[name].forEach((file: string) => {
      fileIo.closeSync(fileIo.openSync(`${group}/${RESTORE_DIR}/${name}/${file}`, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE));
    });
  });
  return group;
}

export default function restoresHarnessTest() {
  describe('RestoresHarness', () => {
    // two at once each delete their own, and the next start what a process killed left
    it('importsCopiesAreTheirOwnAndSwept', 0, async () => harnessCase('RestoresHarness/importsCopiesAreTheirOwnAndSwept', () => {
      const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/temps`;
      fileIo.mkdirSync(dir);
      afterCase(() => fileIo.rmdirSync(dir));
      const copies = [THEME_IN, THEME_IN, BACKUP_IN, BACKUP_IN].map((n: string) => importTemp(dir, n));
      expect(new Set<string>(copies).size).assertEqual(4);
      copies.concat([`${dir}/${THEME_IN}`, `${dir}/${BACKUP_OUT}.words`, `${dir}/mine`]).forEach((p: string) => {
        fileIo.closeSync(fileIo.openSync(p, fileIo.OpenMode.CREATE));
      });
      sweepTemps(dir);
      expect(fileIo.listFileSync(dir).join()).assertEqual('mine');
    }));

    // @Uat("PR-105")
    it('aRestoreLetGoOfIsOver', 0, async () => harnessCase('RestoresHarness/aRestoreLetGoOfIsOver', () => {
      // as youmo-backup's disk.rs leaves one in the data group, its thread still at deleting it
      const gone: Record<string, string[]> = {};
      gone['.youmo-gone-22811-1766142309792-0-0'] = ['DONE.json', 'owner.json', 'journal-copy.json'];
      gone['.youmo-gone-22811-1766142309801-1-0'] = ['ROLLED_BACK.json'];
      expect(committed(groupOf(gone))).assertFalse();
    }));

    // @Uat("PR-105")
    it('aRestoreAtAnyOfItsStagesIsNot', 0, async () => harnessCase('RestoresHarness/aRestoreAtAnyOfItsStagesIsNot', () => {
      const told = ['COMMITTED.json', 'DONE.json', 'ROLLBACK.json', 'ROLLED_BACK.json', 'LEFT.json', 'journal.json'].map((stage: string) => {
        const dirs: Record<string, string[]> = {};
        dirs['.youmo-gone-22811-1766142309792-0-0'] = ['DONE.json'];
        dirs[RESTORE] = ['owner.json', stage];
        return `${stage.split('.')[0]}:${committed(groupOf(dirs))}`;
      });
      expect(told.join(' ')).assertEqual('COMMITTED:true DONE:true ROLLBACK:true ROLLED_BACK:true LEFT:false journal:false');
    }));
  });
}
