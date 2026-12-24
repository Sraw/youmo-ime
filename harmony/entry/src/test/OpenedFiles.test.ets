import { describe, expect, it } from '@ohos/hypium';
import { HOME_PAGE, THEMES_PAGE } from '../main/ets/common/InputMethods';
import { fromOutside, inGroup, NOT_ONE, OpenedFiles, openedUri, pageFor, VIEW_DATA } from '../main/ets/common/OpenedFiles';

const APP = 'io.github.sraw.youmo';
const FILE = 'file://docs/storage/Users/currentUser/Download/a.theme';

export default function openedFilesTest() {
  describe('OpenedFiles', () => {
    it('onlyAFileToViewIsOpened', 0, () => {
      const none = (_path: string): boolean => false;
      const at = (_uri: string): string => '/storage/Users/currentUser/Download/a.theme';
      expect(openedUri(VIEW_DATA, FILE, APP, at, none)).assertEqual(FILE);
      expect(openedUri('action.system.home', FILE, APP, at, none)).assertUndefined();
      expect(openedUri(undefined, FILE, APP, at, none)).assertUndefined();
      expect(openedUri(VIEW_DATA, undefined, APP, at, none)).assertUndefined();
      expect(openedUri(VIEW_DATA, 'https://example.com/a.theme', APP, at, none)).assertUndefined();
      expect(openedUri(VIEW_DATA, FILE, APP, (_uri: string): string => {
        throw new Error('no path');
      }, none)).assertUndefined();
      expect(openedUri(VIEW_DATA, FILE, APP, (_uri: string) => '/data/storage/el2/base/files/a.theme', none)).assertUndefined();
      // a link, whatever it leads to
      expect(openedUri(VIEW_DATA, FILE, APP, at, (_path: string) => true)).assertUndefined();
    });

    // another app could name the keyboard's own files, which it cannot read itself
    it('aFileOfTheAppsOwnIsNot', 0, () => {
      expect(['/storage/Users/currentUser/Download/a.theme', '/storage/External/1234/a..b/a.theme', '/storage//Users/x/./a.theme',
        '/storage/Users/currentUser/appdata/el2/base/com.other.app/files/a.theme',
        `/storage/Users/currentUser/Download/${APP}/a.theme`, '/data/storage/el2/share/r/com.other.app/data/storage/el2/base/a.theme']
        .map((p: string) => fromOutside(p, APP)).join()).assertEqual('true,true,true,true,true,true');
      expect(['/data/storage/el2/base/files/a.theme', '/data/storage/el2/group/123/a.theme', '//data/storage/el2/base/a.theme',
        '/storage/../data/storage/el2/base/a.theme', '/data/storage/el2/share/../base/a.theme',
        `/storage/Users/currentUser/appdata/el2/base/${APP}/files/a.theme`, `/storage/Users/currentUser/./appdata//el2/base/${APP}/a`,
        '/storage', '', 'a.theme'].filter((p: string) => fromOutside(p, APP)).join()).assertEqual('');
    });

    // as the system names it on a phone, and none where the app has no group
    it('aFileOfTheAppGroupsIsKnownByItsDirectory', 0, () => {
      const uuid = '49c016e6-065a-abd1-5867-b1f91114f840';
      const path = `/storage/Users/currentUser/appdata/el2/group/${uuid}/settings`;
      expect(inGroup(path, `/data/storage/el2/group/${uuid}`)).assertTrue();
      expect(inGroup(path, `/data/storage/el2/group/${uuid}/`)).assertTrue();
      expect(inGroup(path, '/data/storage/el2/group/another')).assertFalse();
      expect(inGroup(path, '')).assertFalse();
    });

    it('eachKindHasThePageThatAsksAboutIt', 0, () => {
      const pages = ['pack', 'backup', 'theme', 'layout', 'scheme', 'dictionary', ''].map((k: string) => pageFor(k));
      expect(pages.join()).assertEqual(
        [HOME_PAGE, 'pages/Backup', THEMES_PAGE, 'pages/Layouts', 'pages/Schemes', 'pages/WordFiles', NOT_ONE].join());
    });

    it('thePageTakesItOnceAndOnlyTheLast', 0, () => {
      OpenedFiles.give(THEMES_PAGE, 'file://a');
      OpenedFiles.give('pages/Layouts', 'file://b');
      expect(OpenedFiles.take(THEMES_PAGE)).assertUndefined();
      expect(OpenedFiles.waits('pages/Layouts')).assertTrue();
      expect(OpenedFiles.take('pages/Layouts')).assertEqual('file://b');
      expect(OpenedFiles.take('pages/Layouts')).assertUndefined();
    });
  });
}
