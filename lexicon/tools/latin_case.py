#!/usr/bin/env python3
"""latin_case.py <latin.words> <english.arpa>: latin.py's word pack, each word left in one form: an everyday word in
lower case (hello, apple), a name or an abbreviation as it is written (Google, iPhone, PDF); written in place, a second run
changes nothing. The words whose form changed are printed, and, as a warning, the everyday words the pack has with capitals
alone, for latin-case.tsv to settle.

The counts are of web pages, whose headings write Hello and Store. English's model (the english-data release)
says which are words: one written in lower case half its times or more after another word (not at a sentence's
start) is an everyday word. What that gets wrong is in lexicon/latin-case.tsv. A word not there that the pages write mostly
in capitals or with one inside keeps that form (PDF, YouTube). The form left has the commonest one's score.
"""
import collections
import math
import sys
from pathlib import Path

from common import rows

EXCEPTIONS = Path(__file__).resolve().parent.parent / 'latin-case.tsv'
REJECT = EXCEPTIONS.with_name('reject.tsv')
# rarer than this in lower case, the model says nothing of a word: a make's name mistyped (skechers)
MIN_UNIGRAM = -6.1
NOTE = '# One form a word, by lexicon/tools/latin_case.py.'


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
    """latin-case.tsv's names, each by its lower case, and its words."""
    names, words = {}, set()
    for kind, _, listed in rows(path):
        if kind == 'name':
            names.update((w.lower(), w) for w in listed.split())
        else:
            words.update(listed.split())
    both = names.keys() & words
    if both:
        raise SystemExit(f'{path}: both a name and a word: {" ".join(sorted(both))}')
    return names, words


def in_two_forms(words):
    """Those of [words] that differ in case alone."""
    forms = collections.defaultdict(set)
    for w in words:
        forms[w.lower()].add(w)
    return sorted(w for f in forms.values() if len(f) > 1 for w in f)


def main(words_path, arpa_path):
    path = Path(words_path)
    lines = path.read_text(encoding='utf-8').splitlines()
    scores = {}
    for line in lines:
        if not line.startswith('#'):
            word, _, score = line.split('\t')
            scores[word] = float(score)
    forms = collections.defaultdict(list)
    for form in sorted(scores, key=lambda s: (-scores[s], s)):
        forms[form.lower()].append(form)
    names, words = exceptions(EXCEPTIONS)
    idle = sorted((names.keys() | words) - forms.keys())
    if idle:
        raise SystemExit(f'{EXCEPTIONS}: not in {path.name}: {" ".join(idle)}')
    rejected = sorted((set(names.values()) | words) & {r[0] for r in rows(REJECT)})
    if rejected:
        raise SystemExit(f'{EXCEPTIONS}: turned down in {REJECT.name}, which keeps the form out: {" ".join(rejected)}')
    english = everyday(arpa_path, set(forms)) - names.keys() - words
    kept, changed = {}, []
    for w, spelt in forms.items():
        form = w if w in words else names.get(w, spelt[0])
        if w in english and w in spelt and form == w.capitalize():
            form = w
        elif w in english and w not in spelt:
            print(f'no lower-case form, a word or a name? {w} ({", ".join(spelt)})', file=sys.stderr)
        if form != spelt[0]:
            changed.append(form)
        kept[form] = scores[spelt[0]]
    changed.sort()
    scores = kept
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
