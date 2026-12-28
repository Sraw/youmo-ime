import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo } from '@kit.CoreFileKit';
import { describe, expect, it } from '@ohos/hypium';
import { BackupCaps, BackupFavorite, BackupLocal, BackupPending, BackupPlatform, BackupRestore, ClipCard, Clips, LearningHold } from 'libyoumo_ohos.so';
import { BackupTasks } from '../../../main/ets/common/BackupTasks';
import { localOf, methodsChange } from '../../../main/ets/common/BackupSettings';
import { ENABLED_METHODS, ENGLISH, INPUT_METHODS, methodsOf, PINYIN, SHUANGPIN, WUBI } from '../../../main/ets/common/InputMethods';
import { withLayoutGestures } from '../../../main/ets/common/LayoutGestures';
import { CLIPBOARD_DIR, committed, RESTORE_DIR, rootsOf } from '../../../main/ets/common/RestoreFiles';
import { BACKUP_IN, BACKUP_OUT, importTemp, OWNS, Restores, RESTORES, sweepTemps, THEME_IN } from '../../../main/ets/common/Restores';
import { BackupAsk, RESTORE as LEARNING_RESTORE, REVERT } from '../../../main/ets/common/KeptBackups';
import { Settings, SettingsStore, Writer } from '../../../main/ets/common/Settings';
import { CLIPBOARD_BUSY, CLIPBOARD_FAILED, CLIPBOARD_UNREAD } from '../../../main/ets/common/BackupTexts';
import { mailWaits } from '../../../main/ets/common/ClearLearned';
import { WORDS_ANSWERED } from '../../../main/ets/common/Words';
import { SeenFiles, SystemData } from '../../../main/ets/common/SettingsFiles';
import { MemoryPrefs } from './MemoryPrefs';
import { BaseShelf } from '../../../main/ets/common/BaseShelf';
import { Typing } from '../../../main/ets/ime/Typing';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { afterCase, harnessCase, present } from './Strict';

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

function caps(dir: string): BackupCaps {
  return {
    platform: BackupPlatform.Ohos, appVersion: '0.8.1', restores: RESTORES, owns: OWNS, themes: [], inputMethods: ['pinyin'],
    free: [{ volume: dir, free: 1 << 30, disk: 0 }]
  };
}

const LOCAL: BackupLocal = { settingsJson: '{"v":1,"values":{}}', inputMethodsJson: '{"v":1,"enabled":[],"offered":["pinyin"]}' };

// the steps that are the settings' only said done
async function over(tasks: BackupTasks, p: BackupPending): Promise<void> {
  while (p.steps.length > 0) {
    const step = p.steps[0];
    await tasks.begins(p.turn, step);
    p = await tasks.done(p.turn, step);
  }
  expect(p.stillPending).assertFalse();
}

export default function restoresHarnessTest() {
  describe('RestoresHarness', () => {
    // nothing owed by the files' names, sizes and times: the page looks at them whole, a start of the app does not
    // @Uat("TBL-144")
    it('theBasesPageMakesADamagedFileAgain', 0, async () => harnessCase('RestoresHarness/theBasesPageMakesADamagedFileAgain', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const context = present(Typing.contextOf(), 'the context');
      const shelf = new BaseShelf(context, h.store());
      const picked = `${context.cacheDir}/mine.txt`;
      fileIo.writeSync(fileIo.openSync(picked, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE).fd, '乲义\tni hao\t1\n');
      const file = fileIo.openSync(picked);
      const read = await shelf.prepare(file.fd, 'mine.txt');
      fileIo.closeSync(file);
      expect((await shelf.import(read[0], 'mine', read[1].words)).outcome).assertEqual('words');
      const merged = `${present(shelf.dir(), 'the data')}/merged.ymd`;
      const bytes = (): Uint8Array => {
        const f = fileIo.openSync(merged);
        const b = new ArrayBuffer(fileIo.statSync(f.fd).size);
        fileIo.readSync(f.fd, b);
        fileIo.closeSync(f);
        return new Uint8Array(b);
      };
      const whole = bytes().join();
      const wrong = bytes();
      wrong[wrong.length - 1] ^= 1;
      const f = fileIo.openSync(merged, fileIo.OpenMode.WRITE_ONLY);
      fileIo.writeSync(f.fd, wrong.buffer);
      fileIo.closeSync(f);
      const start = await shelf.updateOwed(true);
      const left = bytes().join() === whole;
      const page = await shelf.updateOwed(false);
      const again = bytes().join() === whole;
      const more = await shelf.updateOwed(false);
      h.close();
      expect(`${start} ${left} ${page} ${again} ${more}`).assertEqual('false false true true false');
    }));

    // a backup of this app's with none of what it has pages for
    // @Uat("PR-147")
    it('whatTheBackupHasNoneOfIsClearedAndBackWithUndo', 0, async () => harnessCase('RestoresHarness/whatTheBackupHasNoneOfIsClearedAndBackWithUndo', async () => {
      const group = groupOf({});
      const text = (path: string): string => fileIo.accessSync(path) ? fileIo.readTextSync(path) : '';
      const bare = `${group}/bare`;
      const phone = `${group}/phone`;
      const files = [`${phone}/host/pinyin/customphrase`, `${phone}/host/pinyin/commonwords.txt`, `${phone}/host/voice/writing.txt`];
      const was = ['mine,1=我的\n', '公司=幽默公司\n', '幽默=莫猴\n'];
      [bare, `${phone}/host/pinyin`, `${phone}/host/voice`].forEach((d: string) => fileIo.mkdirSync(d, true));
      files.forEach((f: string, i: number) => {
        const file = fileIo.openSync(f, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
        fileIo.writeSync(file.fd, was[i]);
        fileIo.closeSync(file);
      });
      const out = `${group}/bare.youmobackup`;
      await new BackupTasks(rootsOf(bare), 'a').export(caps(bare), {
        build: 1, created: 7, settingsJson: LOCAL.settingsJson, inputMethodsJson: LOCAL.inputMethodsJson, favorites: [], clipFolders: [], customThemes: [], android: []
      }, undefined, out);
      const tasks = new BackupTasks(rootsOf(phone), 'b');
      const read = await tasks.inspect(out, caps(phone), 'owner');
      expect(read.restore.filter((r: BackupRestore) => String(r.how) === 'Clear').map((r: BackupRestore) => String(r.kind)).join())
        .assertEqual('CustomPhrase,CommonWords,RareChars,VoiceWriting,QuickPhrase,FcitxConfig');
      await over(tasks, await tasks.commit('owner', LOCAL, []));
      expect(files.map(text).join('')).assertEqual('');
      await over(tasks, await tasks.undo('undo', LOCAL));
      expect(files.map(text).join('')).assertEqual(was.join(''));
    }));

    // the folders alone too; what the phone has in one stays there, and a backup of before 0.8.1 has none
    // @Uat("PR-150", "PR-151")
    it('aBackupsFoldersJoinThePhones', 0, async () => harnessCase('RestoresHarness/aBackupsFoldersJoinThePhones', async () => {
      const group = groupOf({});
      const there = `${group}/there/${CLIPBOARD_DIR}`;
      const phone = `${group}/phone/${CLIPBOARD_DIR}`;
      const alone = `${group}/alone/${CLIPBOARD_DIR}`;
      [there, phone, alone].forEach((d: string) => fileIo.mkdirSync(d, true));
      const keep = (dir: string, text: string, folder: string): void => {
        const clips = new Clips(dir);
        const id = clips.add(text, 1, 50) ?? 0;
        clips.favorite(id, 1);
        if (folder.length > 0) {
          clips.newFolder(folder, null, 1);
          clips.setFolder(id, folder);
        }
      };
      const all = (dir: string): string => {
        const page = new Clips(dir).page(true);
        return `${page.folders.join()}|${page.cards.map((c: ClipCard) => `${c.shown}:${c.folder}`).sort().join(' ')}`;
      };
      const backup = async (dir: string, folders: string[], favorites: BackupFavorite[], out: string): Promise<void> => {
        await new BackupTasks(rootsOf(dir), 'a').export(caps(dir), {
          build: 1, created: 7, settingsJson: LOCAL.settingsJson, inputMethodsJson: LOCAL.inputMethodsJson, favorites: favorites, clipFolders: folders,
          customThemes: [], android: []
        }, undefined, `${group}/${out}`);
      };
      let turns = 0;
      const restore = async (dir: string, from: string): Promise<void> => {
        const owner = `owner${turns++}`;
        const tasks = new BackupTasks(rootsOf(dir), owner);
        await tasks.inspect(`${group}/${from}`, caps(dir), owner);
        await over(tasks, await tasks.commit(owner, LOCAL,
          [{ src: 'staging/clipboard/favorites.json', root: CLIPBOARD_DIR, rel: 'favorites-to-merge.json' }]));
      };
      keep(there, '甲', '工作');
      keep(there, '乙', '工作');
      keep(there, '丙', '');
      new Clips(there).newFolder('空的', null, 1);
      keep(phone, '甲', '家');
      keep(phone, '乙', '');
      new Clips(phone).newFolder('工作', null, 1);
      const from = new Clips(there).forBackup();
      await backup(`${group}/there`, from.folders, from.all, 'new.youmobackup');
      await backup(`${group}/there`, from.folders, [], 'folders.youmobackup');
      await backup(`${group}/there`, [], from.all.map((f: BackupFavorite): BackupFavorite => {
        return { text: `旧${f.text}`, time: f.time, sensitive: false, folder: '' };
      }), 'old.youmobackup');
      await restore(`${group}/phone`, 'new.youmobackup');
      const once = all(phone);
      await restore(`${group}/phone`, 'new.youmobackup');
      const twice = all(phone);
      await restore(`${group}/phone`, 'old.youmobackup');
      const old = all(phone);
      await restore(`${group}/alone`, 'folders.youmobackup');
      expect(once).assertEqual('家,工作,空的|丙: 乙:工作 甲:家');
      expect(twice).assertEqual(once);
      expect(old).assertEqual('家,工作,空的|丙: 乙:工作 旧丙: 旧乙: 旧甲: 甲:家');
      expect(all(alone)).assertEqual('工作,空的|');
    }));

    // a restore holds the clipboard's lock, which taking in the last one's favourites wants too
    // @Uat("PR-152")
    it('restoresInARowWithNoKeyboardBetween', 0, async () => harnessCase('RestoresHarness/restoresInARowWithNoKeyboardBetween', async () => {
      const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext();
      const group = groupOf({});
      const phone = `${group}/phone`;
      const phrases = (dir: string): string => `${dir}/host/pinyin/customphrase`;
      for (const name of ['一', '二', '三']) {
        const there = `${group}/${name}`;
        fileIo.mkdirSync(`${there}/host/pinyin`, true);
        const file = fileIo.openSync(phrases(there), fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
        fileIo.writeSync(file.fd, `mine,1=${name}\n`);
        fileIo.closeSync(file);
        await new BackupTasks(rootsOf(there), 'a').export(caps(there), {
          build: 1, created: 7, settingsJson: LOCAL.settingsJson, inputMethodsJson: LOCAL.inputMethodsJson,
          favorites: [{ text: `收藏${name}`, time: 1, sensitive: false, folder: '' }], clipFolders: [], customThemes: [], android: []
        }, undefined, `${group}/${name}.youmobackup`);
      }
      fileIo.mkdirSync(phone, true);
      const data = new SystemData(context, phone);
      await data.find(false);
      const prefs = new MemoryPrefs();
      const store = new SettingsStore(prefs, Writer.APP, data, new SeenFiles(data));
      const restores = new Restores(context, store);
      const restore = async (name: string): Promise<string> => {
        const read = await restores.inspect(`${group}/${name}.youmobackup`);
        try {
          await restores.restore(read.owner, 'ohos');
          return `${Restores.pending === undefined}`;
        } catch (e) {
          await restores.discard(read.owner);
          return (e as Error).message;
        }
      };
      const waits = (): boolean => fileIo.accessSync(`${phone}/${CLIPBOARD_DIR}/favorites-to-merge.json`);
      const now = (): string => fileIo.readTextSync(phrases(phone)).trim();
      // 快速输入's lock is waited for under the learning's: told as what it is, not as the keyboard's
      fileIo.mkdirSync(`${phone}/host/data/quickphrase.d`, true);
      const quick = fileIo.openSync(`${phone}/host/data/quickphrase.d/.lock`, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
      quick.tryLock(true);
      expect(await restore('一')).assertEqual(CLIPBOARD_BUSY);
      fileIo.closeSync(quick);
      expect(waits()).assertFalse();
      expect(await restore('一')).assertEqual('true');
      expect(waits()).assertTrue();
      // the lists of words are asked of the keyboard's next field, where it ever made them
      expect(store.read().wordsAsked).assertEqual('');
      await new SettingsStore(prefs, Writer.KEYBOARD, data, new SeenFiles(data)).put(WORDS_ANSWERED, '1');
      expect(await restore('二')).assertEqual('true');
      const asked = store.read().wordsAsked;
      expect(asked.length > 0).assertTrue();
      expect(now()).assertEqual('mine,1=二');
      // the clipboard at something else: nothing changed, and those waiting stay
      const busy = new LearningHold(`${phone}/engine`);
      expect(busy.held).assertTrue();
      expect(await restore('三')).assertEqual(CLIPBOARD_BUSY);
      busy.release();
      expect(waits() && now() === 'mine,1=二').assertTrue();
      // nor where they cannot be written (a disk cannot be full here: youmo-kept's tests)
      const unwritten = `${phone}/${CLIPBOARD_DIR}/clips.json.new`;
      fileIo.mkdirSync(unwritten);
      expect(await restore('三')).assertEqual(CLIPBOARD_FAILED);
      fileIo.rmdirSync(unwritten);
      expect(waits() && now() === 'mine,1=二').assertTrue();
      expect(store.read().wordsAsked).assertEqual(asked);
      // the app ended with a third committed and none of its steps done
      const ended = new BackupTasks(rootsOf(phone), 'ended');
      await ended.inspect(`${group}/三.youmobackup`, caps(phone), 'third');
      new Clips(`${phone}/${CLIPBOARD_DIR}`).takeIn();
      await ended.commit('third', LOCAL, [{ src: 'staging/clipboard/favorites.json', root: CLIPBOARD_DIR, rel: 'favorites-to-merge.json' }]);
      expect(await restore('二')).assertEqual('true');
      const kept = (): string => new Clips(`${phone}/${CLIPBOARD_DIR}`).page(true).cards.map((c: ClipCard) => c.shown).sort().join();
      // the last one alone is undone, and no favourite with it, read since or not
      expect(waits()).assertTrue();
      await restores.undo();
      expect(now()).assertEqual('mine,1=三');
      expect(kept()).assertEqual(['收藏一', '收藏二', '收藏三'].sort().join());
      expect(await restores.undoInfo() === undefined).assertTrue();
      // undone while the clipboard does not read: its favourite waits till it does, and a restore till then is refused
      const clips = `${phone}/${CLIPBOARD_DIR}/clips.json`;
      new Clips(`${phone}/${CLIPBOARD_DIR}`).clear(1);
      expect(await restore('二')).assertEqual('true');
      fileIo.renameSync(clips, `${clips}.whole`);
      fileIo.mkdirSync(clips);
      await restores.undo();
      expect(waits()).assertFalse();
      expect(await restore('三')).assertEqual(CLIPBOARD_UNREAD);
      fileIo.rmdirSync(clips);
      fileIo.renameSync(`${clips}.whole`, clips);
      expect(kept()).assertEqual('收藏二');
    }));

    // two at once each delete their own, and the next start what a process killed left
    it('importsCopiesAreTheirOwnAndSwept', 0, async () => harnessCase('RestoresHarness/importsCopiesAreTheirOwnAndSwept', () => {
      const dir = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/temps`;
      fileIo.mkdirSync(dir);
      afterCase(() => fileIo.rmdirSync(dir));
      const copies = [THEME_IN, THEME_IN, BACKUP_IN, BACKUP_IN].map((n: string) => importTemp(dir, n));
      expect(new Set<string>(copies).size).assertEqual(4);
      copies.concat([`${dir}/${THEME_IN}`, `${dir}/${BACKUP_OUT}.words`, `${dir}/base-1766600000000.txt`, `${dir}/mine`]).forEach((p: string) => {
        fileIo.closeSync(fileIo.openSync(p, fileIo.OpenMode.CREATE));
      });
      sweepTemps(dir);
      expect(fileIo.listFileSync(dir).join()).assertEqual('mine');
    }));

    // the preference as the restore and its undo write it
    // @Uat("PR-153")
    it('theInputMethodsInUseStay', 0, async () => harnessCase('RestoresHarness/theInputMethodsInUseStay', async () => {
      const group = groupOf({});
      const there = `${group}/there`;
      const phone = `${group}/phone`;
      [there, phone].forEach((d: string) => fileIo.mkdirSync(d, true));
      const prefs = (list: string[]): Map<string, string> => new Map(list.length > 0 ? [[ENABLED_METHODS, JSON.stringify(list)]] : []);
      const has = (dir: string): BackupCaps => {
        const c = caps(dir);
        c.inputMethods = INPUT_METHODS.map((m: string[]) => m[0]);
        return c;
      };
      const out = `${group}/list.youmobackup`;
      const its = localOf(prefs([WUBI, ENGLISH]), []);
      await new BackupTasks(rootsOf(there), 'a').export(has(there), {
        build: 1, created: 7, settingsJson: its.settingsJson, inputMethodsJson: its.inputMethodsJson, favorites: [], clipFolders: [], customThemes: [], android: []
      }, undefined, out);
      const tasks = new BackupTasks(rootsOf(phone), 'b');
      const wrote = async (p: BackupPending): Promise<string> => {
        const change = methodsChange(p.inputMethodsJson ?? '');
        await over(tasks, p);
        return change.removes.length > 0 ? 'none' : methodsOf(String(change.puts[0][1])).join();
      };
      let turns = 0;
      const restore = async (now: Map<string, string>): Promise<string> => {
        // one of its own each time, as the page has: the last one's is the undo's
        const owner = `owner${++turns}`;
        await tasks.inspect(out, has(phone), owner);
        return wrote(await tasks.commit(owner, localOf(now, []), []));
      };
      const mine = [PINYIN, SHUANGPIN, ENGLISH];
      const merged = [WUBI, ENGLISH, PINYIN, SHUANGPIN];
      expect(await restore(prefs(mine))).assertEqual(merged.join());
      expect(await wrote(await tasks.undo('undo', localOf(prefs(merged), [])))).assertEqual(mine.join());
      expect(await restore(prefs(merged))).assertEqual(merged.join());
      // as installed, nothing stored
      expect(await restore(prefs([]))).assertEqual([WUBI, ENGLISH].join());
      expect(await wrote(await tasks.undo('undo2', localOf(prefs([WUBI, ENGLISH]), [])))).assertEqual('none');
    }));

    // @Uat("PR-145")
    it('aBackupWaitsForALearningRestoreNotDone', 0, async () => harnessCase('RestoresHarness/aBackupWaitsForALearningRestoreNotDone', () => {
      const s = new Settings();
      const waits = [mailWaits(s)];
      for (const op of [LEARNING_RESTORE, REVERT]) {
        const ask: BackupAsk = { asked: 9, ops: [{ id: 9, op: op, name: 'a' }] };
        s.backupAsk = JSON.stringify(ask);
        s.backupAnswer = '';
        waits.push(mailWaits(s));
        s.backupAnswer = '{"done":9}';
        waits.push(mailWaits(s));
      }
      expect(waits.join()).assertEqual('false,true,false,true,false');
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

    // the app not opened since 0.8.0: the keyboard asks at every field, and reads the layouts at the first alone
    // @Uat("ST-600")
    it('whatALayoutWroteIsReadOnceForTheKeyboard', 0, async () => harnessCase('RestoresHarness/whatALayoutWroteIsReadOnceForTheKeyboard', async () => {
      const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext();
      const home = `${context.filesDir}/layout-gestures`;
      fileIo.mkdirSync(`${home}/layouts`, true);
      afterCase(() => fileIo.rmdirSync(home));
      const layout = `${home}/layouts/mine.xml`;
      const file = fileIo.openSync(layout, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
      fileIo.writeSync(file.fd, '<keyboard xmlns="https://youmo-ime/layout/1" id="mine" name="Mine" family="letters" columns="10"><row>' +
        '<key id="ha" label="哈" send="commit:哈" shortcut="mine/ha" long-press="commit:嘿"/></row></keyboard>');
      fileIo.closeSync(file);
      const data = new SystemData(context, home);
      await data.find(false);
      const store = new SettingsStore(new MemoryPrefs(), Writer.KEYBOARD, data, new SeenFiles(data));
      const listsOver = (own: string): string => {
        const read = store.read();
        read.keyLists = own;
        return withLayoutGestures(store, read).keyLists ?? '';
      };
      // lists no other case has, which the process may have moved for already
      expect(listsOver('@2\nfull/q\tset\t*\t一').includes('嘿')).assertTrue();
      fileIo.unlinkSync(layout);
      expect(listsOver('@2\nfull/q\tset\t*\t一').includes('嘿')).assertTrue();
      const again = listsOver('@2\nfull/q\tset\t*\t二');
      expect(again.includes('嘿')).assertFalse();
      expect(again.includes('full/q')).assertTrue();
    }));
  });
}
