// The field typed into: the calls the keyboard makes of IME Kit's InputClient, so a test can stand in for one.
import { inputMethodEngine } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';

export interface Field {
  insertTextSync(text: string): void;
  deleteForwardSync(length: number): void;
  deleteBackwardSync(length: number): void;
  getForwardSync(length: number): string;
  getBackwardSync(length: number): string;
  getTextIndexAtCursorSync(): number;
  getEditorAttributeSync(): inputMethodEngine.EditorAttribute;
  moveCursorSync(direction: number): void;
  selectByMovementSync(movement: inputMethodEngine.Movement): void;
  selectByRangeSync(range: inputMethodEngine.Range): void;
  setPreviewTextSync(text: string, range: inputMethodEngine.Range): void;
  finishTextPreviewSync(): void;
  sendExtendAction(action: inputMethodEngine.ExtendAction): Promise<void>;
  sendKeyFunction(action: number): Promise<boolean>;
}

// a debug build's record of the calls, beside ImeEvents' of what the system tells back, which measure-field.py reads:
// text only by its length, as a password's is typed in a debug build too
function called(name: string, ...args: Object[]): void {
  if (BuildProfile.DEBUG) {
    const shown = args.map((a: Object) => typeof a === 'string' ? `${(a as string).length} chars` : a);
    hilog.info(0x5970, 'youmo', 'field-call %{public}s %{public}s', name, JSON.stringify(shown));
  }
}

// ArkTS has no structural typing: the system's client goes in by this
export class RealField implements Field {
  readonly client: inputMethodEngine.InputClient;

  constructor(client: inputMethodEngine.InputClient) {
    this.client = client;
  }

  insertTextSync(text: string): void {
    called('insertTextSync', text);
    this.client.insertTextSync(text);
  }

  deleteForwardSync(length: number): void {
    called('deleteForwardSync', length);
    this.client.deleteForwardSync(length);
  }

  deleteBackwardSync(length: number): void {
    called('deleteBackwardSync', length);
    this.client.deleteBackwardSync(length);
  }

  getForwardSync(length: number): string {
    called('getForwardSync', length);
    return this.client.getForwardSync(length);
  }

  getBackwardSync(length: number): string {
    called('getBackwardSync', length);
    return this.client.getBackwardSync(length);
  }

  getTextIndexAtCursorSync(): number {
    called('getTextIndexAtCursorSync');
    return this.client.getTextIndexAtCursorSync();
  }

  getEditorAttributeSync(): inputMethodEngine.EditorAttribute {
    called('getEditorAttributeSync');
    return this.client.getEditorAttributeSync();
  }

  moveCursorSync(direction: number): void {
    called('moveCursorSync', direction);
    this.client.moveCursorSync(direction);
  }

  selectByMovementSync(movement: inputMethodEngine.Movement): void {
    called('selectByMovementSync', movement);
    this.client.selectByMovementSync(movement);
  }

  selectByRangeSync(range: inputMethodEngine.Range): void {
    called('selectByRangeSync', range);
    this.client.selectByRangeSync(range);
  }

  setPreviewTextSync(text: string, range: inputMethodEngine.Range): void {
    called('setPreviewTextSync', text, range);
    this.client.setPreviewTextSync(text, range);
  }

  finishTextPreviewSync(): void {
    called('finishTextPreviewSync');
    this.client.finishTextPreviewSync();
  }

  sendExtendAction(action: inputMethodEngine.ExtendAction): Promise<void> {
    called('sendExtendAction', action);
    return this.client.sendExtendAction(action);
  }

  sendKeyFunction(action: number): Promise<boolean> {
    called('sendKeyFunction', action);
    return this.client.sendKeyFunction(action);
  }
}
