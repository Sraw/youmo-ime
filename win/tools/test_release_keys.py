import tempfile
import unittest
from pathlib import Path

import release_keys as rk


class ReleaseKeys(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.test, self.release = (rk.keys(rk.KEYS / f"{name}.pub")[0] for name in ("test", "release"))

    def exe(self, name, *parts):
        path = Path(self.dir.name) / name
        path.write_bytes(b"MZ" + b"\0".join(parts))
        return path

    def test_a_build_with_the_release_key_alone_is_taken(self):
        self.assertEqual(rk.wrong([self.exe("a.exe", self.release), self.exe("b.dll", b"none")]), [])

    def test_the_test_key_anywhere_is_refused(self):
        a = self.exe("a.exe", self.release, self.test)
        self.assertEqual(len(rk.wrong([a])), 1)
        self.assertEqual(len(rk.wrong([self.exe("c.exe", self.release), self.exe("b.dll", self.test)])), 1)

    def test_a_build_the_release_key_is_not_found_in_is_refused(self):
        self.assertEqual(len(rk.wrong([self.exe("a.exe", b"packed")])), 1)


if __name__ == "__main__":
    unittest.main()
