import { abilityDelegatorRegistry } from '@kit.TestKit';
import { fileIo, fileUri } from '@kit.CoreFileKit';
import { describe, expect, it } from '@ohos/hypium';
import { CLIPBOARD_PAGE, PHRASES_PAGE, THEMES_PAGE } from '../../../main/ets/common/InputMethods';
import { NOT_ONE, openedUri, pageFor, pathOf, linked, SCHEMES_PAGE, VIEW_DATA } from '../../../main/ets/common/OpenedFiles';
import { kindOf } from '../../../main/ets/common/OpenedKind';
import { takesPlace } from '../../../main/ets/common/QuickPhrases';
import { afterCase, harnessCase } from './Strict';

// the page a file of [name] and [text] is asked about on
function pageOf(name: string, text: string): string {
  const path = `${abilityDelegatorRegistry.getAbilityDelegator().getAppContext().getApplicationContext().filesDir}/${name}`;
  const file = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.READ_WRITE);
  afterCase(() => fileIo.unlinkSync(path));
  fileIo.writeSync(file.fd, text);
  fileIo.closeSync(file);
  return pageFor(kindOf(fileUri.getUriFromPath(path)));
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
