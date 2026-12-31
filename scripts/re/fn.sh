#!/bin/sh
# usage: scripts/re/fn.sh 00491ba0 [...] ; prints functions from the full decompile, minus declarations and SEH noise
cd "$(dirname "$0")/../.." || exit 1
for a in "$@"; do
  L=$(awk -F'\t' -v a="$a" '$1==a{print $3","$4"p"}' local/re/functions.tsv)
  [ -n "$L" ] || { echo "no $a" >&2; continue; }
  echo "@@ $a $(awk -F'\t' -v a="$a" '$1==a{print $5}' local/re/functions.tsv)"
  sed -n "$L" assets/decompile/w2.exe.c | grep -vE '^$|ExceptionList|puStack_c|^  (undefined|int|uint|char|short|ushort|byte|void)[a-z0-9_ ]* \**[a-zA-Z_0-9]+( \[[0-9]+\])?;$'
done
