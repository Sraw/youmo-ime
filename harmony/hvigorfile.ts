import { appTasks } from '@ohos/hvigor-ohos-plugin';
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

export default {
  system: appTasks,  /* Built-in plugin of Hvigor. It cannot be modified. */
  plugins: [],       /* Custom plugin to extend the functionality of Hvigor. */
  config: {
    ohos: {
      overrides: signing === undefined ? {} : { signingConfig: signing }
    }
  }
}
