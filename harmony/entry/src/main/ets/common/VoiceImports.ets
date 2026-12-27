// The app's side of the voice pack: its import (OneImport), and what is said of it.
import { ImportEnd, ImportRun, OneImport } from './OneImport';

// libyoumo_ohos's VoiceImportDone and VoiceImport, apart so this file loads where the library does not (unit tests)
export interface VoiceDone {
  outcome: string;
  engine: string;
  version: number;
  said: string;
}

export interface VoiceRun extends ImportRun {
  run(fd: number, offset: number, length: number, root: string, free: number): Promise<VoiceDone>;
}

export function voiceName(engine: string): string {
  return engine === 'fun' ? '增强语音包' : '基础语音包';
}

// what the row says once an import ends
export function voiceDoneSaid(done: VoiceDone): string {
  switch (done.outcome) {
    case 'imported':
      return `已导入${voiceName(done.engine)} v${done.version}`;
    case 'already':
      return `${voiceName(done.engine)} v${done.version} 已经导入过了`;
    case 'cancelled':
      return '已取消，原来的语音包没动';
    default:
      return `导入失败：${done.said}`;
  }
}

@ObservedV2
export class VoiceImports extends OneImport {
  start(run: VoiceRun, file: number, close: () => void, root: string, free: number): Promise<boolean> {
    return this.only(run, close, async (): Promise<ImportEnd> => {
      const done = await run.run(file, 0, -1, root, free);
      return { said: voiceDoneSaid(done), imported: done.outcome === 'imported' };
    });
  }

  delete(remove: () => void): boolean {
    return this.deleted(remove, '已删除语音包');
  }
}

export const VOICE_IMPORTS: VoiceImports = new VoiceImports();
