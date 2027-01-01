"""check.sh against signatures made on the spot, forged ones among them. Needs osslsigncode and openssl.

    python3 win/signing/test_check.py
"""
import shutil
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).parent
NAME = "/O=SignPath Foundation/CN=SignPath Foundation"


def run(*command):
    subprocess.run([str(c) for c in command], check=True, capture_output=True)


def program():
    """The least that is a program to osslsigncode: x64 headers and no section."""
    optional = struct.pack("<H", 0x20B) + bytes(106) + struct.pack("<I", 16) + bytes(128)
    headers = struct.pack("<HHIIIHH", 0x8664, 0, 0, 0, 0, len(optional), 0x22)
    return (b"MZ" + bytes(58) + struct.pack("<I", 64) + b"PE\0\0" + headers + optional).ljust(1024, b"\0")


class Check(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = Path(tempfile.mkdtemp())
        cls.addClassCleanup(shutil.rmtree, cls.dir)
        (cls.dir / "plain.exe").write_bytes(program())
        cls.authority("forged", "/C=BE/O=GlobalSign nv-sa/CN=GlobalSign Code Signing Root R45")
        cls.leaf("forged", "named", NAME)
        cls.leaf("forged", "other", "/CN=SignPath Foundation Ltd")
        cls.leaf("forged", "clock", "/CN=A clock", "critical,timeStamping")
        cls.authority("itself", NAME, "codeSigning")

    @classmethod
    def authority(cls, name, subject, usage=None):
        run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30", "-subj", subject,
            "-keyout", cls.dir / f"{name}.key", "-out", cls.dir / f"{name}.pem",
            *(["-addext", f"extendedKeyUsage={usage}"] if usage else []))

    @classmethod
    def leaf(cls, ca, name, subject, usage="codeSigning"):
        d = cls.dir
        run("openssl", "req", "-newkey", "rsa:2048", "-nodes", "-subj", subject, "-keyout", d / f"{name}.key", "-out", d / f"{name}.csr")
        (d / "extensions").write_text(f"extendedKeyUsage={usage}\n")
        run("openssl", "x509", "-req", "-in", d / f"{name}.csr", "-CA", d / f"{ca}.pem", "-CAkey", d / f"{ca}.key",
            "-set_serial", str(len(name) + len(subject)), "-days", "30", "-extfile", d / "extensions", "-out", d / f"{name}.leaf")
        (d / f"{name}.pem").write_text((d / f"{name}.leaf").read_text() + (d / f"{ca}.pem").read_text())

    def signed(self, by, timestamp=True):
        out = self.dir / f"{self.id()}-{by}.exe"
        clock = ["-TSA-certs", self.dir / "clock.pem", "-TSA-key", self.dir / "clock.key"] if timestamp else []
        run("osslsigncode", "sign", "-certs", self.dir / f"{by}.pem", "-key", self.dir / f"{by}.key", "-h", "sha256", *clock,
            "-in", self.dir / "plain.exe", "-out", out)
        return out

    def check(self, policy, file, trusted=None):
        """What check.sh says; with [trusted], a copy of it that has that certificate for the policy's."""
        script = HERE / "check.sh"
        if trusted:
            folder = Path(tempfile.mkdtemp(dir=self.dir))
            script = shutil.copy(script, folder)
            shutil.copy(self.dir / f"{trusted}.pem", folder / f"{policy}.pem")
        return subprocess.run(["bash", str(script), policy, str(file)], capture_output=True, text=True)

    def assertRefused(self, result, why):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(why, result.stderr)

    def test_a_forged_chain_with_every_name_right(self):
        file = self.signed("named")
        self.assertRefused(self.check("release-signing", file), "not by release-signing's")
        # and for no other reason: the same file passes where its root is the trusted one
        self.assertEqual(self.check("release-signing", file, "forged").returncode, 0)

    def test_another_name_from_the_right_root(self):
        self.assertRefused(self.check("release-signing", self.signed("other"), "forged"), "signed by")

    def test_no_timestamp(self):
        self.assertRefused(self.check("release-signing", self.signed("named", timestamp=False), "forged"), "no timestamp")

    def test_only_the_tests_own_certificate(self):
        file = self.signed("itself", timestamp=False)
        self.assertEqual(self.check("test-signing", file, "itself").returncode, 0)
        self.assertRefused(self.check("test-signing", file, "forged"), "not by test-signing's")
        self.assertRefused(self.check("release-signing", file), "not by release-signing's")

    def test_unsigned_or_changed(self):
        self.assertRefused(self.check("test-signing", self.dir / "plain.exe", "itself"), "not signed")
        file = self.signed("itself", timestamp=False)
        content = bytearray(file.read_bytes())
        content[700] ^= 1
        file.write_bytes(content)
        self.assertRefused(self.check("test-signing", file, "itself"), "not signed")


if __name__ == "__main__":
    unittest.main()
