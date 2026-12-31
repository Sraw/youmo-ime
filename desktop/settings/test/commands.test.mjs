// What the page asks of its program is there on every system: a command one lacks is only a button that fails.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const at = (path) => new URL(`../../../${path}`, import.meta.url);
// each system's table, and what the page asks for on others alone; a system on another branch is held to it there
const SYSTEMS = {
  windows: ['desktop/settings/src/window.rs', ['keyboard', 'quit', 'remove', 'shift']],
  macos: ['desktop/settings/src/mac/window.rs', ['diagnosis', 'keyboard', 'shift']],
  linux: ['linux/settings/src/window.rs', ['diagnosis', 'licenses', 'quit', 'remove']],
};

test('every command the page calls is in each system\'s table, but for those it does not have', () => {
  const called = [...new Set([...readFileSync(at('desktop/settings/ui/door.js'), 'utf8').matchAll(/\bcall\('(\w+)'/g)].map((m) => m[1]))].sort();
  assert.ok(called.includes('ask') && called.includes('download'), called.join());
  const there = Object.entries(SYSTEMS).filter(([, [file]]) => existsSync(at(file)));
  assert.ok(there.length > 0);
  for (const [system, [file, lacks]] of there) {
    const table = readFileSync(at(file), 'utf8').match(/generate_handler!\[([^\]]*)\]/)[1].split(',').map((name) => name.trim());
    assert.deepEqual(called.filter((name) => !table.includes(name)), lacks, system);
  }
});
