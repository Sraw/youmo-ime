import { hapTasks, OhosHapContext, OhosPluginId } from '@ohos/hvigor-ohos-plugin';
import { getNode, HvigorNode } from '@ohos/hvigor';
import * as fs from 'fs';
import * as path from 'path';
import { execFileSync } from 'child_process';

// YOUMO_OHOS_UAT=1 (build-hap.sh's UAT=1): uat.py's build, whose data a command from outside clears; never a release
const uat = process.env.YOUMO_OHOS_UAT === '1';

// 关于's: the commit, not the clock, as Android's BuildConfig, so an unchanged tree builds the same; and the data releases
// the Android build pins (EngineDataPlugin), the ones the text pack is made of
const repo = path.join(__dirname, '..', '..');
function git(...args: string[]): string {
  try {
    return execFileSync('git', args, { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch (e) {
    return '';
  }
}
const pins = fs.readFileSync(path.join(repo, 'build-logic', 'convention', 'src', 'main', 'kotlin', 'EngineDataPlugin.kt'), 'utf8');
const releases = ['LM_RELEASE', 'WORDS_RELEASE', 'MODELS_RELEASE', 'ENGLISH_RELEASE'].map((name) => {
  const tag = pins.match(new RegExp(`const val ${name} = "([^"]+)"`))?.[1];
  if (!tag) {
    throw new Error(`EngineDataPlugin.kt has no ${name}`);
  }
  return tag;
});

const node: HvigorNode = getNode(__filename);
node.afterNodeEvaluate((n: HvigorNode) => {
  const hap = n.getContext(OhosPluginId.OHOS_HAP_PLUGIN) as OhosHapContext;
  // hvigor's own answer: argv is the daemon's under DevEco, and assembleApp is a release without buildMode given
  const mode = hap.getBuildMode();
  if (!mode) {
    throw new Error('hvigor gave no build mode: READ_PASTEBOARD and the UAT guard need it');
  }
  const release = mode === 'release';
  // READ_PASTEBOARD is restricted: a HAP declaring it installs only under a profile that allows it (AGC's, its ACL), else
  // 9568289. A release has one; a debug build declares it only when told it is signed so (build-hap.sh's PASTEBOARD=1):
  // without it the keyboard reads the pasteboard by the system's paste button alone, as before
  const pasteboard = release || process.env.YOUMO_OHOS_PASTEBOARD === '1';
  if (uat && release) {
    throw new Error('YOUMO_OHOS_UAT is a test build\'s: not in a release (unset it)');
  }
  const profile = hap.getBuildProfileOpt();
  profile.buildOption.arkOptions.buildProfileFields.UAT = uat;
  profile.buildOption.arkOptions.buildProfileFields.GIT_HASH = git('rev-parse', 'HEAD') || 'N/A';
  profile.buildOption.arkOptions.buildProfileFields.COMMIT_TIME = (Number(git('log', '-1', '--format=%ct')) || Math.floor(Date.now() / 1000)) * 1000;
  profile.buildOption.arkOptions.buildProfileFields.DATA_RELEASES = releases.join(', ');
  // whose age the home page goes by, as Android's: the models and the English list are not made anew each month
  profile.buildOption.arkOptions.buildProfileFields.WORDS_RELEASES = releases.slice(0, 2).join(', ');
  if (!pasteboard) {
    const module = hap.getModuleJsonOpt();
    module.module.requestPermissions = (module.module.requestPermissions ?? [])
      .filter((p) => p.name !== 'ohos.permission.READ_PASTEBOARD');
    hap.setModuleJsonOpt(module);
  }
  if (uat) {
    // uat.py's pages (UatReset.uatPage) are this build's alone: the release's list has them not, nor their code,
    // which only a listed page brings in. Its list is the app's and those pages, made here so the two never drift apart.
    // not under build/: hvigor's first build of a fresh checkout cleans that after this and before it checks the
    // resource directories ("Invalid Targets resource")
    const res = path.join(__dirname, '.uat-resources');
    const pages = JSON.parse(fs.readFileSync(path.join(__dirname, 'src', 'main', 'resources', 'base', 'profile', 'main_pages.json'), 'utf8'));
    pages.src.push('pages/UatWeb', 'pages/UatFields');
    fs.mkdirSync(path.join(res, 'base', 'profile'), { recursive: true });
    fs.writeFileSync(path.join(res, 'base', 'profile', 'uat_pages.json'), JSON.stringify(pages));
    for (const target of (profile.targets ?? []).filter((t) => t.name === 'default')) {
      target.resource = { directories: ['./src/main/resources', './.uat-resources'] };
    }
    const module = hap.getModuleJsonOpt();
    module.module.pages = '$profile:uat_pages';
    hap.setModuleJsonOpt(module);
  }
  hap.setBuildProfileOpt(profile);
});

export default {
    system: hapTasks,  /* Built-in plugin of Hvigor. It cannot be modified. */
    plugins:[]         /* Custom plugin to extend the functionality of Hvigor. */
}
