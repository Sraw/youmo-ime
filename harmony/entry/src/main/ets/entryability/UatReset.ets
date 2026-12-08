// A way back to as installed but for the text pack, for uat.py (`aa start … --ps uat reset`) and in its build alone
// (UAT=1 tools/build-hap.sh): the system's clearing of the app's data leaves the data group.
import { common, Want } from '@kit.AbilityKit';
import BuildProfile from 'BuildProfile';
import { fileIo as fs } from '@kit.CoreFileKit';
import { learningFree } from 'libyoumo_ohos.so';
import { PACK_NAME } from '../common/Packs';
import { GROUP } from '../common/Settings';

const WAIT_MS = 5000;
const STEP_MS = 100;
// the typist's, beside the learning: deleted, an engine on the old one and another on the new would both have the directory
const LOCK_NAME = 'engine.lock';
// hdc's: the system fills the caller in, so another app cannot pass for it
const SHELL_UIDS = [0, 2000];

export function asksUatReset(want: Want): boolean {
  return BuildProfile.DEBUG && BuildProfile.UAT && want.parameters?.['uat'] === 'reset' &&
    SHELL_UIDS.includes(want.parameters['ohos.aafwk.param.callerUid'] as number);
}

export async function uatReset(context: common.Context): Promise<void> {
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
}
