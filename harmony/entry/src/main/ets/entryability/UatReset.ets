// For uat.py and in its build alone (UAT=1 tools/build-hap.sh): a way back to as installed but for the text pack
// (`aa start … --ps uat reset`: the system's clearing of the app's data leaves the data group), and a setting no page
// writes (`--ps uat set --ps key … --ps value …`, the value as encodeURIComponent has it).
import { common, Want } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import BuildProfile from 'BuildProfile';
import { fileIo as fs } from '@kit.CoreFileKit';
import { window } from '@kit.ArkUI';
import { learningFree } from 'libyoumo_ohos.so';
import { PACK_NAME } from '../common/Packs';
import { GROUP, IME_FILE, SettingsStore, Writer, WRITTEN } from '../common/Settings';

const WAIT_MS = 5000;
const STEP_MS = 100;
// the typist's, beside the learning: deleted, an engine on the old one and another on the new would both have the directory
const LOCK_NAME = 'engine.lock';
// hdc's: the system fills the caller in, so another app cannot pass for it
const SHELL_UIDS = [0, 2000];

function asks(want: Want, what: string): boolean {
  return BuildProfile.DEBUG && BuildProfile.UAT && want.parameters?.['uat'] === what &&
    SHELL_UIDS.includes(want.parameters['ohos.aafwk.param.callerUid'] as number);
}

export function asksUat(want: Want): boolean {
  return asks(want, 'reset') || asks(want, 'set');
}

/** What it did, for the log. */
export async function uatDo(context: common.Context, want: Want): Promise<string> {
  if (want.parameters?.['uat'] === 'reset') {
    await uatReset(context);
    return 'reset';
  }
  const store = SettingsStore.of(context, Writer.APP);
  await store.migrate();
  await store.put(want.parameters?.['key'] as string, decodeURIComponent(want.parameters?.['value'] as string));
  return 'set';
}

/** The app's window turned (`--ps uat landscape`, `portrait`), the screen with it: the emulator's own turn does not reach it. */
export function uatTurn(want: Want, stage: window.WindowStage | undefined): void {
  const landscape = asks(want, 'landscape');
  if (landscape || asks(want, 'portrait')) {
    stage?.getMainWindowSync().setPreferredOrientation(landscape ? window.Orientation.LANDSCAPE : window.Orientation.PORTRAIT);
  }
}

async function uatReset(context: common.Context): Promise<void> {
  const dir = await context.getGroupDir(GROUP).catch((e: Error): string => {
    throw new Error(`no data group: ${e.message}`);
  });
  if (dir.length === 0) {
    throw new Error('no data group');
  }
  // an engine on the learning would write there again
  for (let waited = 0; !learningFree(`${dir}/engine`); waited += STEP_MS) {
    if (waited >= WAIT_MS) {
      throw new Error('an engine is on the learning');
    }
    await new Promise<void>((done: () => void) => {
      setTimeout(done, STEP_MS);
    });
  }
  for (const name of fs.listFileSync(dir)) {
    if (name !== PACK_NAME && name !== LOCK_NAME) {
      const path = `${dir}/${name}`;
      if (fs.statSync(path).isDirectory()) {
        fs.rmdirSync(path);
      } else {
        fs.unlinkSync(path);
      }
    }
  }
  // the keyboard's note that it once read its file is in its own sandbox, which nothing here clears: without this the
  // file would pass for one that did not load, and the app's requests wait for the third field
  const ime = preferences.getPreferencesSync(context, { name: IME_FILE, dataGroupId: GROUP });
  ime.putSync(WRITTEN, true);
  await ime.flush();
}
