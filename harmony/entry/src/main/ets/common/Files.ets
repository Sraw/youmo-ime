// What a file that does not open says, and an export written whole or said not to be.
import { BusinessError } from '@kit.BasicServicesKit';
import { fileIo } from '@kit.CoreFileKit';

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

/** Of an export not all of which was taken. */
export const SHORT = '没写全，清出一些空间再试';
// fsync's "invalid argument", "function not implemented" and "unknown error" (ENOTSUP has no code of its own): a
// provider without it (a cloud drive) has the copy all the same; a full or failing disk does not
export function noSync(code: number): boolean {
  return [13900020, 13900031, 13900042].includes(code);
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
  sync: () => void;
  size: () => number;
  empty: () => void;
  close: () => void;
}

/** [fill] writes all [size] bytes of the export; else it throws, the file left empty rather than looking good. */
export async function filled(out: OutFile, size: number, fill: () => Promise<void>): Promise<void> {
  try {
    try {
      await fill();
      out.sync();
      if (out.size() !== size) {
        throw new Error(SHORT);
      }
    } catch (e) {
      try {
        out.empty();
      } catch (_) {
        // said to have failed all the same
      }
      throw NO_SPACE.includes(Number((e as BusinessError).code)) ? new Error(SHORT) : e as Error;
    }
  } finally {
    out.close();
  }
}

function outOf(fd: number, close: () => void): OutFile {
  return {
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
    close: close
  };
}

/** [bytes] into the file the user picked. */
export async function saveBytes(uri: string, bytes: Uint8Array): Promise<void> {
  const to = fileIo.openSync(uri, fileIo.OpenMode.READ_WRITE | fileIo.OpenMode.TRUNC);
  await filled(outOf(to.fd, () => fileIo.closeSync(to)), bytes.length, async () =>
    writeWhole((part: ArrayBuffer) => fileIo.writeSync(to.fd, part), bytes));
}

/** The file [from] into the one the user picked. */
export async function saveCopy(from: string, uri: string): Promise<void> {
  const size = fileIo.statSync(from).size;
  const to = fileIo.openSync(uri, fileIo.OpenMode.READ_WRITE | fileIo.OpenMode.TRUNC);
  await filled(outOf(to.fd, () => fileIo.closeSync(to)), size, () => fileIo.copyFile(from, to.fd));
}
