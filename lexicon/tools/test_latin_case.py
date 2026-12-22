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
            'latin-case.tsv': 'name\ta program\toffice\nword\ta heading\tmusic\n',
            'reject.tsv': 'Music\tjunk\t2026-10-11\t\n',
        }.items():
            (self.dir / name).write_text(text, encoding='utf-8')

    def run_on_pack(self):
        words = self.dir / 'latin.words'
        with mock.patch.object(latin_case, 'EXCEPTIONS', self.dir / 'latin-case.tsv'), \
                mock.patch.object(latin_case, 'REJECT', self.dir / 'reject.tsv'), \
                contextlib.redirect_stdout(io.StringIO()) as changed, contextlib.redirect_stderr(io.StringIO()):
            latin_case.main(str(words), str(self.dir / 'english.arpa'))
        return changed.getvalue().split(), words.read_text(encoding='utf-8')

    def test_an_everyday_word_takes_its_capitals_place_and_a_name_keeps_it(self):
        changed, text = self.run_on_pack()
        self.assertEqual(['hello', 'music', 'store'], changed)
        self.assertIn('latin.py, 12 words, offset', text)
        scores = [(line.split('\t')[0], float(line.split('\t')[2])) for line in text.splitlines() if line[0] != '#']
        # two spellings counted alike are put apart, a spelling not counted a tenth as likely
        self.assertEqual([('iPhone', -5.0), ('Google', -5.1), ('store', -6.0), ('STORE', -6.5), ('hello', -6.6),
                          ('Hello', -6.7), ('Office', -6.7), ('Store', -6.8), ('google', -6.9), ('office', -7.0),
                          ('music', -7.1), ('Music', -8.1)], scores)

    def test_a_second_run_changes_nothing(self):
        _, once = self.run_on_pack()
        self.assertEqual(([], once), self.run_on_pack())

    def test_an_exception_the_pack_or_reject_tsv_makes_idle_is_an_error(self):
        for name, line, why in (('latin-case.tsv', 'word\tx\tfoo\n', 'with a capital: foo'),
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
