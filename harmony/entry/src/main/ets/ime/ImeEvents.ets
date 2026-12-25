// IME Kit's field events as the keyboard takes them: the extension forwards here, and a test's harness sends the same.
import { inputMethodEngine } from '@kit.IMEKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import BuildProfile from 'BuildProfile';
import { clipWatchField } from './ClipWatch';
import { Field } from './Field';
import { HARDWARE } from './Hardware';
import { Typing } from './Typing';
import { VOICE } from './Voice';

const DOMAIN = 0x5970;
const TAG = 'youmo';

export class ImeEvents {
  // a debug build's record of the events' order, which the harness's lifecycle table is measured from
  private static told(event: string, ...at: number[]): void {
    if (BuildProfile.DEBUG) {
      hilog.info(DOMAIN, TAG, 'ime-event %{public}s %{public}s', event, at.join(' '));
    }
  }

  static inputStart(client: Field, keyboard?: inputMethodEngine.KeyboardController): void {
    ImeEvents.told('inputStart');
    Typing.stopping = false;
    // before the keys are made again for the field; again after only where the data group was found by then (the
    // first field)
    const found = Typing.voiceRoot() !== undefined;
    VOICE.fieldStarted();
    Typing.attachField(client, keyboard);
    if (!found) {
      VOICE.fieldStarted();
    }
    clipWatchField();
  }

  /** The field wants a keyboard: after inputStart, or later. A field an app only gives the focus has inputStart alone. */
  static keyboardShow(): void {
    ImeEvents.told('keyboardShow');
    HARDWARE.wanted();
  }

  static inputStop(): void {
    ImeEvents.told('inputStop');
    Typing.fieldGone();
    VOICE.inputEnded();
    Typing.detach();
    HARDWARE.fieldStopped();
  }

  static attributeChanged(attribute: inputMethodEngine.EditorAttribute): void {
    ImeEvents.told('editorAttributeChanged');
    Typing.attributesChanged(attribute);
  }

  static selectionChanged(newBegin: number, newEnd: number): void {
    ImeEvents.told('selectionChange', newBegin, newEnd);
    Typing.selectionChanged(newBegin, newEnd);
  }
}
