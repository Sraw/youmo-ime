"""What the lexicon tools share: the engine's syllables, a list's rows, and latin_counts.py's header."""
import re
from pathlib import Path

SYLLABLES_RS = Path(__file__).resolve().parents[2] / 'lib/engine-rs/core/src/pinyin/syllables.rs'
# latin_counts.py's first line, the FineWeb shards counted: latin.words credits them (ODC-By)
SHARDS = '# shards:'


def syllables():
    """The engine's syllables, as syllables.rs's SPELLINGS lists them: a reading of any other cannot be packed."""
    source = SYLLABLES_RS.read_text(encoding='utf-8')
    listed = re.search(r'SPELLINGS: &str = "([^"]*)"', source)
    if not listed:
        raise SystemExit(f'{SYLLABLES_RS}: no SPELLINGS: &str = "..." to read the syllables from')
    return set(listed.group(1).replace('\\\n', ' ').split())


def rows(path):
    """A tab-separated list's lines, each split at its tabs; `#` comments and blank lines skipped."""
    with open(path, encoding='utf-8') as f:
        for line in f:
            if line.strip() and not line.startswith('#'):
                yield line.rstrip('\n').split('\t')
