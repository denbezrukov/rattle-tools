#!/bin/sh
# Build from two local Git repositories. No registry access or parser downloads.
set -eu
if [ "$#" -ne 3 ]; then
    echo "Usage: sh grammars/build.sh IVRZ_REPO RATTLE_REPO NEW_DIRECTORY" >&2
    exit 2
fi
: "${WASI_SDK_PATH:?Set WASI_SDK_PATH to an installed WASI SDK}"
clang=$(cd "$WASI_SDK_PATH" && pwd -P)/bin/clang
test -x "$clang"
dir=$(cd "$(dirname "$0")" && pwd -P)
umask 077
mkdir "$3"
out=$(cd "$3" && pwd -P)
export GIT_NO_REPLACE_OBJECTS=1 NO_COLOR=1
git -C "$1" archive --format=tar --output="$out/host.tar" \
    3ca2061cbe8233fb4fdb7d830417c1709bb6400a
git -C "$2" archive --format=tar --output="$out/guest.tar" \
    3237c1496bb7566637d2bacf51c67d8c984d4e56 \
    antt/editors/tree-sitter antt/tools/words/words.json antt/LICENSE NOTICE
mkdir "$out/host" "$out/guest"
tar -xf "$out/host.tar" -C "$out/host"
tar -xf "$out/guest.tar" -C "$out/guest"

cd "$out/host"
git apply --no-index "$dir/interior.patch"
git apply --no-index "$dir/tree-review.patch"
cmp LICENSE "$dir/LICENSE.rattle"
cmp "$out/guest/antt/LICENSE" "$dir/LICENSE.antt"
cmp "$out/guest/NOTICE" "$dir/NOTICE.antt"
cmp queries/injections.scm "$dir/../languages/rattle/injections.scm"

build_parser() (
    name=$1
    cd "$2"
    cmp queries/highlights.scm "$dir/../languages/$name/highlights.scm"
    tree-sitter generate --abi 15
    grep -q '^#define LANGUAGE_VERSION 15$' src/parser.c
    tree-sitter test
    "$clang" -fPIC -shared -Os "-Wl,--export=tree_sitter_$name" \
        -Wl,--max-memory=4294967296 -I src -o "$out/$name.wasm" \
        src/parser.c src/scanner.c
)

build_parser rattle "$out/host"
build_parser antt "$out/guest/antt/editors/tree-sitter"
python3 -I -B "$dir/../tests/regions.py" "$out/host"
