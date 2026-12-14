// The field typed into: the calls the keyboard makes of IME Kit's InputClient, so a test can stand in for one.
import { inputMethodEngine } from '@kit.IMEKit';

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

// ArkTS has no structural typing: the system's client goes in by this
export class RealField implements Field {
  readonly client: inputMethodEngine.InputClient;

  constructor(client: inputMethodEngine.InputClient) {
    this.client = client;
  }

  insertTextSync(text: string): void {
    this.client.insertTextSync(text);
  }

  deleteForwardSync(length: number): void {
    this.client.deleteForwardSync(length);
  }

  deleteBackwardSync(length: number): void {
    this.client.deleteBackwardSync(length);
  }

  getForwardSync(length: number): string {
    return this.client.getForwardSync(length);
  }

  getBackwardSync(length: number): string {
    return this.client.getBackwardSync(length);
  }

  getTextIndexAtCursorSync(): number {
    return this.client.getTextIndexAtCursorSync();
  }

  getEditorAttributeSync(): inputMethodEngine.EditorAttribute {
    return this.client.getEditorAttributeSync();
  }

  moveCursorSync(direction: number): void {
    this.client.moveCursorSync(direction);
  }

  selectByMovementSync(movement: inputMethodEngine.Movement): void {
    this.client.selectByMovementSync(movement);
  }

  selectByRangeSync(range: inputMethodEngine.Range): void {
    this.client.selectByRangeSync(range);
  }

  setPreviewTextSync(text: string, range: inputMethodEngine.Range): void {
    this.client.setPreviewTextSync(text, range);
  }

  finishTextPreviewSync(): void {
    this.client.finishTextPreviewSync();
  }

  sendExtendAction(action: inputMethodEngine.ExtendAction): Promise<void> {
    return this.client.sendExtendAction(action);
  }

  sendKeyFunction(action: number): Promise<boolean> {
    return this.client.sendKeyFunction(action);
  }
}
