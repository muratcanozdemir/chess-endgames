#!/usr/bin/env bash
# Build the 6-piece dataset on this machine and package it for the Pages workflow. The 6-piece
# WDL tables (68 GiB) do not fit on a hosted runner, so CI downloads the result instead.
#
#   scripts/build-dataset.sh <tablebase dir> [--publish]
#
# The tables are verified first (and fetched if missing) with scripts/fetch-tables.sh.
#
# Writes dist/dataset.tar.gz and DATASET (release tag and SHA-256, to be committed). With
# --publish it also uploads the archive as a GitHub release asset.
set -euo pipefail
tb=${1:?usage: scripts/build-dataset.sh <tablebase dir> [--publish]}
months=${BROADCAST_MONTHS:-24}
min_elo=${MIN_ELO:-2000} # both players; games without a rating are left out
cd "$(dirname "$0")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/pgn" "$work/data"
# A missing or damaged table would silently drop positions, so check them all before building.
scripts/fetch-tables.sh "$tb"
curl -sSfL https://database.lichess.org/broadcast/list.txt | sort -r | head -"$months" > "$work/months.txt"
test "$(wc -l < "$work/months.txt")" -eq "$months"
(cd "$work/pgn" && xargs -n1 -P4 curl -sSfLO < ../months.txt)
first=$(tail -1 "$work/months.txt" | sed 's#.*broadcast_##; s#\.pgn\.zst##')
last=$(head -1 "$work/months.txt" | sed 's#.*broadcast_##; s#\.pgn\.zst##')

cat "$work"/pgn/*.pgn.zst | zstdcat | cargo run --release -p endgames-pipeline -- \
  --tb "$tb/3-4-5-wdl" --tb "$tb/6-wdl" --max-pieces 6 --min-elo "$min_elo" --out "$work/data" \
  --library historic/worldchamp.pgn \
  --source "Lichess broadcasts $first to $last, both players rated $min_elo+ (CC BY-SA 4.0)" 2>&1 | tee "$work/build.log" >&2
if ! grep -qE '^ +no_tablebase: 0,$' "$work/build.log"; then
  echo "some positions had no tablebase result: not publishing this dataset" >&2
  exit 1
fi

cargo build -p endgames-wasm --profile wasm --target wasm32-unknown-unknown
node tests/presets_check.mjs "$work/data"

cp DATA_LICENSE "$work/data/"
mkdir -p dist
tar -C "$work/data" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - . | gzip -9n > dist/dataset.tar.gz
sum=$(sha256sum dist/dataset.tar.gz | cut -d' ' -f1)
tag="dataset-$last-${sum:0:8}"
# The archive is reproducible, so an unchanged dataset keeps its checksum: nothing to publish.
if [ -f DATASET ] && [ "$(cat DATASET)" = "$tag $sum" ]; then
  echo "dataset unchanged: $tag"
  exit 0
fi
echo "$tag $sum" > DATASET
du -sh "$work/data" dist/dataset.tar.gz
cat DATASET

if [ "${2:-}" = "--publish" ]; then
  gh release create "$tag" dist/dataset.tar.gz --prerelease --latest=false \
    --title "Dataset $first to $last, up to 6 pieces" \
    --notes "Built with scripts/build-dataset.sh from Lichess broadcasts $first to $last, both players rated $min_elo or higher. Data licence: CC BY-SA 4.0."
fi
