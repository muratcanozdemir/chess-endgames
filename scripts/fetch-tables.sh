#!/usr/bin/env bash
# Download the Syzygy WDL tables the dataset needs and verify every file against the published
# MD5 list. Safe to rerun: verified files are skipped, partial downloads resume, and a damaged
# file is fetched again. About 68 GiB in total.
#
#   scripts/fetch-tables.sh <tablebase dir>      # fills <dir>/3-4-5-wdl and <dir>/6-wdl
set -euo pipefail
dir=${1:?usage: scripts/fetch-tables.sh <tablebase dir>}
base=https://tablebase.lichess.ovh/tables/standard

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -sSfL --retry 5 "$base/md5" -o "$work/md5"

fetch_one() { # <url> <destination> <md5>
  local url=$1 file=$2 want=$3
  if [ -f "$file" ] && echo "$want  $file" | md5sum -c --status; then return 0; fi
  for _ in 1 2 3; do
    if curl -sSfL --retry 5 --speed-limit 1000 --speed-time 120 -C - -o "$file.part" "$url"; then
      if echo "$want  $file.part" | md5sum -c --status; then
        mv "$file.part" "$file"
        echo "fetched ${file##*/}"
        return 0
      fi
      rm -f "$file.part"
    fi
  done
  echo "FAILED ${file##*/}" >&2
  return 1
}
export -f fetch_one

for set in 3-4-5-wdl:145 6-wdl:365; do
  name=${set%:*} count=${set#*:}
  mkdir -p "$dir/$name"
  curl -sSfL --retry 5 "$base/$name/" | grep -o 'href="[^"]*\.rtbw"' | sed 's/href="//;s/"//' > "$work/$name.list"
  test "$(wc -l < "$work/$name.list")" -eq "$count"
  # One "url destination md5" line per table; a table without a published sum is an error.
  awk -v base="$base/$name" -v dest="$dir/$name" '
    NR == FNR { n = $2; sub(/.*\//, "", n); sum[n] = $1; next }
    !($1 in sum) { print "no checksum for " $1 > "/dev/stderr"; exit 1 }
    { print base "/" $1, dest "/" $1, sum[$1] }
  ' "$work/md5" "$work/$name.list" > "$work/$name.jobs"
  xargs -P4 -n3 bash -c 'fetch_one "$@"' _ < "$work/$name.jobs"
  echo "$name: all $count tables present and verified"
done
