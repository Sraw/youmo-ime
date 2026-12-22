#!/usr/bin/env python3
"""latin_case.py <latin.words> <english.arpa>: latin.py's word pack, the everyday words in it put in lower case
first (hello, store) and the names left with their capital (Google, Apple); written in place, a second run changes nothing.
What changed is printed, and, as a warning, the everyday words the pack has with capitals alone, for latin-case.tsv to settle.

The counts are of web pages, whose headings write Hello and Store. English's model (the english-data release)
says which are words: one written in lower case half its times or more after another word (not at a sentence's
start) is an everyday word. What that gets wrong is in lexicon/latin-case.tsv. The lower-case spelling and the one with a
capital change places, with their scores; iPhone and APP stay as counted, unless that file names them.
"""
import collections
import math
import sys
from pathlib import Path

from common import rows
from latin import MIN_SHARE

EXCEPTIONS = Path(__file__).resolve().parent.parent / 'latin-case.tsv'
REJECT = EXCEPTIONS.with_name('reject.tsv')
# rarer than this in lower case, the model says nothing of a word: a make's name mistyped (skechers)
MIN_UNIGRAM = -6.1
# two spellings nearer than this may be one score in the compiled data, which keeps 8 bits
MIN_GAP = 0.1
NOTE = '# Everyday words in lower case first, by lexicon/tools/latin_case.py.'


def everyday(arpa_path, words):
    """Those of [words] (lower case) English writes in lower case more than with a capital inside a sentence."""
    spellings = set(words) | {w.capitalize() for w in words}
    unigrams = {}
    inside = collections.Counter()
    order = 0
    with open(arpa_path, encoding='utf-8') as arpa:
        for line in arpa:
            if line.startswith('\\'):
                order = {'\\1-grams:': 1, '\\2-grams:': 2}.get(line.strip(), 0)
                if line.startswith('\\3-grams'):
                    break
                continue
            f = line.split()
            if order == 1 and len(f) >= 2:
                unigrams[f[1]] = float(f[0])
            elif order == 2 and len(f) >= 3 and f[2] in spellings and f[1] != '<s>' and f[1] in unigrams:
                inside[f[2]] += 10 ** (unigrams[f[1]] + float(f[0]))
    return {w for w in words
            if unigrams.get(w, -math.inf) >= MIN_UNIGRAM and inside[w] and inside[w] >= inside[w.capitalize()]}


def exceptions(path):
    kinds = {'name': set(), 'word': set()}
    for kind, _, words in rows(path):
        kinds[kind].update(words.split())
    both = kinds['name'] & kinds['word']
    if both:
        raise SystemExit(f'{path}: both a name and a word: {" ".join(sorted(both))}')
    return kinds['name'], kinds['word']


def main(words_path, arpa_path):
    path = Path(words_path)
    lines = path.read_text(encoding='utf-8').splitlines()
    scores = {}
    for line in lines:
        if not line.startswith('#'):
            word, _, score = line.split('\t')
            scores[word] = float(score)
    capitals = collections.defaultdict(list)
    for spelling in sorted(scores, key=lambda s: (-scores[s], s)):
        if spelling != spelling.lower():
            capitals[spelling.lower()].append(spelling)
    name, word = exceptions(EXCEPTIONS)
    idle = sorted((word - set(capitals)) | (name - set(capitals) - set(scores)))
    if idle:
        raise SystemExit(f'{EXCEPTIONS}: not in {path.name}, a word with a capital or a name at all: {" ".join(idle)}')
    given = word | {w.capitalize() for w in name if w not in capitals}
    rejected = sorted(given & {r[0] for r in rows(REJECT)})
    if rejected:
        raise SystemExit(f'{EXCEPTIONS}: turned down in {REJECT.name}, which keeps the spelling out: {" ".join(rejected)}')
    english = everyday(arpa_path, set(capitals)) - name - word
    # each word's spelling to come first, and the one it changes places with
    first = {w: (w, w.capitalize()) for w in english if w in scores and w.capitalize() in scores}
    first.update((w, (w, capitals[w][0])) for w in word)
    for w in name & set(scores):
        # Nike, not NIKE, whatever the counts: a run before may have left Nike the lowest
        spelt = sorted(capitals[w], key=str.isupper) or [w.capitalize()]
        first[w] = (spelt[0], w)
    changed = []
    for _, (spelling, other) in sorted(first.items()):
        high, low = scores[other], scores.get(spelling)
        if low is None:
            # latin.py lists a spelling from MIN_SHARE of the word's uses on: the other, once second, at that much
            low = round(high + math.log10(MIN_SHARE), 2)
        if low > high:
            continue
        scores[spelling], scores[other] = high, min(low, round(high - MIN_GAP, 2))
        changed.append(spelling)
    for w in sorted(w for w in english if w not in scores):
        print(f'no lower-case spelling, a word or a name? {w} ({", ".join(capitals[w])})', file=sys.stderr)
    comments = [line for line in lines if line.startswith('#')]
    counted = ' %d words, ' % sum(not line.startswith('#') for line in lines)
    with open(path, 'w', encoding='utf-8') as out:
        for line in comments:
            if line != NOTE:
                out.write(line.replace(counted, ' %d words, ' % len(scores)) + '\n')
        out.write(NOTE + '\n')
        for w, score in sorted(scores.items(), key=lambda s: (-s[1], s[0])):
            out.write('%s\t%s\t%s\n' % (w, "'".join(w.upper()), score))
    print(' '.join(changed))
    print(f'{len(changed)} words changed', file=sys.stderr)


if __name__ == '__main__':
    main(*sys.argv[1:])
