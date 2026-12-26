// Strict runs (harness.sh's `-s youmoStrict 1`): what a case needs and lacks fails it, never passes it unseen. Each case
// logs when it starts and when it reaches its end, which harness.sh holds to the list of the cases it expects: hypium
// has no "skipped", and a case that returns early passes.
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';

// aa test hands `-s youmoStrict 1` on under the key as typed, its -s included
export function strict(): boolean {
  return abilityDelegatorRegistry.getArguments().parameters['-s youmoStrict'] === '1';
}

/** The case's body between its RAN and DONE lines: a throw leaves DONE unlogged, which harness.sh fails. */
// set by need() going without, so the case is not counted as done
let without: boolean = false;

// what a case changed of the process's (the clock, Typing's monitors), put back however it ends: a case that threw
// must not leave its clock to the next one's
const undo: ((() => void) | (() => Promise<void>))[] = [];

// into the report `aa test` prints too: the log of a busy device loses lines
function tell(line: string): void {
  hilog.info(DOMAIN, TAG, '%{public}s', line);
  abilityDelegatorRegistry.getAbilityDelegator().printSync(line);
}

/** [f] run when the case ends, passed or not, and waited for: the next case starts after it. */
export function afterCase(f: (() => void) | (() => Promise<void>)): void {
  undo.push(f);
}

export async function harnessCase(name: string, body: () => Promise<void> | void): Promise<void> {
  without = false;
  tell(`HARNESS-RAN ${name}`);
  // a case inside a case puts back its own alone
  const mark = undo.length;
  let thrown: Error | undefined = undefined;
  try {
    await body();
  } catch (e) {
    thrown = e as Error;
  }
  // each step however the others end, the case's own error before theirs
  for (const f of undo.splice(mark).reverse()) {
    try {
      await f();
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'harness: putting back: %{public}s', (e as Error).message);
      thrown = thrown ?? (e as Error);
    }
  }
  if (thrown !== undefined) {
    throw thrown;
  }
  tell(`${without ? 'HARNESS-WITHOUT' : 'HARNESS-DONE'} ${name}`);
}

/** What a case cannot run without: missing it fails a strict run, before anything global is changed. */
export class Missing extends Error {
  constructor(what: string) {
    super(`harness: missing ${what}`);
  }
}

/** Whether the case can run: false (said in the log) outside a strict run, where a case may go without. */
export function need(there: boolean, what: string): boolean {
  if (!there && strict()) {
    throw new Missing(what);
  }
  if (!there) {
    without = true;
    hilog.warn(DOMAIN, TAG, 'harness: going without %{public}s', what);
  }
  return there;
}

/** A read of what must be there: absent is a failure, never an empty value an assertion would take. */
export function present<T>(value: T | undefined | null, what: string): T {
  if (value === undefined || value === null) {
    throw new Error(`harness: no ${what} to read`);
  }
  return value;
}
