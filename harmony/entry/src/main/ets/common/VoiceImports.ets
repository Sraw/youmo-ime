// The app's side of the voice pack: one import at a time in the process, as the text pack's (PackImports).
import { hilog } from '@kit.PerformanceAnalysisKit';

const PROGRESS_MS = 200;

// libyoumo_ohos's VoiceImportDone and VoiceImport, apart so this file loads where the library does not (unit tests)
export interface VoiceDone {
  outcome: string;
  engine: string;
  version: number;
  replaced: string;
  said: string;
}

export interface VoiceRun {
  run(fd: number, offset: number, length: number, root: string, free: number): Promise<VoiceDone>;
  progress(): number;
  cancel(): void;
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
export class VoiceImports {
  @Trace running: boolean = false;
  @Trace progress: number = 0;
  @Trace said: string = '';
  // imports and deletions done: the row is read again
  @Trace packs: number = 0;
  private now: VoiceRun | undefined = undefined;

  private static closed(close: () => void): void {
    try {
      close();
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'voice import: %{public}s', (e as Error).message);
    }
  }

  // [file] is closed as soon as the import has its own descriptor; false while another runs
  async start(run: VoiceRun, file: number, close: () => void, root: string, free: number): Promise<boolean> {
    if (this.running) {
      VoiceImports.closed(close);
      return false;
    }
    this.running = true;
    this.progress = 0;
    this.said = '';
    this.now = run;
    const timer = setInterval(() => {
      this.progress = run.progress();
    }, PROGRESS_MS);
    try {
      let importing: Promise<VoiceDone>;
      try {
        importing = run.run(file, 0, -1, root, free);
      } finally {
        VoiceImports.closed(close);
      }
      const done = await importing;
      if (done.outcome === 'imported') {
        this.packs++;
      }
      this.said = voiceDoneSaid(done);
    } catch (e) {
      this.said = `导入失败：${(e as Error).message}`;
    } finally {
      clearInterval(timer);
      this.now = undefined;
      this.running = false;
    }
    return true;
  }

  cancel(): void {
    this.now?.cancel();
  }

  // false while an import runs, which would put a pack there again
  delete(remove: () => void): boolean {
    if (this.running) {
      return false;
    }
    remove();
    this.packs++;
    this.said = '已删除语音包';
    return true;
  }
}

export const VOICE_IMPORTS: VoiceImports = new VoiceImports();
