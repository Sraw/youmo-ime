import { fileIo, fileUri } from '@kit.CoreFileKit';
import { HOME_PAGE, THEMES_PAGE } from './InputMethods';

export const VIEW_DATA = 'ohos.want.action.viewData';
// said, and no page opened
export const NOT_ONE = 'none';

export const SCHEMES_PAGE = 'pages/Schemes';

const PAGES: Record<string, string> = {
  'pack': HOME_PAGE,
  'backup': 'pages/Backup',
  'theme': THEMES_PAGE,
  'layout': 'pages/Layouts',
  'scheme': SCHEMES_PAGE,
  'dictionary': 'pages/WordFiles'
};

/** The page a file opened from another app is asked about on, by what openedFile says it is. */
export function pageFor(kind: string): string {
  return PAGES[kind] ?? NOT_ONE;
}

/** The path [uri] opens at: decoded, in this app's own view of the disk. */
export function pathOf(uri: string): string {
  return new fileUri.FileUri(uri).path;
}

/** Whether [path] goes through a link, under the directories the system makes: it could lead to this app's own files. */
export function linked(path: string): boolean {
  const parts = path.split('/').filter((p: string) => p.length > 0);
  return parts.some((_p: string, i: number) => {
    try {
      return i >= 3 && fileIo.lstatSync(`/${parts.slice(0, i + 1).join('/')}`).isSymbolicLink();
    } catch (e) {
      return false;
    }
  });
}

// where the system resolves another app's shared file (its own directories, by its bundle's name)
const APP_DATA = '/storage/Users/currentUser/appdata/';

/** Whether [path] is the user's storage or a file another app shares, not one of [bundle]'s, this app's: any other path
 *  only this app could have named. One with a step up in it is no one's. */
export function fromOutside(path: string, bundle: string): boolean {
  if (path.split('/').includes('..')) {
    return false;
  }
  const parts = path.split('/').filter((p: string) => p.length > 0 && p !== '.');
  const plain = `/${parts.join('/')}`;
  return (plain.startsWith('/storage/') && !(plain.startsWith(APP_DATA) && parts.includes(bundle))) ||
    /^\/data\/storage\/el\d\/share\//.test(plain);
}

/** Whether [path] is in the App Group, whose directory is [group] ('' without one): the system names that by a uuid of
 *  its own, not by the group's id. */
export function inGroup(path: string, group: string): boolean {
  const id = group.split('/').filter((p: string) => p.length > 0).pop();
  return id !== undefined && path.split('/').includes(id);
}

/** The file a start asks to open: none for any other start, or for a file of this app's own. */
export function openedUri(action: string | undefined, uri: string | undefined, bundle: string,
  resolve: (uri: string) => string, throughLink: (path: string) => boolean): string | undefined {
  if (action !== VIEW_DATA || uri === undefined || !uri.startsWith('file://')) {
    return undefined;
  }
  try {
    const path = resolve(uri);
    return fromOutside(path, bundle) && !throughLink(path) ? uri : undefined;
  } catch (e) {
    return undefined;
  }
}

/** A file opened from another app, held until the page that asks about it takes it; the last one opened is the one asked
 *  about. */
export class OpenedFiles {
  private static page: string = '';
  private static uri: string = '';
  // the home page is brought up, not made again
  static home: () => void = () => {};

  static give(page: string, uri: string): void {
    OpenedFiles.page = page;
    OpenedFiles.uri = uri;
  }

  static waits(page: string): boolean {
    return OpenedFiles.page === page && page.length > 0;
  }

  static take(page: string): string | undefined {
    if (!OpenedFiles.waits(page)) {
      return undefined;
    }
    OpenedFiles.page = '';
    return OpenedFiles.uri;
  }
}

export function nameOf(uri: string): string {
  return new fileUri.FileUri(uri).name;
}
