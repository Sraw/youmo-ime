// What a file that does not open says, and an export written whole or said not to be.
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo, fileUri, statfs } from '@kit.CoreFileKit';
import { util } from '@kit.ArkTS';

// @kit.CoreFileKit's "no such file or directory"
export const NO_FILE = 13900002;
// "no space left on device" and "quota exceeded"
const NO_SPACE: number[] = [13900025, 13900041];

// whether the directory [probe] makes a file in (throwing where it takes none) is open: an encrypted one without its
// key, before the first unlock, has none of its names ("no such file") and takes no new one
export function unlocked(probe: () => void): boolean {
  try {
    probe();
    return true;
  } catch (e) {
    return NO_SPACE.includes(Number((e as BusinessError).code));
  }
}

// whether [e], of a file in the directory of [probe], says there is none, rather than that none can be seen yet
export function noFile(e: Error, probe: () => void): boolean {
  return Number((e as BusinessError).code) === NO_FILE && unlocked(probe);
}

const PART = 256 * 1024;

// the whole of the file [fd] from where it is, read till its end: a provider's descriptor may give less at a time than
// asked, and a file changing has another size than stat said. Undefined past [most] bytes
export function readWhole(fd: number, most: number): Uint8Array | undefined {
  const parts: Uint8Array[] = [];
  let n = 0;
  for (;;) {
    const part = new ArrayBuffer(PART);
    const read = fileIo.readSync(fd, part);
    if (read <= 0) {
      break;
    }
    n += read;
    if (n > most) {
      return undefined;
    }
    parts.push(new Uint8Array(part, 0, read));
  }
  const whole = new Uint8Array(n);
  let at = 0;
  parts.forEach((p: Uint8Array) => {
    whole.set(p, at);
    at += p.length;
  });
  return whole;
}

/** The first [most] bytes of the file [fd], all of a shorter one's. */
export function readHead(fd: number, most: number): Uint8Array {
  const bytes = new Uint8Array(most);
  let n = 0;
  while (n < most) {
    const part = new ArrayBuffer(most - n);
    const read = fileIo.readSync(fd, part);
    if (read <= 0) {
      break;
    }
    bytes.set(new Uint8Array(part, 0, read), n);
    n += read;
  }
  return bytes.slice(0, n);
}

/** Of an export there is no room for, nothing touched yet. */
export const NO_ROOM = '剩余空间不够，没有写，原来的文件没动';
/** Of one not all of which was taken. */
export const SHORT = '没写全，清出一些空间再试';
/** Of one whose file tells another size: a cloud drive may tell it late. */
export const UNSURE = '可能没写全，打开看一下，不对就再导出一次';
/** After why it failed: what the user overwrote was emptied for it. */
export const OLD_GONE = '；原来的文件已经被覆盖';
// fsync's "invalid argument", "function not implemented" and "unknown error" (ENOTSUP has no code of its own): a
// provider without it (a cloud drive) has the copy all the same; a full or failing disk does not
export function noSync(code: number): boolean {
  return [13900020, 13900031, 13900042].includes(code);
}

// encodeInto answers undefined, not no bytes, to an empty text: the last phrase deleted could not be saved
export function utf8(text: string): Uint8Array {
  return text.length === 0 ? new Uint8Array(0) : new util.TextEncoder().encodeInto(text);
}

// all of [bytes], however little [write] takes at a time
export function writeWhole(write: (part: ArrayBuffer) => number, bytes: Uint8Array): void {
  let at = 0;
  while (at < bytes.length) {
    // the bytes alone: the view's buffer may be larger
    const from = bytes.byteOffset + at;
    const n = write(bytes.buffer.slice(from, from + Math.min(PART, bytes.length - at)) as ArrayBuffer);
    if (n <= 0) {
      throw new Error(SHORT);
    }
    at += n;
  }
}

/** The file an export goes into, open. */
export interface OutFile {
  /** What its disk has left, -1 where that cannot be told. */
  free: () => number;
  empty: () => void;
  sync: () => void;
  size: () => number;
  close: () => void;
}

/** [fill] writes all [size] bytes of the export; else it throws, saying whether what was there before is gone. */
export async function filled(out: OutFile, size: number, fill: () => Promise<void>): Promise<void> {
  try {
    const old = out.size();
    const free = out.free();
    if (free >= 0 && size > free + old) {
      throw new Error(NO_ROOM);
    }
    out.empty();
    try {
      await fill();
      out.sync();
    } catch (e) {
      try {
        // half of it would look good and not be restored
        out.empty();
      } catch (_) {
        // said to have failed all the same
      }
      const why = NO_SPACE.includes(Number((e as BusinessError).code)) ? SHORT : (e as Error).message;
      throw new Error(why + (old > 0 ? OLD_GONE : ''));
    }
    if (out.size() !== size) {
      throw new Error(UNSURE);
    }
  } finally {
    out.close();
  }
}

function outOf(uri: string, file: fileIo.File): OutFile {
  const fd = file.fd;
  return {
    free: () => {
      try {
        return statfs.getFreeSizeSync(new fileUri.FileUri(uri).path);
      } catch (e) {
        // a cloud drive's has no path of its own
        return -1;
      }
    },
    sync: () => {
      try {
        fileIo.fsyncSync(fd);
      } catch (e) {
        if (!noSync(Number((e as BusinessError).code))) {
          throw e as Error;
        }
      }
    },
    size: () => fileIo.statSync(fd).size,
    empty: () => fileIo.truncateSync(fd, 0),
    close: () => fileIo.closeSync(file)
  };
}

/** [bytes] into the file the user picked. */
export async function saveBytes(uri: string, bytes: Uint8Array): Promise<void> {
  const to = fileIo.openSync(uri, fileIo.OpenMode.READ_WRITE);
  await filled(outOf(uri, to), bytes.length, async () =>
    writeWhole((part: ArrayBuffer) => fileIo.writeSync(to.fd, part), bytes));
}

/** The file [from] into the one the user picked. */
export async function saveCopy(from: string, uri: string): Promise<void> {
  const size = fileIo.statSync(from).size;
  const to = fileIo.openSync(uri, fileIo.OpenMode.READ_WRITE);
  await filled(outOf(uri, to), size, () => fileIo.copyFile(from, to.fd));
}
