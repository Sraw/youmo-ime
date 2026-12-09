import { common } from '@kit.AbilityKit';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BUILT_IN_DIR } from './DrawnTheme';
import { SettingsStore } from './Settings';
import { BUILT_IN } from './ThemeCards';
import { ThemeTasks } from './ThemeImports';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// what the packs unpacked were
const BUILT_IN_STAMP = 'builtin-themes.txt';

// Android's built-in packs, as files so their pictures and fonts are read as an imported one's; true once done anew
export async function unpackBuiltIns(context: common.Context, store: SettingsStore): Promise<boolean> {
  const resources = context.resourceManager;
  const files = BUILT_IN.map((id: string) => resources.getRawFileContentSync(`themes/builtin_theme_${id.replace('-', '_')}.theme`));
  const digest = files.map((f: Uint8Array) => `${f.length}:${f.slice(-64).join('')}`).join('\n');
  try {
    if (store.dataFiles.read(BUILT_IN_STAMP) === digest) {
      return false;
    }
  } catch (e) {
    hilog.info(DOMAIN, TAG, 'built-in themes not unpacked yet');
  }
  const cache = context.cacheDir;
  const paths = files.map((f: Uint8Array, i: number) => {
    const path = `${cache}/builtin-${i}.theme`;
    const out = fileIo.openSync(path, fileIo.OpenMode.CREATE | fileIo.OpenMode.TRUNC | fileIo.OpenMode.WRITE_ONLY);
    try {
      fileIo.writeSync(out.fd, f.slice().buffer);
    } finally {
      fileIo.closeSync(out);
    }
    return path;
  });
  try {
    await ThemeTasks.builtIns(paths, BUILT_IN, store.dataFiles.path(BUILT_IN_DIR));
    store.dataFiles.write(BUILT_IN_STAMP, digest);
    return true;
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'built-in themes: %{public}s', (e as Error).message);
    return false;
  } finally {
    paths.forEach((p: string) => fileIo.unlinkSync(p));
  }
}
