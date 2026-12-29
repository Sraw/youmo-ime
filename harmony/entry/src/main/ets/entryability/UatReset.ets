// For uat.py and in its build alone (UAT=1 tools/build-hap.sh): a way back to as installed but for the text pack
// (`aa start … --ps uat reset`: the system's clearing of the app's data leaves the data group), and a setting no page
// writes (`--ps uat set --ps key … --ps value …`, the value as encodeURIComponent has it; `--ps type bool|int`), and a
// theme the keyboard ended drawing twice in a row (`--ps uat theme-ended --ps theme user:<id>`), as a crafted font would end it.
// `voice-pack`: the voice pack hdc put in the app's files (voice.youmopack) imported into the data group; `voice-clip`: the
// recording there (clip.wav, 16 kHz mono) what the keyboard's microphone hears from then on, `voice-clip-off` no more.
import { common, ConfigurationConstant, Want } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import BuildProfile from 'BuildProfile';
import { fileIo as fs, statfs } from '@kit.CoreFileKit';
import { window } from '@kit.ArkUI';
import { introVersions, learningFree, themeShown, voiceImport } from 'libyoumo_ohos.so';
import { PACK_NAME } from '../common/Packs';
import { WORDS } from '../common/Words';
import { APP_FILE, IME_FILE, INTRO_SEEN, SettingsStore, Writer, WRITTEN } from '../common/Settings';
import { GROUP } from '../common/SettingsFiles';

const WAIT_MS = 5000;
const STEP_MS = 100;
// the typist's, beside the learning: deleted, an engine on the old one and another on the new would both have the directory
const LOCK_NAME = 'engine.lock';
// hdc's: the system fills the caller in, so another app cannot pass for it
const SHELL_UIDS = [0, 2000];
const VOICE_ASKS = ['voice-pack', 'voice-clip', 'voice-clip-off'];
// Voice.ets's UAT_CLIP
const UAT_CLIP = 'uat-voice.wav';

function asks(want: Want, what: string): boolean {
  return BuildProfile.DEBUG && BuildProfile.UAT && want.parameters?.['uat'] === what &&
    SHELL_UIDS.includes(want.parameters['ohos.aafwk.param.callerUid'] as number);
}

/** The page the app opens on: a web page's plain field (`--ps uat web`), as ArkWeb tells what the keyboard writes;
 *  `web-email`, `web-url`: its field of that HTML type, for what ArkWeb tells the keyboard of it; `fields`: UatFields. */
export function uatPage(want: Want, home: string): string {
  if (asks(want, 'fields')) {
    return 'pages/UatFields';
  }
  const kind = ['web', 'web-email', 'web-url'].find((w: string) => asks(want, w));
  if (kind === undefined) {
    return home;
  }
  AppStorage.setOrCreate(WEB_TYPE, kind === 'web' ? 'text' : kind.substring(4));
  return 'pages/UatWeb';
}

export const WEB_TYPE = 'uatWebType';

export function asksUat(want: Want): boolean {
  return VOICE_ASKS.concat(['reset', 'set', 'theme-ended']).some((what: string) => asks(want, what));
}

/** What it did, for the log. */
export async function uatDo(context: common.Context, want: Want): Promise<string> {
  if (want.parameters?.['uat'] === 'reset') {
    await uatReset(context);
    return 'reset';
  }
  const what = want.parameters?.['uat'] as string;
  if (VOICE_ASKS.includes(what)) {
    return uatVoice(context, what);
  }
  const store = SettingsStore.of(context, Writer.APP);
  await store.migrate();
  if (want.parameters?.['uat'] === 'theme-ended') {
    const home = store.dataFiles.path('.');
    const key = themeShown(home, { follow: false, normal: `${want.parameters?.['theme'] as string}#dark` }, false).key;
    // themeGuard's mark: drawing it now, and once before in a row
    const f = fs.openSync(`${home}/theme-drawing`, fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY | fs.OpenMode.TRUNC);
    try {
      fs.writeSync(f.fd, `P ${key}\n1 P ${key}`);
    } finally {
      fs.closeSync(f);
    }
    return `theme-ended ${key}`;
  }
  const text = decodeURIComponent(want.parameters?.['value'] as string);
  // a switch or a number is stored as one, as the settings page writes it
  const type = want.parameters?.['type'] as string | undefined;
  const value: boolean | number | string = type === 'bool' ? text === 'true' : type === 'int' ? Number.parseInt(text) : text;
  const key = want.parameters?.['key'] as string;
  // the words' lists are the keyboard's to write
  await (key === WORDS ? SettingsStore.of(context, Writer.KEYBOARD) : store).put(key, value);
  return 'set';
}

/** `--ps uat look --ps dark on|off|system --ps font <scale>`: the app's colours and text size as the system's would set
 *  them, for the screenshots of dark mode and large text (the system's own switches are pages of its settings app). */
export function uatLook(want: Want, context: common.UIAbilityContext): void {
  if (!asks(want, 'look')) {
    return;
  }
  const app = context.getApplicationContext();
  const dark = want.parameters?.['dark'] as string | undefined;
  if (dark !== undefined) {
    app.setColorMode(dark === 'on' ? ConfigurationConstant.ColorMode.COLOR_MODE_DARK :
      dark === 'off' ? ConfigurationConstant.ColorMode.COLOR_MODE_LIGHT : ConfigurationConstant.ColorMode.COLOR_MODE_NOT_SET);
  }
  const font = Number(want.parameters?.['font'] ?? NaN);
  if (!Number.isNaN(font)) {
    app.setFontSizeScale(font);
  }
}

/** The app's window turned (`--ps uat landscape`, `landscape-inverted`, `portrait`), the screen with it: the emulator's own turn does not reach it. */
export function uatTurn(want: Want, stage: window.WindowStage | undefined): void {
  const to = asks(want, 'landscape') ? window.Orientation.LANDSCAPE :
    asks(want, 'landscape-inverted') ? window.Orientation.LANDSCAPE_INVERTED : asks(want, 'portrait') ? window.Orientation.PORTRAIT : undefined;
  if (to !== undefined) {
    stage?.getMainWindowSync().setPreferredOrientation(to);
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
  // no intro over the pages the cases open
  const app = preferences.getPreferencesSync(context, { name: APP_FILE, dataGroupId: GROUP });
  app.putSync(INTRO_SEEN, introVersions().pop() ?? '');
  await app.flush();
}

async function uatVoice(context: common.Context, what: string): Promise<string> {
  const dir = await context.getGroupDir(GROUP);
  const clip = `${dir}/${UAT_CLIP}`;
  // where hdc file send -b puts them: the application's files, not the module's
  const files = context.getApplicationContext().filesDir;
  if (what === 'voice-clip-off') {
    // none there (never sent, or off already) is off too
    if (fs.accessSync(clip)) {
      fs.unlinkSync(clip);
    }
    return what;
  }
  if (what === 'voice-clip') {
    fs.copyFileSync(`${files}/clip.wav`, clip);
    return what;
  }
  const file = fs.openSync(`${files}/voice.youmopack`, fs.OpenMode.READ_ONLY);
  try {
    const done = await voiceImport(file.fd, 0, -1, dir, statfs.getFreeSizeSync(dir));
    return done.version > 0 ? `voice-pack ${done.version}` : `voice-pack refused: ${done.said}`;
  } finally {
    fs.closeSync(file);
  }
}
