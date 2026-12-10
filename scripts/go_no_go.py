#!/usr/bin/env python3
"""The charter's go/no-go test: do the classes tell us more than piece set and tablebase result?

    scripts/go_no_go.py <data dir>      # a dataset with manifest.json and shards/

See "Go / no-go" in docs/CHARTER.md for the definitions; they were fixed before the first run.
"""
import json
import math
import random
import sys

MIN_GAMES, MIN_DIFF, GO_SHARE, Z = 30, 0.10, 0.20, 1.96


def wilson(k, n):
    p, z2 = k / n, Z * Z / n
    mid = (p + z2 / 2) / (1 + z2)
    half = Z / (1 + z2) * math.sqrt(p * (1 - p) / n + z2 / (4 * n))
    return mid - half, mid + half


def differs(k, n, rest_k, rest_n):
    other = rest_k / rest_n
    low, high = wilson(k, n)
    return abs(k / n - other) >= MIN_DIFF and not low <= other <= high


def strata(data):
    """(games, errors) of every class, grouped by piece set and tablebase result."""
    with open(f"{data}/manifest.json") as f:
        manifest = json.load(f)
    for entry in manifest["shards"]:
        with open(f"{data}/{entry['file']}") as f:
            classes = json.load(f)["classes"]
        for tb in range(3):
            group = [(c["games"], c["games"] - c["human"][tb]) for c in classes if c["tb"] == tb]
            if group:
                yield group


def measure(groups):
    """(games in compared classes, games in classes that differ, number compared, number differing)"""
    games = differing = classes = different = 0
    for group in groups:
        total_n = sum(n for n, _ in group)
        total_k = sum(k for _, k in group)
        for n, k in group:
            if n < MIN_GAMES or n == total_n:
                continue
            games += n
            classes += 1
            if differs(k, n, total_k - k, total_n - n):
                differing += n
                different += 1
    return games, differing, classes, different


def shuffled(groups, rng):
    """The same class sizes with the errors dealt out at random inside each stratum."""
    for group in groups:
        total_n = sum(n for n, _ in group)
        total_k = sum(k for _, k in group)
        deck = [1] * total_k + [0] * (total_n - total_k)
        rng.shuffle(deck)
        at = 0
        out = []
        for n, _ in group:
            out.append((n, sum(deck[at:at + n])))
            at += n
        yield out


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    groups = list(strata(sys.argv[1]))
    games, differing, classes, different = measure(groups)
    if not games:
        sys.exit("no class is large enough to compare")
    rng = random.Random(0)
    chance = [measure(list(shuffled(groups, rng))) for _ in range(100)]
    chance_share = max(d / g for g, d, _, _ in chance)
    share = differing / games
    print(f"compared: {classes} classes, {games} games")
    print(f"differing: {different} classes, {differing} games = {share:.1%} (go at {GO_SHARE:.0%})")
    print(f"chance alone, highest of 100 shuffles: {chance_share:.1%}")
    print("GO" if share >= GO_SHARE else "NO-GO")


if __name__ == "__main__":
    main()
