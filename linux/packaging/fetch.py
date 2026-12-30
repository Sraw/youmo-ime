#!/usr/bin/env python3
"""What an image on the home server lacks for packages.py, fetched here and handed in, as no container there but the
compiler has the network: packages.sh fetch. The image's own package manager says what that is, from its makers' index, whose
signature (Debian's kind) or hash by their https list (Fedora) is checked, and each file by the index.
  fetch.py <image>"""
import configparser
import hashlib
import io
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import xml.etree.ElementTree as xml

HERE = os.path.dirname(os.path.abspath(__file__))
TEST = f"{HERE}/../test"
IMAGE = sys.argv[1]
FEDORA = "https://dl.fedoraproject.org/pub/fedora/linux"


def curl(url, at):
    os.makedirs(os.path.dirname(at), exist_ok=True)
    subprocess.run(["curl", "-sSfL", "--retry", "3", "-m", "900", "-o", at, url], check=True)


def checked(url, at, sha256):
    if not (os.path.exists(at) and digest(at) == sha256):
        curl(url, at)
    if digest(at) != sha256:
        sys.exit(f"{url}: not what the index has")


def digest(at):
    with open(at, "rb") as of:
        return hashlib.file_digest(of, "sha256").hexdigest()


def inside(what, folder=None):
    """webkit.sh <what> in the image, with `folder` at its standard input as a tar; what it said."""
    script = open(f"{TEST}/webkit.sh").read()
    sent = io.BytesIO()
    with tarfile.open(fileobj=sent, mode="w") as tar:
        if folder:
            tar.add(folder, ".", filter=lambda of: of if not of.name.endswith("/kept") else None)
    done = subprocess.run([f"{TEST}/box.sh", "run", IMAGE, "900", "bash", "-c", script, "webkit.sh", what],
                          input=sent.getvalue(), stdout=subprocess.PIPE, env={**os.environ, "CACHE": "rw"})
    if done.returncode:
        sys.exit(f"{IMAGE}: {what}: {done.stdout.decode()[-2000:]}")
    return done.stdout.decode()


def sources(text):
    """(address, suite, parts, the file of its key) of what apt has, in either form."""
    for block in re.split(r"\n\s*\n", text):
        lines = [line for line in block.splitlines() if not line.lstrip().startswith("#")]
        has = dict(re.findall(r"^([\w-]+): *(.+)$", "\n".join(lines), re.M))
        if "URIs" in has and "deb" in has.get("Types", "deb").split():
            yield from ((uri, suite, has["Components"].split(), has.get("Signed-By", "")) for uri in has["URIs"].split() for suite in has["Suites"].split())
        for line in lines:
            if found := re.match(r"deb\s+(\[.*?\])?\s*(\S+)\s+(\S+)\s+(.+)", line):
                key = re.search(r"signed-by=([^\s\]]+)", found[1] or "")
                yield found[2], found[3], found[4].split(), key[1] if key else ""


def of_debian(said, top):
    with open(f"{top}/sources", "w") as out:
        for uri, suite, parts, key in sources(said):
            uri = uri.rstrip("/")
            place = uri.split("://", 1)[1]
            at = f"{top}/index/{place}/dists/{suite}"
            curl(f"{uri}/dists/{suite}/InRelease", f"{at}/InRelease")
            names = dict((name, sha) for sha, name in re.findall(r"^ ([0-9a-f]{64}) +\d+ (\S+)$", open(f"{at}/InRelease").read(), re.M))
            there = [part for part in parts if f"{part}/binary-amd64/Packages.xz" in names]
            for part in there:
                name = f"{part}/binary-amd64/Packages.xz"
                checked(f"{uri}/dists/{suite}/{name}", f"{at}/{name}", names[name])
            by = f"[signed-by={key}] " if key else ""
            out.write(f"deb {by}file:/tmp/sent/index/{place} {suite} {' '.join(there)}\n")
            yield f"file:/tmp/sent/index/{place}/", f"{uri}/"


def of_fedora(said, top):
    version = re.search(r"^VERSION_ID=(\d+)", said, re.M)[1]
    repos = configparser.ConfigParser()
    for name, base in (("fedora", f"{FEDORA}/releases/{version}/Everything/x86_64/os"),
                       ("updates", f"{FEDORA}/updates/{version}/Everything/x86_64")):
        at = f"{top}/index/{name}"
        listed = f"{name}-{version}" if name == "fedora" else f"updates-released-f{version}"
        curl(f"https://mirrors.fedoraproject.org/metalink?repo={listed}&arch=x86_64", f"{at}/metalink")
        curl(f"{base}/repodata/repomd.xml", f"{at}/repodata/repomd.xml")
        if digest(f"{at}/repodata/repomd.xml") not in re.findall(r'type="sha256">([0-9a-f]{64})<', open(f"{at}/metalink").read()):
            sys.exit(f"{base}: an index its makers' list does not have")
        of = {"r": "http://linux.duke.edu/metadata/repo"}
        for data in xml.parse(f"{at}/repodata/repomd.xml").getroot().findall("r:data", of):
            if data.get("type") in ("primary", "filelists", "group"):
                where = data.find("r:location", of).get("href")
                checked(f"{base}/{where}", f"{at}/{where}", data.find("r:checksum", of).text)
        repos[name] = {"name": name, "baseurl": f"file:///tmp/sent/index/{name}", "gpgcheck": "0"}
        yield f"file:///tmp/sent/index/{name}/", f"{base}/"
    with open(f"{top}/sources", "w") as out:
        repos.write(out)


def main():
    said = inside("sources")
    fedora = "ID=fedora" in said
    with tempfile.TemporaryDirectory() as top:
        places = list((of_fedora if fedora else of_debian)(said, top))
        kept = f"{top}/kept"
        count = size = 0
        # <address> <name> <SHA-256>
        for uri, name, sha256 in re.findall(r"^NEEDS (\S+) (\S+) ([0-9a-f]{64})$", inside("needs", top), re.M):
            here, there = next(place for place in places if uri.startswith(place[0]))
            checked(there + uri[len(here):], f"{kept}/{name}", sha256)
            count, size = count + 1, size + os.path.getsize(f"{kept}/{name}")
        if not count:
            sys.exit(f"{IMAGE}: nothing it needs was told")
        inside("keep", kept)
        print(f"{IMAGE}: {count} packages, {size / 1e6:.0f} MB")


main()
