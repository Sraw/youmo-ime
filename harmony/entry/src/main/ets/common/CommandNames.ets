// What the key commands and their groups are called: board's one table (shortcut.rs), read once.
import { CommandName, commandNames, CommandNames } from 'libyoumo_ohos.so';

interface Named {
  commands: Map<string, CommandName>;
  groups: Map<string, CommandName>;
}

let kept: Named | undefined;

function byKey(names: CommandName[]): Map<string, CommandName> {
  return new Map(names.map((n: CommandName): [string, CommandName] => [n.key, n]));
}

/** [names] for the unit tests, where the library does not load. */
export function nameCommands(names: CommandNames): Named {
  kept = { commands: byKey(names.commands), groups: byKey(names.groups) };
  return kept;
}

function named(): Named {
  return kept ?? nameCommands(commandNames());
}

/** Whether this version has the command [key]. */
export function commandKnown(key: string): boolean {
  return named().commands.has(key);
}

/** A later version's by its key. */
export function commandName(key: string): string {
  return named().commands.get(key)?.name ?? key;
}

/** The short name drawn on a key shown as text. */
export function commandMark(key: string): string {
  return named().commands.get(key)?.mark ?? '';
}

export function commandGroupName(key: string): string {
  return named().groups.get(key)?.name ?? key;
}
