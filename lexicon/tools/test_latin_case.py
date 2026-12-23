"""latin_case.py puts an everyday word in lower case first and leaves a name its capital, by how English writes it inside
a sentence and by latin-case.tsv; a run on what it made changes nothing."""
import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import latin_case

WORDS = """# youmo words 1
# layer: latin
# made by lexicon/tools/latin.py, 11 words, offset -5.00 from 2 words of the model.
iPhone\tI'P'H'O'N'E\t-5.0
Google\tG'O'O'G'L'E\t-5.1
Store\tS'T'O'R'E\t-6.0
STORE\tS'T'O'R'E\t-6.5
Hello\tH'E'L'L'O\t-6.6
Office\tO'F'F'I'C'E\t-6.7
store\tS'T'O'R'E\t-6.8
hello\tH'E'L'L'O\t-6.6
google\tG'O'O'G'L'E\t-6.9
office\tO'F'F'I'C'E\t-7.0
Music\tM'U'S'I'C\t-7.1
"""
# what each test adds of its own
MORE_WORDS = """TO\tT'O\t-7.2
To\tT'O\t-7.4
nike\tN'I'K'E\t-7.5
NIKE\tN'I'K'E\t-7.6
"""
TO_IN_ENGLISH = {'-1.0\tthe\t-0.3\n': '-1.0\tthe\t-0.3\n-2.0\tto\n', '-3.0\tthe hello\n': '-3.0\tthe hello\n-2.0\tthe to\n'}
# Hello is commoner in all, hello inside a sentence
ARPA = """\\data\\
ngram 1=10

\\1-grams:
-1.0\t<s>\t-0.3
-1.0\tthe\t-0.3
-4.6\tHello
-4.8\thello
-4.3\tStore
-3.8\tstore
-3.9\tGoogle
-5.9\tgoogle
-3.9\tOffice
-3.7\toffice

\\2-grams:
-1.0\t<s> Hello
-4.0\tthe Hello
-3.0\tthe hello
-3.0\tthe Store
-2.0\tthe store
-2.0\tthe Google
-3.0\tthe google
-3.0\tthe Office
-2.0\tthe office

\\end\\
"""


class LatinCaseTest(unittest.TestCase):

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        for name, text in {
            'latin.words': WORDS,
            'english.arpa': ARPA,
            'latin-case.tsv': 'name\ta program\tOffice\nword\ta heading\tmusic\n',
            'reject.tsv': 'Music\tjunk\t2026-10-11\t\n',
        }.items():
            (self.dir / name).write_text(text, encoding='utf-8')

    def run_on_pack(self):
        words = self.dir / 'latin.words'
        with mock.patch.object(latin_case, 'EXCEPTIONS', self.dir / 'latin-case.tsv'), \
                mock.patch.object(latin_case, 'REJECT', self.dir / 'reject.tsv'), \
                contextlib.redirect_stdout(io.StringIO()) as changed, contextlib.redirect_stderr(io.StringIO()) as self.warned:
            latin_case.main(str(words), str(self.dir / 'english.arpa'))
        return changed.getvalue().split(), words.read_text(encoding='utf-8')

    def add(self, name, text):
        path = self.dir / name
        path.write_text(path.read_text(encoding='utf-8') + text, encoding='utf-8')

    def forms(self, text):
        lines = [line.split('\t') for line in text.splitlines() if line[0] != '#']
        return [(line[0], float(line[2])) for line in lines]

    def test_a_word_is_left_in_one_form_with_its_commonest_ones_score(self):
        changed, text = self.run_on_pack()
        self.assertEqual(['hello', 'music', 'store'], changed)
        self.assertIn('latin.py, 6 words, offset', text)
        self.assertEqual([('iPhone', -5.0), ('Google', -5.1), ('store', -6.0), ('hello', -6.6), ('Office', -6.7),
                          ('music', -7.1)], self.forms(text))

    def test_an_everyday_word_with_capitals_alone_is_told_until_settled(self):
        arpa = self.dir / 'english.arpa'
        text = arpa.read_text(encoding='utf-8')
        for old, new in TO_IN_ENGLISH.items():
            text = text.replace(old, new)
        arpa.write_text(text, encoding='utf-8')
        # the first is told though it has a lower-case form, its capitals being the commoner
        for more, forms in (("TO\tT'O\t-7.2\nto\tT'O\t-7.4\n", 'TO, to'), (MORE_WORDS, 'TO, To')):
            with self.subTest(forms):
                words = WORDS + more
                (self.dir / 'latin.words').write_text(words, encoding='utf-8')
                _, text = self.run_on_pack()
                self.assertIn(('TO', -7.2), self.forms(text))
                self.assertIn(f'a word or a name? to ({forms})', self.warned.getvalue())
        (self.dir / 'latin.words').write_text(words, encoding='utf-8')
        self.add('latin-case.tsv', 'word\ta short one\tto\n')
        _, text = self.run_on_pack()
        self.assertIn(('to', -7.2), self.forms(text))
        self.assertNotIn('a word or a name?', self.warned.getvalue())

    def test_a_name_is_written_as_the_file_has_it_whatever_the_pages_or_a_run_before_made_it(self):
        self.add('latin.words', MORE_WORDS)
        self.run_on_pack()
        self.add('latin-case.tsv', 'name\ta make, a shop\tNike Store\n')
        changed, text = self.run_on_pack()
        self.assertEqual(['Nike', 'Store'], changed)
        self.assertLess({('Nike', -7.5), ('Store', -6.0)}, set(self.forms(text)))

    def test_the_pack_has_each_word_in_one_form_and_the_files(self):
        words = [r[0] for r in latin_case.rows(latin_case.EXCEPTIONS.with_name('latin.words'))]
        self.assertEqual([], latin_case.in_two_forms(words))
        names, lower = latin_case.exceptions(latin_case.EXCEPTIONS)
        self.assertEqual([], sorted((set(names.values()) | lower) - set(words)))
        self.assertEqual(['Hot', 'hot'], latin_case.in_two_forms(['hot', 'up', 'Hot']))

    def test_a_second_run_changes_nothing(self):
        _, once = self.run_on_pack()
        self.assertEqual(([], once), self.run_on_pack())

    def test_an_exception_the_pack_or_reject_tsv_makes_idle_is_an_error(self):
        for name, line, why in (('latin-case.tsv', 'word\tx\tfoo\n', 'not in latin.words: foo'),
                                ('reject.tsv', 'music\tcase\t2026-10-11\t\n', 'turned down in reject.tsv')):
            path = self.dir / name
            kept = path.read_text(encoding='utf-8')
            path.write_text(kept + line, encoding='utf-8')
            with self.assertRaises(SystemExit) as raised:
                self.run_on_pack()
            self.assertIn(why, str(raised.exception))
            path.write_text(kept, encoding='utf-8')


if __name__ == '__main__':
    unittest.main()
