// What IME Kit tells the keyboard, measured on the Youmo 2 emulator (HarmonyOS 6.1, an unsigned debug HAP, the app's
// 多行 field) by harmony/tools/measure-field.py from the debug build's ime-event and field-call lines: FakeField and the
// harness send these, so a test's field answers as the system's does.

/** After each of the keyboard's edits (insertTextSync, deleteForwardSync, …): this many selectionChange, of the cursor. */
export const EDIT_TELLS = 1;

/**
 * Another field focused, or the keyboard shown again in the same one (Back hid it: nothing is told of that): the events
 * in order, selectionChange twice with the same cursor. No inputStop comes between two fields. A field an app only gives
 * the focus tells no keyboardShow; a tap in the field it is in, editorAttributeChanged and keyboardShow alone.
 */
export const FIELD_START: string[] = ['editorAttributeChanged', 'inputStart', 'selectionChange', 'keyboardShow', 'selectionChange'];

/** The keyboard hidden by Back: nothing told. */
export const HIDE: string[] = [];

/**
 * Another input method switched to (ime -s): inputStop. Switched back: nothing until a field is focused, then
 * FIELD_START. Away and back at once: one inputStop, nothing after it. An inputStop was never seen after an inputStart
 * of ours, so a late one (another field's) is not among the orders the harness sends.
 */
export const IME_AWAY: string[] = ['inputStop'];
export const IME_BACK: string[] = [];
