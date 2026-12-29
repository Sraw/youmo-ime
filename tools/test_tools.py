#!/usr/bin/env python3
"""The repository's shell tools on a machine that lacks what they want, or is a Mac: python3 tools/test_tools.py. What they
download, compile and compile with is stubs."""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile

REPO = pathlib.Path(__file__).resolve().parents[1]
PINNED = re.search(r'^channel = "([0-9.]+)"$', (REPO / "lib/engine-rs/rust-toolchain.toml").read_text(), re.M)[1]


class ToolsTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()
        self.bin = self.dir / "bin"
        self.bin.mkdir()

    def stub(self, name, script):
        (self.bin / name).write_text("#!/bin/sh\n" + script)
        (self.bin / name).chmod(0o755)

    def run_tool(self, tool, *args, **env):
        env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}", **env}
        return subprocess.run([REPO / tool, *args], env=env, cwd=self.dir, capture_output=True, text=True)

    def check_platforms(self, version):
        for name in ["rustc", "cargo"]:
            self.stub(name, f'case $1 in --version) echo "{name} {version} (x)" ;; --print) echo "{self.dir}" ;; *) exit 1 ;; esac\n')
        return self.run_tool("tools/check-platforms.sh", "rust", CARGO=str(self.bin / "cargo"), LOGS=str(self.dir / "logs"))

    def test_without_the_pinned_rust_no_platform_is_known_to_compile(self):
        run = self.check_platforms("0.0.1")
        self.assertEqual(3, run.returncode, run.stdout + run.stderr)
        self.assertRegex(run.stdout, rf"rust +SKIPPED +Rust {re.escape(PINNED)} is wanted")

    def test_without_a_target_its_part_is_skipped(self):
        run = self.check_platforms(PINNED)
        self.assertEqual(3, run.returncode, run.stdout + run.stderr)
        self.assertRegex(run.stdout, "rust +SKIPPED +no Rust standard library for aarch64-linux-android")

    def test_a_part_that_does_not_compile_failed(self):
        for target in ["aarch64-linux-android", "aarch64-apple-ios", "aarch64-unknown-linux-ohos"]:
            (self.dir / "lib/rustlib" / target).mkdir(parents=True)
        run = self.check_platforms(PINNED)
        self.assertEqual(1, run.returncode, run.stdout + run.stderr)

    def sealed(self, want, *files):
        return subprocess.run([REPO / "tools/check-sealed.sh", want, *files], capture_output=True, text=True)

    def test_the_key_of_sogous_skins_is_found_in_every_form(self):
        source = (REPO / "lib/engine-rs/scene/src/skin/files.rs").read_text()
        key, iv = (re.search(rf'{name}: &str = "(\w+)"', source)[1] for name in ["SOGOU_KEY", "SOGOU_IV"])
        file = self.dir / "lib.so"
        package = self.dir / "a.app"
        for form in [str.encode, lambda s: s.lower().encode(), bytes.fromhex]:
            file.write_bytes(b"\x7fELF" + form(key) + b"\0" + form(iv))
            with zipfile.ZipFile(self.dir / "inner.hap", "w", zipfile.ZIP_DEFLATED) as z:
                z.write(file, "libs/lib.so")
            with zipfile.ZipFile(package, "w", zipfile.ZIP_DEFLATED) as z:
                z.write(self.dir / "inner.hap", "inner.hap")
            for at in [file, package]:
                self.assertEqual(0, self.sealed("in", at).returncode)
                run = self.sealed("out", at)
                self.assertEqual(1, run.returncode)
                self.assertIn("SOGOU_KEY is in", run.stderr)
                self.assertIn("SOGOU_IV is in", run.stderr)
        # one of the two is one too many, and not enough
        file.write_bytes(b"\x7fELF" + iv.encode())
        self.assertEqual((1, 1), (self.sealed("in", file).returncode, self.sealed("out", file).returncode))
        # in pieces
        for form, long in [(str.encode, 8), (bytes.fromhex, 16)]:
            for piece in [key[-long:], iv[-long:], key[2 * long:3 * long]]:
                file.write_bytes(b"\x7fELF" + form(piece))
                self.assertEqual((1, 1), (self.sealed("in", file).returncode, self.sealed("out", file).returncode))
        file.write_bytes(b"\x7fELF" + key[:7].encode())
        self.assertEqual((1, 0), (self.sealed("in", file).returncode, self.sealed("out", file).returncode))

    def test_what_cannot_be_looked_in_does_not_pass(self):
        (self.dir / "empty").mkdir()
        cut = self.dir / "cut.hap"
        cut.write_bytes(b"PK\3\4 cut")
        nothing, words = self.dir / "nothing.so", self.dir / "words.txt"
        nothing.write_bytes(b"")
        words.write_text("no library")
        holder = self.dir / "empty.hap"
        with zipfile.ZipFile(holder, "w") as z:
            z.writestr("libs/lib.so", b"")
        folder = self.dir / "app"
        folder.mkdir()
        (folder / "lib.dylib").write_bytes(b"")
        for at in [self.dir / "none", self.dir / "empty", cut, nothing, words, holder, folder]:
            for want in ["in", "out"]:
                self.assertEqual(1, self.sealed(want, at).returncode, at)
        self.assertNotEqual(0, self.sealed("out").returncode)

    def tarball(self, root):
        """curl's stub gives a tree under [root], and sha256sum's finds it as pinned"""
        (self.dir / "made" / root).mkdir(parents=True)
        (self.dir / "made" / root / "README").write_text("the tree")
        subprocess.run(["tar", "czf", self.dir / "tree.tar.gz", "-C", self.dir / "made", root], check=True)
        self.stub("curl", f'while [ "$1" != -o ]; do shift; done; cp "{self.dir}/tree.tar.gz" "$2"\n')

    def test_an_upstream_tree_is_put_in_the_cache_whole(self):
        self.tarball("fcitx5-x")
        source = (REPO / "lib/ime-core/tools/upstream.sh").read_text()
        self.stub("sha256sum", f'echo "{re.search("sha=([0-9a-f]+)", source)[1]}  $1"\n')
        cache = self.dir / "cache"
        tree = cache / ("fcitx5-" + re.search("commit=([0-9a-f]+)", source)[1])
        for before in ["nothing there", "an unfinished one there", "one there"]:
            with self.subTest(before):
                if before == "an unfinished one there":
                    (tree / ".ok").unlink()
                    (tree / "half").write_text("")
                run = self.run_tool("lib/ime-core/tools/upstream.sh", "fcitx5", YOUMO_UPSTREAM_CACHE=str(cache))
                self.assertEqual((0, f"{tree}\n"), (run.returncode, run.stdout), run.stderr)
                self.assertEqual({".ok", "README"}, {p.name for p in tree.iterdir()})
                self.assertEqual([tree], list(cache.iterdir()))

    def test_a_tree_that_cannot_be_put_there_is_said(self):
        self.tarball("fcitx5-x")
        source = (REPO / "lib/ime-core/tools/upstream.sh").read_text()
        self.stub("sha256sum", f'echo "{re.search("sha=([0-9a-f]+)", source)[1]}  $1"\n')
        self.stub("python3", "exit 1\n")
        run = self.run_tool("lib/ime-core/tools/upstream.sh", "fcitx5", YOUMO_UPSTREAM_CACHE=str(self.dir / "cache"))
        self.assertNotEqual(0, run.returncode)
        self.assertIn("could not be moved to", run.stderr)

    def test_opencc_is_built_in_a_directory_not_there_yet(self):
        self.tarball("OpenCC-ver.1.2.0")
        self.stub("sha256sum", "exit 0\n")
        self.stub("cmake", 'case $1 in --build) d=${2%/OpenCC-ver*}/install/share/opencc; mkdir -p "$d"; touch "$d/s2t.json" ;; esac\n')
        run = self.run_tool("lib/ime-eval/tools/opencc/build.sh", "work/opencc")
        self.assertEqual((0, f"{self.dir}/work/opencc/install/bin/opencc\n"), (run.returncode, run.stdout), run.stderr)

    def test_the_data_job_measures_again_with_another_tool_or_sets(self):
        work, sets = self.dir / "work", self.dir / "sets"
        for d in [work / "done", work / "out", sets, self.dir / "lib"]:
            d.mkdir(parents=True)
        for f in ["done/sources", "done/crawl", "lm.arpa", "out/lm.tar.zst", "out/pack.words"]:
            (work / f).write_text("")
        (self.dir / "lib/ime-tool.jar").write_text("jar")
        for name in ["pinyin-new", "pinyin", "pinyin-context", "pinyin-chat", "pinyin-dialog", "small"]:
            (sets / f"{name}.tsv").write_text(name)
        for name in ["tar", "zstd", "ime-dict-tool", "youmo-dict"]:
            self.stub(name, "exit 0\n")
        for name in ["nproc", "free", "java"]:
            self.stub(name, "echo 1\n")
        # the models are not fetched: what is there is as pinned
        (work / "src").mkdir()
        for name in ["sentence-model", "sentence-model-large"]:
            (work / f"src/{name}.safetensors").write_text("")
        digest = shutil.which("sha256sum")
        self.stub("sha256sum", f'case $1 in -c) cat > /dev/null ;; *) exec {digest} "$@" ;; esac\n')

        def measured(rate):
            """what the job says of the data with a tool that finds [rate], and whether it measured"""
            self.stub("youmo-eval", f'echo "$1" >> "{self.dir}/calls"\n[ "$1" != score ] || printf "group  top1\\nall  {rate}%%\\n"\n')
            (self.dir / "calls").write_text("")
            run = self.run_tool("lib/ime-dict-tool/engine-data.sh", str(work), TOOL="ime-dict-tool", DICT="youmo-dict", EVAL="youmo-eval", SETS=str(sets))
            self.assertEqual(0, run.returncode, run.stdout + run.stderr)
            return (work / "out/report.txt").read_text().split()[1], (self.dir / "calls").read_text() != ""

        self.assertEqual(("new=90.0%", True), measured("90.0"))
        self.assertEqual(("new=90.0%", False), measured("90.0"))
        self.assertEqual(("new=91.0%", True), measured("91.0"))
        (sets / "pinyin-chat.tsv").write_text("another")
        self.assertEqual(("new=91.0%", True), measured("91.0"))


if __name__ == "__main__":
    unittest.main()
