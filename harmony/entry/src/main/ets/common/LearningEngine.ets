// The app's use of the learning, in a taskpool's task.
import { fileIo as fs } from '@kit.CoreFileKit';
import { backUpAddresses, Engine, LentFile, Opener } from 'libyoumo_ohos.so';

// an engine of the app's own on the learning, the keyboard's having let go of it
export interface LearningEngine {
  fd: number;
  offset: number;
  length: number;
  lent: LentFile[];
  dir: string;
  offsetMs: number;
  // the address book's directory, the keyboard's and the 网址和邮箱 page's
  addresses: string;
}

// undefined: no engine opens. Another on the learning throws: it would be missing from the backup
export function onLearning<T>(e: LearningEngine, use: (engine: Engine) => T): T | undefined {
  // in the task, before the engine opens (it merges a restore left waiting as it opens): a worker may load the .so anew
  backUpAddresses(e.dir, e.addresses);
  const engine = new Opener().within(e.fd, e.offset, e.length, e.lent, e.dir, e.offsetMs);
  if (engine === null) {
    return undefined;
  }
  try {
    if (!engine.keeps()) {
      throw new Error('KeyboardBusy');
    }
    return use(engine);
  } finally {
    engine.close(10000);
  }
}

export function learningCopy(e: LearningEngine, temp: string): Uint8Array | undefined {
  try {
    return onLearning<Uint8Array>(e, (engine: Engine) => {
      engine.exportWords(temp);
      const f = fs.openSync(temp, fs.OpenMode.READ_ONLY);
      try {
        const bytes = new ArrayBuffer(fs.statSync(f.fd).size);
        if (fs.readSync(f.fd, bytes) !== bytes.byteLength) {
          throw new Error('Io');
        }
        return new Uint8Array(bytes);
      } finally {
        fs.closeSync(f);
      }
    });
  } finally {
    if (fs.accessSync(temp)) {
      fs.unlinkSync(temp);
    }
  }
}
