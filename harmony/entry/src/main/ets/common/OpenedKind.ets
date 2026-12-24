import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { openedFile, openedFileHead } from 'libyoumo_ohos.so';
import { readHead } from './Files';
import { nameOf } from './OpenedFiles';

/** What the file at [uri] is, by the shared rule: its first bytes, then its name. */
export function kindOf(uri: string): string {
  let head = new Uint8Array(0);
  let name = '';
  try {
    name = nameOf(uri);
    const file = fileIo.openSync(uri, fileIo.OpenMode.READ_ONLY);
    try {
      head = readHead(file.fd, openedFileHead());
    } finally {
      fileIo.closeSync(file);
    }
  } catch (e) {
    // by its name, its import then says why it does not open
    hilog.warn(0x5970, 'youmo', 'opened: %{public}s', (e as Error).message);
  }
  return openedFile(head, name);
}
