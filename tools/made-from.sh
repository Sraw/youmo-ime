#!/bin/bash
# made-from.sh <file or folder of the repository>...: one checksum of all that git tracks or would there, names and
# contents, for a library kept between builds to be known as out of date by.
set -euo pipefail
cd "$(dirname "$0")/.."
git ls-files -z --cached --others --exclude-standard -- "$@" | sort -zu | while IFS= read -r -d '' file; do
  [ -f "$file" ] || continue
  shasum -a 256 "$file"
done | shasum -a 256 | cut -d' ' -f1
