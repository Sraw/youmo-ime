import { hapTasks, OhosHapContext, OhosPluginId } from '@ohos/hvigor-ohos-plugin';
import { getNode, HvigorNode } from '@ohos/hvigor';

// YOUMO_OHOS_UAT=1 (build-hap.sh's UAT=1): uat.py's build, whose data a command from outside clears; never a release
const uat = process.env.YOUMO_OHOS_UAT === '1';
if (uat && process.argv.includes('buildMode=release')) {
  throw new Error('YOUMO_OHOS_UAT is a test build\'s: not in a release (unset it)');
}

const node: HvigorNode = getNode(__filename);
node.afterNodeEvaluate((n: HvigorNode) => {
  const hap = n.getContext(OhosPluginId.OHOS_HAP_PLUGIN) as OhosHapContext;
  const profile = hap.getBuildProfileOpt();
  profile.buildOption.arkOptions.buildProfileFields.UAT = uat;
  hap.setBuildProfileOpt(profile);
});

export default {
    system: hapTasks,  /* Built-in plugin of Hvigor. It cannot be modified. */
    plugins:[]         /* Custom plugin to extend the functionality of Hvigor. */
}
