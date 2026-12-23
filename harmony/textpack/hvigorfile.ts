import { hspTasks, OhosHspContext, OhosPluginId } from '@ohos/hvigor-ohos-plugin';
import { getNode, HvigorNode } from '@ohos/hvigor';
import * as fs from 'fs';
import * as path from 'path';

// a release without its pack would install and not type: tools/build-hap.sh puts it here from TEXT_PACK
const node: HvigorNode = getNode(__filename);
node.afterNodeEvaluate((n: HvigorNode) => {
  const mode = (n.getContext(OhosPluginId.OHOS_HSP_PLUGIN) as OhosHspContext).getBuildMode();
  const pack = path.join(__dirname, 'src', 'main', 'resources', 'rawfile', 'text.youmopack');
  if (mode === 'release' && !fs.existsSync(pack)) {
    throw new Error('no text pack in textpack/src/main/resources/rawfile: TEXT_PACK=<the release\'s> tools/build-hap.sh');
  }
});

export default {
    system: hspTasks,  /* Built-in plugin of Hvigor. It cannot be modified. */
    plugins:[]         /* Custom plugin to extend the functionality of Hvigor. */
}
