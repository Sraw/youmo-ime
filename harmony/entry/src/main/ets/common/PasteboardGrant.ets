// READ_PASTEBOARD, the keyboard's reading of what is copied (剪贴板记录): a user's grant the app asks for, as an input
// method's extension can show no dialog, and the keyboard only checks. A HAP that does not declare it (a debug build not
// signed with a profile allowing it, entry/hvigorfile.ts) is never granted: the paste button's way alone, as before.
import { abilityAccessCtrl, common, Permissions } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const READ_PASTEBOARD: Permissions = 'ohos.permission.READ_PASTEBOARD';

/** Whether this app may read the pasteboard now: the user can take it back in the system's settings at any time. */
export function pasteboardGranted(context: common.Context): boolean {
  try {
    return abilityAccessCtrl.createAtManager().checkAccessTokenSync(context.applicationInfo.accessTokenId, READ_PASTEBOARD) ===
      abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED;
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'pasteboard grant: %{public}s', (e as Error).message);
    return false;
  }
}

/** `granted`, `refused`, or `undeclared` where this HAP cannot have it. */
export type PasteboardAsked = 'granted' | 'refused' | 'undeclared';

/** The system's dialog; once refused it shows that no more, and (`again`, a tap of the user's) its settings' own dialog
 *  is asked instead. */
export async function askPasteboard(context: common.UIAbilityContext, again: boolean): Promise<PasteboardAsked> {
  const at = abilityAccessCtrl.createAtManager();
  const asked = await at.requestPermissionsFromUser(context, [READ_PASTEBOARD]);
  const result = asked.authResults[0];
  if (result === 0) {
    return 'granted';
  }
  if (result !== -1) {
    return 'undeclared';
  }
  if (asked.dialogShownResults?.[0] === true || !again) {
    return 'refused';
  }
  const set = await at.requestPermissionOnSetting(context, [READ_PASTEBOARD]);
  return set[0] === abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED ? 'granted' : 'refused';
}

