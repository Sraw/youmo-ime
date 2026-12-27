import { abilityDelegatorRegistry } from '@kit.TestKit';
import { UIUtils } from '@kit.ArkUI';
import { fileIo, fileUri } from '@kit.CoreFileKit';
import { describe, expect, it } from '@ohos/hypium';
import { CLIPBOARD_PAGE, PHRASES_PAGE, THEMES_PAGE } from '../../../main/ets/common/InputMethods';
import { NOT_ONE, openedUri, pageFor, pathOf, linked, SCHEMES_PAGE, VIEW_DATA } from '../../../main/ets/common/OpenedFiles';
import { kindOf } from '../../../main/ets/common/OpenedKind';
import { takesPlace } from '../../../main/ets/common/QuickPhrases';
import { opened as openedHere } from '../../../main/ets/common/ThemeCodec';
import { ThemeImport, ThemeTasks } from '../../../main/ets/common/ThemeImports';
import { APP_IMPORTS, PackRun } from '../../../main/ets/common/PackImports';
import { VOICE_IMPORTS, VoiceDone, VoiceRun } from '../../../main/ets/common/VoiceImports';
import { PackImported, ThemeLayouts } from 'libyoumo_ohos.so';
import { afterCase, harnessCase } from './Strict';

const SKIN = 'config_version: "1"\nname: 我的同文\nstyle:\n  color_scheme: day\npreset_color_schemes:\n  day:\n    name: 白天\n' +
  '    back_color: 0xEEEEEE\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x202020\n';

// the page a file of [name] and [text] is asked about on
function pageOf(name: string, text: string): string {
  const path = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/${name}`;
  const file = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
  afterCase(() => fileIo.unlinkSync(path));
  fileIo.writeSync(file.fd, text);
  fileIo.closeSync(file);
  return pageFor(kindOf(fileUri.getUriFromPath(path)));
}

// imports half done until [ended]
class TextRun implements PackRun {
  private readonly ended: Promise<void>;

  constructor(ended: Promise<void>) {
    this.ended = ended;
  }

  async run(): Promise<PackImported> {
    await this.ended;
    return { outcome: 'imported', version: 2, newer: 0, said: '' };
  }

  progress(): number {
    return 0.5;
  }

  cancel(): void {
  }
}

class BaseVoiceRun implements VoiceRun {
  private readonly ended: Promise<void>;

  constructor(ended: Promise<void>) {
    this.ended = ended;
  }

  async run(): Promise<VoiceDone> {
    await this.ended;
    return { outcome: 'imported', engine: 'base', version: 4, said: '' };
  }

  progress(): number {
    return 0.5;
  }

  cancel(): void {
  }
}

export default function openedHarnessTest() {
  describe('OpenedHarness', () => {
    // @Uat("ST-372", "SP-125", "ST-535", "ST-536", "ST-537", "GD-23")
    it('aFileOpenedGoesToItsPage', 0, async () => harnessCase('OpenedHarness/aFileOpenedGoesToItsPage', () => {
      expect(pageOf('opened.layout', '<keyboard id="a"/>')).assertEqual('pages/Layouts');
      // by what is in it, whatever its name
      expect(pageOf('opened.bin', '<?xml version="1.0"?>\n<keyboard id="a"/>')).assertEqual('pages/Layouts');
      expect(pageOf('opened.theme', '')).assertEqual(THEMES_PAGE);
      expect(pageOf('opened.youmosp', 'a=a')).assertEqual('pages/Schemes');
      expect(pageOf('opened.youmobackup', '')).assertEqual('pages/Backup');
      expect(pageOf('opened.md', '几行字')).assertEqual(NOT_ONE);
    }));

    // the home page's rows are drawn by these alone
    it('aPackImportsStateIsHeardByItsPage', 0, async () => harnessCase('OpenedHarness/aPackImportsStateIsHeardByItsPage', async () => {
      const heard: string[] = [];
      const hear = (m: IMonitor): void => m.dirty.forEach((p: string) => heard.push(p));
      const state = ['running', 'progress', 'said', 'packs'];
      UIUtils.addMonitor(APP_IMPORTS, state, hear, { isSynchronous: true });
      UIUtils.addMonitor(VOICE_IMPORTS, state, hear, { isSynchronous: true });
      afterCase(() => {
        UIUtils.clearMonitor(APP_IMPORTS, state, hear);
        UIUtils.clearMonitor(VOICE_IMPORTS, state, hear);
        APP_IMPORTS.said = '';
        VOICE_IMPORTS.said = '';
      });
      let end = (): void => {};
      const ended = new Promise<void>((done: () => void) => {
        end = done;
      });
      const text = APP_IMPORTS.start(new TextRun(ended), 3, () => {}, '/group', 1, 0);
      const voice = VOICE_IMPORTS.start(new BaseVoiceRun(ended), 3, () => {}, '/group', 1);
      expect(heard.join()).assertEqual('running,running');
      await new Promise<void>((done: () => void) => {
        setTimeout(done, 300);
      });
      expect(heard.splice(0).join()).assertEqual('running,running,progress,progress');
      end();
      await Promise.all([text, voice]);
      expect(heard.sort().join()).assertEqual('packs,packs,running,running,said,said');
    }));

    // a page looks at the packs again as [packs] changes, and not while an import runs; its @Monitor is a microtask
    it('anImportIsOverAsItsPacksChange', 0, async () => harnessCase('OpenedHarness/anImportIsOverAsItsPacksChange', async () => {
      const read: string[] = [];
      const text = (): void => {
        read.push(`text ${APP_IMPORTS.running} ${APP_IMPORTS.said.length > 0}`);
      };
      const voice = (): void => {
        read.push(`voice ${VOICE_IMPORTS.running} ${VOICE_IMPORTS.said.length > 0}`);
      };
      UIUtils.addMonitor(APP_IMPORTS, 'packs', text);
      UIUtils.addMonitor(VOICE_IMPORTS, 'packs', voice);
      afterCase(() => {
        UIUtils.clearMonitor(APP_IMPORTS, 'packs', text);
        UIUtils.clearMonitor(VOICE_IMPORTS, 'packs', voice);
        APP_IMPORTS.said = '';
        VOICE_IMPORTS.said = '';
      });
      await APP_IMPORTS.start(new TextRun(Promise.resolve()), 3, () => {}, '/group', 1, 0);
      await VOICE_IMPORTS.start(new BaseVoiceRun(Promise.resolve()), 3, () => {}, '/group', 1);
      await new Promise<void>((done: () => void) => {
        setTimeout(done, 50);
      });
      expect(read.join()).assertEqual('text false true,voice false true');
    }));

    // as the system resolves them; the keyboard's own files, whatever way another app writes them
    it('onlyAFileFromOutsideIsOpened', 0, async () => harnessCase('OpenedHarness/onlyAFileFromOutsideIsOpened', () => {
      const taken = (uri: string): string => `${openedUri(VIEW_DATA, uri, 'io.github.sraw.youmo', pathOf, linked) !== undefined} ${uri} ${pathOf(uri)}`;
      const own = '/data/storage/el2/base/files/a.theme';
      const refused = [`file://io.github.sraw.youmo${own}`, `file://docs${own}`, `file://${own}`, `file://docs//${own}`,
        `file://docs/storage/..${own}`, `file://docs/storage/%2E%2E${own}`, `file://docs/storage%2F..${own.split('/').join('%2F')}`,
        `file://docs/%64ata/storage/el2/base/files/a.theme`,
        `file://docs/storage/Users/currentUser/appdata/el2/base/io.github.sraw.youmo/files/a.theme`,
        `file://com.other.app/../../../..${own}`,
        `file://com.other.app/..%2F..%2F..%2F..${own}`];
      expect(refused.map(taken).filter((t: string) => t.startsWith('true')).join('; ')).assertEqual('');
      const outside = ['file://docs/storage/Users/currentUser/Download/a%20b.theme', `file://com.other.app${own}`];
      expect(outside.map(taken).filter((t: string) => t.startsWith('false')).join('; ')).assertEqual('');
    }));

    // the system lets no app make a link: one of its own
    it('aLinkIsKnown', 0, async () => harnessCase('OpenedHarness/aLinkIsKnown', () => {
      const dir = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir;
      const path = `${dir}/linked.theme`;
      const file = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
      afterCase(() => fileIo.unlinkSync(path));
      afterCase(() => fileIo.closeSync(file));
      expect([path, `/proc/self/fd/${file.fd}`, `${dir}/gone.theme`].map(linked).join()).assertEqual('false,true,false');
    }));

    // @Uat("ST-734")
    it('aSkinLetGoLeavesNothing', 0, async () => harnessCase('OpenedHarness/aSkinLetGoLeavesNothing', async () => {
      const home = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/let-go`;
      const themes = `${home}/themes`;
      fileIo.mkdirSync(themes, true);
      afterCase(() => fileIo.rmdirSync(home));
      const skin = `${home}/my.trime.yaml`;
      const file = fileIo.openSync(skin, fileIo.OpenMode.CREATE | fileIo.OpenMode.READ_WRITE);
      fileIo.writeSync(file.fd, SKIN);
      fileIo.closeSync(file);
      const layouts: ThemeLayouts = { texts: {}, made: {} };
      // before it began (the picker or the copy still open), as it is asked, and as it runs: by turns of this thread, which
      // hears of the task's end only once it lets go of the turn, as on the clock a slow phone's timer comes after that end
      const told: string[] = [];
      for (const wait of [-1, 0, 20]) {
        const page = new ThemeImport();
        if (wait < 0) {
          page.letGo();
        }
        const opening = page.open(skin, 'my.trime.yaml', themes, layouts).then(() => {
          told.push('opened');
        }, () => {
          told.push('let go');
        });
        for (let i = 0; i < wait; i++) {
          await Promise.resolve();
        }
        page.letGo();
        await opening;
      }
      expect(told.join()).assertEqual('let go,let go,let go');
      // the conversion itself hears of it
      const left = new SharedArrayBuffer(4);
      Atomics.store(new Int32Array(left), 0, 1);
      let ended = false;
      try {
        openedHere(skin, 'my.trime.yaml', themes, false, layouts, left);
      } catch (e) {
        ended = true;
      }
      expect(ended).assertTrue();
      // a page left lets go of its own alone
      const next = new ThemeImport();
      const opening = next.open(skin, 'my.trime.yaml', themes, layouts);
      new ThemeImport().letGo();
      const kept = await opening;
      expect(kept.name).assertEqual('我的同文');
      // the one let go left no files beside the one kept
      const dirs = fileIo.listFileSync(kept.dir.substring(0, kept.dir.lastIndexOf('/')));
      expect(dirs.length).assertEqual(1);
      await ThemeTasks.giveUp(themes, kept.dir);
    }));

    // @Uat("ST-653")
    it('aPageHalfTypedStaysUnderTheOneOpened', 0, async () => harnessCase('OpenedHarness/aPageHalfTypedStaysUnderTheOneOpened', () => {
      const typed = [CLIPBOARD_PAGE, PHRASES_PAGE, SCHEMES_PAGE].map((page: string) => takesPlace(page, true, true));
      const plain = [CLIPBOARD_PAGE, PHRASES_PAGE, SCHEMES_PAGE].map((page: string) => takesPlace(page, false, true));
      expect(`${typed} ${plain}`).assertEqual('false,false,false true,true,true');
    }));

    // @Uat("WD-49")
    it('aWordListOpenedGoesToWordFiles', 0, async () => harnessCase('OpenedHarness/aWordListOpenedGoesToWordFiles', () => {
      expect(pageOf('你的词.txt', '幽默\tyou mo\n')).assertEqual('pages/WordFiles');
      expect(pageOf('opened.scel', '')).assertEqual('pages/WordFiles');
    }));
  });
}
