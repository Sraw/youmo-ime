import { appTasks, OhosAppContext, OhosPluginId } from '@ohos/hvigor-ohos-plugin';
import { getNode, HvigorNode } from '@ohos/hvigor';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';

// The signing material lives outside the repository (it names this machine's key files and holds their passwords):
// YOUMO_OHOS_SIGNING, else ~/.ohos/config/youmo-signing.json, as `{ "type": "HarmonyOS", "material": { ... } }` (the
// `signingConfigs[0]` DevEco's automatic signing writes, less its name). Absent: an unsigned HAP, as before.
function localSigning(): object | undefined {
  const file = process.env.YOUMO_OHOS_SIGNING ?? path.join(os.homedir(), '.ohos', 'config', 'youmo-signing.json');
  if (!fs.existsSync(file)) {
    return undefined;
  }
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (e) {
    // JSON.parse's message quotes the text, which holds the passwords
    throw new Error(`${file} is not valid JSON`);
  }
}

const signing = localSigning();

// the test library (tools/replay.sh's, ffi-ohos's replay feature) never in the app: a HAP takes it only while
// YOUMO_OHOS_FEATURES names replay, and a release never. The app's library carries ohos.rs's NO_REPLAY text.
function refuseTestLibrary(release: boolean): void {
  const so = path.join(__dirname, 'entry', 'libs', 'arm64-v8a', 'libyoumo_ohos.so');
  if (!fs.existsSync(so) || fs.readFileSync(so).includes('replay needs the replay feature')) {
    return;
  }
  if (release || !(process.env.YOUMO_OHOS_FEATURES ?? '').split(',').includes('replay')) {
    throw new Error(`${so} is the replay test library: build the app's (tools/build-so.sh, YOUMO_OHOS_FEATURES unset)`);
  }
}

// the build mode as hvigor has it: argv is the daemon's under DevEco, and assembleApp is a release without buildMode given
getNode(__filename).afterNodeEvaluate((n: HvigorNode) => {
  const mode = (n.getContext(OhosPluginId.OHOS_APP_PLUGIN) as OhosAppContext).getBuildMode();
  if (!mode) {
    throw new Error('hvigor gave no build mode: the test library guard needs it');
  }
  refuseTestLibrary(mode === 'release');
});

export default {
  system: appTasks,  /* Built-in plugin of Hvigor. It cannot be modified. */
  plugins: [],       /* Custom plugin to extend the functionality of Hvigor. */
  config: {
    ohos: {
      overrides: signing === undefined ? {} : { signingConfig: signing }
    }
  }
}
