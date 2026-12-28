#!/usr/bin/env bash
# Checks that install-linux.sh --uninstall keeps the user's data.
#
# With the default prefix, the installer's folder (PREFIX/share/textweaver)
# is also the program's data folder. Uninstall must remove only the files
# the installer put there. This test makes a throwaway home folder with a
# stand-in install and sample data, runs the uninstall in it, and looks at
# what is left. It never touches the real home folder.
#
#   bash scripts/test-uninstall-keeps-data.sh
set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
INSTALLER="$HERE/install-linux.sh"
FAILED=0

fail() {
  echo "Fail: $1"
  FAILED=1
}

must_exist() {
  if [ ! -e "$1" ]; then fail "missing after uninstall: ${1#"$T"/}"; fi
}

must_be_gone() {
  if [ -e "$1" ] || [ -L "$1" ]; then fail "still there after uninstall: ${1#"$T"/}"; fi
}

# Makes a stand-in install in the throwaway home folder $T.
make_install() {
  mkdir -p "$T/.local/bin" "$T/.local/lib/textweaver" "$T/.local/share/doc/textweaver" \
    "$T/.local/share/textweaver/scripts"
  echo stand-in > "$T/.local/lib/textweaver/textweaver"
  echo stand-in > "$T/.local/share/doc/textweaver/README.md"
  echo "kind=source" > "$T/.local/share/textweaver/install-manifest.txt"
  local f
  for f in install-linux.sh update.sh doctor.sh speech-check.sh convert-folder.sh README.md; do
    echo stand-in > "$T/.local/share/textweaver/scripts/$f"
  done
}

DATA_FILES="state/book.json cards/book.json recovery/draft.md logs/live.txt components/voice/voice.bin recent.json library.json stats.json cw-practice.json references.json"

make_data() {
  local f
  for f in $DATA_FILES; do
    mkdir -p "$(dirname "$T/.local/share/textweaver/$f")"
    echo "sample data" > "$T/.local/share/textweaver/$f"
  done
}

run_uninstall() {
  HOME="$T" XDG_DATA_HOME="" SHELL=/bin/sh bash "$INSTALLER" --yes --uninstall > "$T/uninstall.txt" 2>&1 \
    || fail "the uninstall ended with an error (case: $1)"
}

# Case 1: the data folder holds the user's data.
T="$(mktemp -d)"
make_install
make_data
run_uninstall "with data"
for f in $DATA_FILES; do
  must_exist "$T/.local/share/textweaver/$f"
done
must_be_gone "$T/.local/lib/textweaver"
must_be_gone "$T/.local/share/doc/textweaver"
must_be_gone "$T/.local/share/textweaver/install-manifest.txt"
must_be_gone "$T/.local/share/textweaver/scripts"
if ! grep -qF "Keeping $T/.local/share/textweaver" "$T/uninstall.txt"; then
  fail "the uninstall did not say that it keeps the data folder"
fi
rm -rf "$T"

# Case 2: a file of the user's own in the scripts folder stays too.
T="$(mktemp -d)"
make_install
echo mine > "$T/.local/share/textweaver/scripts/my-own.sh"
run_uninstall "own script"
must_exist "$T/.local/share/textweaver/scripts/my-own.sh"
must_be_gone "$T/.local/share/textweaver/scripts/update.sh"
rm -rf "$T"

# Case 3: no data. The installer's folder goes away completely.
T="$(mktemp -d)"
make_install
run_uninstall "no data"
must_be_gone "$T/.local/share/textweaver"
must_be_gone "$T/.local/lib/textweaver"
rm -rf "$T"

if [ "$FAILED" = 1 ]; then
  echo "Fail: uninstall does not keep the user's data."
  exit 1
fi
echo "Pass: uninstall keeps the user's data and removes the installer's files."
