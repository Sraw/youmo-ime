#!/usr/bin/env python3
"""batches.py: candidates for a curator (lexicon/README.md), in batches of 200.

  batches.py --pack P --candidates C --probe O --examples E --out DIR [--size N] [--lexicon DIR]
             [--brief] [--words W] [--first N] [--right-from N]

P: a word pack, the candidates with their suggested readings (`youmo-dict pack`).
C: the candidates' numbers (`ime-dict-tool words`).
O: `youmo-eval pinyin` over P's readings, a line each in P's order (the pinyin without its
   apostrophes as the input): what the engine types for the reading now.
E: `ime-dict-tool examples` over the same pages.
A candidate the engine already types right alone, or one the lists decide, is left out: adding
the first changes nothing, and the second was decided. The rest go most frequent first.
--brief: the first pass, 1000 a batch without the sentences (a fifth of the reading), where a
curator may say `unsure`; --words: only the words a file lists (the unsure ones, for a second
pass with the sentences); --first: only the N most frequent; --right-from: also a candidate the
engine types right alone, when seen N times or more: none is a word of the dictionary (`pack` leaves
those out), so the engine only puts it together from shorter ones, which a context can undo
(砍一刀 alone, 看一道 after 帮我).
"""
import argparse
import math
import os

from common import rows


def candidates(path):
    """The rows of `ime-dict-tool words`, each by its header's names: no column read by its place."""
    with open(path, encoding='utf-8') as f:
        header = f.readline().rstrip('\n')
    names = header[2:].split('\t') if header.startswith('# ') else []
    if not {'text', 'count', 'pmi', 'left_entropy', 'right_entropy'} <= set(names):
        raise SystemExit(f'{path}: not the candidates of ime-dict-tool words: {header!r}')
    for r in rows(path):
        yield dict(zip(names, r))


def decided(lexicon):
    words = set()
    # a word of remove.tsv is none the data knows any more, so a crawl brings it back as new
    for name in ('add.tsv', 'reject.tsv', 'remove.tsv'):
        path = os.path.join(lexicon, name)
        if os.path.exists(path):
            words.update(r[0] for r in rows(path))
    return words


def main():
    parser = argparse.ArgumentParser()
    for flag in ('--pack', '--candidates', '--probe', '--out'):
        parser.add_argument(flag, required=True)
    parser.add_argument('--examples')
    parser.add_argument('--size', type=int)
    parser.add_argument('--brief', action='store_true')
    parser.add_argument('--words')
    parser.add_argument('--first', type=int)
    parser.add_argument('--right-from', type=int)
    parser.add_argument('--lexicon', default=os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
    args = parser.parse_args()
    size = args.size if args.size is not None else (1000 if args.brief else 200)
    if size < 1 or not (args.brief or args.examples):
        raise SystemExit('--size: 1 or more; --examples: wanted unless --brief')
    only = None
    if args.words:
        only = {r[0].strip() for r in rows(args.words)}

    pack = [(r[0], r[1]) for r in rows(args.pack)]
    with open(args.probe, encoding='utf-8') as f:
        probe = [line.rstrip('\n').split('\t') for line in f]
    if len(probe) != len(pack):
        raise SystemExit(f'{args.probe}: {len(probe)} lines, the pack {len(pack)} words')
    skip = decided(args.lexicon)
    # only when asked: the candidates of a crawl are millions
    counts = {r['text']: int(r['count']) for r in candidates(args.candidates)} if args.right_from is not None else {}
    todo = {}
    for (word, reading), out in zip(pack, probe):
        if out[0] != reading.replace("'", ''):
            raise SystemExit(f'{args.probe}: {out[0]} where the pack reads {word} {reading}')
        top = out[2:5]
        often = args.right_from is not None and counts.get(word, 0) >= args.right_from
        ask = not top or top[0] != word or often
        if word not in skip and ask and (only is None or word in only):
            todo[word] = [reading, '/'.join(top)]
    for r in candidates(args.candidates):
        if r['text'] in todo:
            entropy = min(float(r['left_entropy']), float(r['right_entropy']))
            todo[r['text']] += [int(r['count']), r['pmi'], '-' if math.isnan(entropy) else f'{entropy:.2f}']
    examples = {} if args.brief else {r[0]: r[1:] for r in rows(args.examples) if r[0] in todo}

    order = sorted((w for w in todo if len(todo[w]) == 5), key=lambda w: (-todo[w][2], w))[:args.first]
    os.makedirs(args.out, exist_ok=True)
    for b in range(0, len(order), size):
        path = os.path.join(args.out, f'batch-{b // size + 1:03d}.tsv')
        with open(path, 'w', encoding='utf-8') as f:
            if args.brief:
                f.write('# word\treading\tcount\tengine\n')
            else:
                f.write('# word\treading\tcount\tpmi\tentropy\tengine\texamples...\n')
            for w in order[b:b + size]:
                reading, engine, count, pmi, entropy = todo[w]
                if args.brief:
                    f.write('\t'.join([w, reading, str(count), engine]) + '\n')
                    continue
                said = [s if len(s) <= 60 else s[:57] + '...' for s in examples.get(w, [])]
                f.write('\t'.join([w, reading, str(count), pmi, entropy, engine] + said) + '\n')
    print(f'{len(order)} candidates for a curator in {math.ceil(len(order) / size)} batches; '
          f'{len(pack) - len(todo)} typed right alone, decided or not asked for')


if __name__ == '__main__':
    main()
