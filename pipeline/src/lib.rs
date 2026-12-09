//! Offline pipeline: PGN games -> first position with at most N pieces -> tablebase result ->
//! equivalence classes (piece set, tablebase result, discrete feature vector) -> JSON shards.

pub mod pgn;

use endgames_core::{canonicalize_fen, coarse, features, Coarse, COARSE_NAMES, FEATURE_VERSION};
use pgn::Game;
use serde::Serialize;
use shakmaty::{fen::Fen, san::San, CastlingMode, Chess, EnPassantMode, Position};
use std::collections::BTreeMap;
use std::path::Path;

/// Result of a game or a tablebase probe from the side to move's point of view:
/// 0 = loss, 1 = draw, 2 = win. Cursed wins and blessed losses count as draws.
pub type Wdl3 = usize;

/// Source of exact tablebase results.
pub trait Oracle {
    /// Result for the side to move, or `None` when no table covers the position.
    fn wdl(&self, pos: &Chess) -> Option<Wdl3>;
}

/// Syzygy tables on disk.
pub struct Syzygy(pub shakmaty_syzygy::Tablebase<Chess>);

impl Syzygy {
    /// Load tables from one or more directories (e.g. `3-4-5-wdl` and `6-wdl`).
    pub fn open(dirs: &[std::path::PathBuf]) -> std::io::Result<Self> {
        let mut tb = shakmaty_syzygy::Tablebase::new();
        for dir in dirs {
            let n = tb.add_directory(dir)?;
            eprintln!("loaded {n} Syzygy tables from {}", dir.display());
        }
        Ok(Syzygy(tb))
    }
}

impl Oracle for Syzygy {
    fn wdl(&self, pos: &Chess) -> Option<Wdl3> {
        use shakmaty_syzygy::Wdl;
        // Exact with WDL tables alone: the position directly follows a capture (a zeroing move).
        match self.0.probe_wdl_after_zeroing(pos).ok()? {
            Wdl::Loss => Some(0),
            Wdl::Win => Some(2),
            Wdl::BlessedLoss | Wdl::Draw | Wdl::CursedWin => Some(1),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub max_pieces: u32,
    pub min_elo: u32,
    pub require_clock: bool,
}

/// Replay `game` and return the first position with at most `max_pieces` pieces, together
/// with the number of moves played to reach it (so `game.moves[n..]` is the endgame).
pub fn first_endgame(game: &Game, max_pieces: u32) -> Option<(Chess, usize)> {
    let mut pos = Chess::default();
    if pos.board().occupied().count() as u32 <= max_pieces {
        return Some((pos, 0));
    }
    for (i, m) in game.moves.iter().enumerate() {
        let san: San = m.san.parse().ok()?;
        let mv = san.to_move(&pos).ok()?;
        pos.play_unchecked(mv);
        if pos.board().occupied().count() as u32 <= max_pieces {
            return Some((pos, i + 1));
        }
    }
    None
}

/// Game result from the point of view of `white` (true) or black.
fn human_result(result: &str, stm_white: bool) -> Option<Wdl3> {
    let w = match result {
        "1-0" => 2,
        "1/2-1/2" => 1,
        "0-1" => 0,
        _ => return None,
    };
    Some(if stm_white { w } else { 2 - w })
}

/// A real game that entered the endgame in this class.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Example {
    pub url: String,
    pub white: String,
    pub black: String,
    pub event: String,
    /// The position where the endgame began (the first one with few enough pieces).
    pub fen: String,
    /// How the side to move in `fen` actually scored: 0 loss, 1 draw, 2 win.
    pub human: Wdl3,
    /// Plies played before `fen`.
    pub entry: usize,
    /// A move played after `fen` carries a `?` or `??` annotation.
    pub flagged: bool,
}

/// Examples kept per class.
pub const MAX_EXAMPLES: usize = 3;

impl Example {
    /// Sort key (smaller = kept first): games where the player to move scored differently from
    /// the tablebase come first, then games with a flagged mistake; ties break on URL and FEN so
    /// the selection does not depend on input order.
    fn priority(&self, tb: Wdl3) -> (bool, bool, &str, &str) {
        (self.human == tb, !self.flagged, &self.url, &self.fen)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Class {
    /// Coarse class key (see `endgames_core::coarse`); index 0 is the side to move.
    pub coarse: Coarse,
    /// Tablebase result for the side to move: 0 loss, 1 draw, 2 win.
    pub tb: Wdl3,
    pub games: u32,
    /// Human results for the side to move: `[losses, draws, wins]`.
    pub human: [u32; 3],
    /// Games in which any move played after entering the endgame is annotated `?` or `??`.
    pub flagged: u32,
    pub example_fen: String,
    /// Up to [`MAX_EXAMPLES`] real games, most instructive first.
    pub examples: Vec<Example>,
}

#[derive(Debug, Default)]
pub struct Stats {
    pub games: u64,
    pub filtered: u64,
    pub no_endgame: u64,
    pub no_result: u64,
    pub unsupported: u64,
    pub non_standard: u64,
    pub no_tablebase: u64,
    pub kept: u64,
}

type Key = (String, usize, Coarse);

#[derive(Default)]
pub struct Builder {
    classes: BTreeMap<Key, Class>,
    pub stats: Stats,
}

impl Builder {
    pub fn add(&mut self, game: &Game, oracle: &dyn Oracle, opt: &Options) {
        self.stats.games += 1;
        if game.non_standard {
            self.stats.non_standard += 1;
            return;
        }
        let elo_ok = game.white_elo.unwrap_or(0) >= opt.min_elo
            && game.black_elo.unwrap_or(0) >= opt.min_elo;
        if !elo_ok || (opt.require_clock && !game.has_clock) {
            self.stats.filtered += 1;
            return;
        }
        let Some((pos, entry)) = first_endgame(game, opt.max_pieces) else {
            self.stats.no_endgame += 1;
            return;
        };
        let stm_white = pos.turn() == shakmaty::Color::White;
        let Some(human) = human_result(&game.result, stm_white) else {
            self.stats.no_result += 1;
            return;
        };
        let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
        // The core requires no castling rights; shakmaty prints them if still present.
        let Ok(canon) = canonicalize_fen(&fen) else {
            self.stats.unsupported += 1;
            return;
        };
        let Some(tb) = oracle.wdl(&pos) else {
            self.stats.no_tablebase += 1;
            return;
        };
        // Colour swap keeps the side-to-move player the same, so stm-relative results
        // for both the human result and the tablebase need no adjustment.
        let f = coarse(&features(&canon));
        let class = self
            .classes
            .entry((canon.signature.clone(), tb, f))
            .or_insert_with(|| Class {
                coarse: f,
                tb,
                games: 0,
                human: [0; 3],
                flagged: 0,
                example_fen: fen.clone(),
                examples: Vec::new(),
            });
        class.games += 1;
        class.human[human] += 1;
        let flagged = game.moves[entry..].iter().any(|m| m.is_error());
        class.flagged += u32::from(flagged);
        class.examples.push(Example {
            url: game.url.clone(),
            white: game.white.clone(),
            black: game.black.clone(),
            event: game.event.clone(),
            fen,
            human,
            entry,
            flagged,
        });
        let tb = class.tb;
        class
            .examples
            .sort_by(|a, b| a.priority(tb).cmp(&b.priority(tb)));
        class.examples.truncate(MAX_EXAMPLES);
        self.stats.kept += 1;
    }

    pub fn shards(&self) -> BTreeMap<&str, Vec<&Class>> {
        let mut m: BTreeMap<&str, Vec<&Class>> = BTreeMap::new();
        for ((sig, _, _), c) in &self.classes {
            m.entry(sig.as_str()).or_default().push(c);
        }
        m
    }

    /// Write `shards/<signature>.json` and `manifest.json` into `out`.
    pub fn write(&self, out: &Path, sources: &[String], max_pieces: u32) -> std::io::Result<()> {
        let dir = out.join("shards");
        std::fs::create_dir_all(&dir)?;
        let mut entries = Vec::new();
        for (sig, classes) in self.shards() {
            let file = format!("{sig}.json");
            let shard = Shard {
                feature_version: format!("{FEATURE_VERSION:016x}"),
                signature: sig,
                classes: &classes,
            };
            std::fs::write(dir.join(&file), serde_json::to_vec(&shard)?)?;
            entries.push(ManifestShard::summarise(
                sig,
                format!("shards/{file}"),
                &classes,
            ));
        }
        let manifest = Manifest {
            feature_version: format!("{FEATURE_VERSION:016x}"),
            coarse_names: &COARSE_NAMES,
            result_encoding:
                "0=loss 1=draw 2=win, side-to-move relative; cursed/blessed count as draw",
            data_license: "CC BY-SA 4.0 (derived from Lichess broadcast games)",
            format: DATA_FORMAT,
            max_pieces,
            sources,
            shards: entries,
        };
        std::fs::write(
            out.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(())
    }
}

#[derive(Serialize)]
struct Shard<'a> {
    feature_version: String,
    signature: &'a str,
    classes: &'a [&'a Class],
}

/// Layout version written to the manifest. 2 = coarse classes with example games.
pub const DATA_FORMAT: u32 = 2;

#[derive(Serialize)]
struct ManifestShard {
    signature: String,
    file: String,
    classes: usize,
    games: u64,
    /// Position of the largest class, for a thumbnail.
    example_fen: String,
    /// Average score (0 loss, 0.5 draw, 1 win) the tablebase promised the side to move.
    tb_score: f64,
    /// Average score the side to move actually got.
    human_score: f64,
    /// Games with a `?` or `??` move after the endgame began.
    flagged: u64,
}

impl ManifestShard {
    fn summarise(sig: &str, file: String, classes: &[&Class]) -> Self {
        let games: u64 = classes.iter().map(|c| c.games as u64).sum();
        let n = games.max(1) as f64;
        let tb: f64 = classes
            .iter()
            .map(|c| c.games as f64 * c.tb as f64 / 2.0)
            .sum();
        let human: f64 = classes
            .iter()
            .map(|c| (c.human[1] as f64 * 0.5) + c.human[2] as f64)
            .sum();
        let round = |x: f64| (x * 1000.0).round() / 1000.0;
        // Largest class; ties broken on the key so the output is stable.
        let biggest = classes
            .iter()
            .max_by(|a, b| {
                a.games
                    .cmp(&b.games)
                    .then_with(|| b.coarse.cmp(&a.coarse))
                    .then_with(|| b.tb.cmp(&a.tb))
            })
            .map(|c| c.example_fen.clone())
            .unwrap_or_default();
        ManifestShard {
            signature: sig.to_string(),
            file,
            classes: classes.len(),
            games,
            example_fen: biggest,
            tb_score: round(tb / n),
            human_score: round(human / n),
            flagged: classes.iter().map(|c| c.flagged as u64).sum(),
        }
    }
}

#[derive(Serialize)]
struct Manifest<'a> {
    feature_version: String,
    /// Names of the entries of each class's `coarse` array.
    coarse_names: &'a [&'a str],
    result_encoding: &'a str,
    data_license: &'a str,
    /// Layout version of manifest and shards; the page refuses data it does not know.
    format: u32,
    /// Positions have at most this many pieces.
    max_pieces: u32,
    sources: &'a [String],
    shards: Vec<ManifestShard>,
}

// `CastlingMode` is re-exported for callers that build positions from FEN.
#[allow(unused_imports)]
use CastlingMode as _;

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Option<Wdl3>);
    impl Oracle for Fixed {
        fn wdl(&self, _: &Chess) -> Option<Wdl3> {
            self.0
        }
    }

    /// Both kings have moved (no castling rights); the last move is a capture (31 pieces left).
    const NO_CASTLE: [&str; 9] = ["e4", "e5", "Ke2", "Ke7", "Ke1", "Ke8", "Nf3", "Nf6", "Nxe5"];

    fn game(result: &str, moves: &[&str]) -> Game {
        Game {
            white_elo: Some(2600),
            black_elo: Some(2600),
            result: result.into(),
            moves: moves
                .iter()
                .map(|s| {
                    // Allow glyphs in test input: "Nf3?" -> san "Nf3", glyph "?".
                    let san = s.trim_end_matches(['!', '?']);
                    crate::pgn::MoveRec {
                        san: san.to_string(),
                        glyph: s[san.len()..].to_string(),
                        comment: String::new(),
                    }
                })
                .collect(),
            has_clock: true,
            non_standard: false,
            ..Default::default()
        }
    }

    #[test]
    fn finds_first_position_at_piece_threshold() {
        let g = game("1-0", &["e4", "d5", "exd5", "Qxd5"]);
        // 32 pieces at start, 31 after 1.e4 d5 2.exd5 (3 plies), 30 after ...Qxd5.
        let (p, n) = first_endgame(&g, 31).unwrap();
        assert_eq!(n, 3);
        assert_eq!(p.board().occupied().count(), 31);
        assert_eq!(p.turn(), shakmaty::Color::Black);
        assert!(first_endgame(&g, 20).is_none());
    }

    #[test]
    fn human_result_is_side_to_move_relative() {
        assert_eq!(human_result("1-0", true), Some(2));
        assert_eq!(human_result("1-0", false), Some(0));
        assert_eq!(human_result("1/2-1/2", false), Some(1));
        assert_eq!(human_result("*", true), None);
    }

    #[test]
    fn aggregates_and_counts_skips() {
        let opt = Options {
            max_pieces: 31,
            min_elo: 2500,
            require_clock: false,
        };
        let mut b = Builder::default();
        let g = game("1-0", &NO_CASTLE);
        b.add(&g, &Fixed(Some(2)), &opt);
        b.add(&g, &Fixed(Some(2)), &opt);
        b.add(&game("0-1", &NO_CASTLE), &Fixed(Some(2)), &opt);
        b.add(&g, &Fixed(None), &opt); // no table
        let mut low = g.clone();
        low.white_elo = Some(1800);
        b.add(&low, &Fixed(Some(2)), &opt); // filtered
        b.add(&game("1-0", &["e4"]), &Fixed(Some(2)), &opt); // never reaches 31 pieces
        assert_eq!(b.stats.kept, 3);
        assert_eq!(b.stats.no_tablebase, 1);
        assert_eq!(b.stats.filtered, 1);
        assert_eq!(b.stats.no_endgame, 1);
        // Black to move in all three; two white wins (stm loses), one black win (stm wins).
        let shards = b.shards();
        assert_eq!(shards.len(), 1);
        let class = shards.values().next().unwrap()[0];
        assert_eq!(class.games, 3);
        assert_eq!(class.human, [2, 0, 1]);
    }

    #[test]
    fn counts_games_with_errors_after_entering_the_endgame() {
        let opt = Options {
            max_pieces: 31,
            min_elo: 0,
            require_clock: false,
        };
        let mut b = Builder::default();
        let mut quiet = NO_CASTLE.to_vec();
        let mut early = NO_CASTLE.to_vec();
        early[2] = "Ke2?"; // mistake before the endgame starts: not counted
        let mut late = NO_CASTLE.to_vec();
        late.extend(["Kd7?", "Nxd7??"]); // after entry: counted
        quiet.push("Kd7");
        for m in [quiet, early, late] {
            b.add(&game("1-0", &m), &Fixed(Some(1)), &opt);
        }
        let class = b.shards().values().next().unwrap()[0].clone();
        assert_eq!(class.games, 3);
        assert_eq!(class.flagged, 1);
    }

    #[test]
    fn keeps_the_most_instructive_examples_regardless_of_input_order() {
        let opt = Options {
            max_pieces: 31,
            min_elo: 0,
            require_clock: false,
        };
        let mk = |url: &str, result: &str, flag: bool| {
            let mut g = game(result, &NO_CASTLE);
            g.url = url.to_string();
            if flag {
                g.moves.push(crate::pgn::MoveRec {
                    san: "Kd7".into(),
                    glyph: "??".into(),
                    comment: String::new(),
                });
            }
            g
        };
        // Tablebase says win (2) for the side to move (Black here); "0-1" is a Black win.
        let games = [
            mk("u5", "0-1", false),     // as predicted
            mk("u4", "0-1", true),      // as predicted, flagged
            mk("u3", "1/2-1/2", false), // deviant: drew
            mk("u2", "1-0", false),     // deviant: lost
            mk("u1", "1/2-1/2", true),  // deviant and flagged
        ];
        let run = |order: &[usize]| {
            let mut b = Builder::default();
            for &i in order {
                b.add(&games[i], &Fixed(Some(2)), &opt);
            }
            b.shards().values().next().unwrap()[0]
                .examples
                .iter()
                .map(|e| e.url.clone())
                .collect::<Vec<_>>()
        };
        let a = run(&[0, 1, 2, 3, 4]);
        let b = run(&[4, 3, 2, 1, 0]);
        assert_eq!(a, b, "selection must not depend on input order");
        assert_eq!(a.len(), MAX_EXAMPLES);
        assert_eq!(a, ["u1", "u2", "u3"]); // flagged deviant, then the other deviants by URL
    }

    #[test]
    fn manifest_summarises_each_shard() {
        let opt = Options {
            max_pieces: 31,
            min_elo: 0,
            require_clock: false,
        };
        let mut b = Builder::default();
        // Black to move, tablebase win; Black wins once, draws once -> human score 0.75.
        b.add(&game("0-1", &NO_CASTLE), &Fixed(Some(2)), &opt);
        b.add(&game("1/2-1/2", &NO_CASTLE), &Fixed(Some(2)), &opt);
        let dir =
            std::env::temp_dir().join(format!("endgames-pipeline-sum-{}", std::process::id()));
        b.write(&dir, &["t".into()], 31).unwrap();
        let m: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(m["format"], 2);
        let sh = &m["shards"][0];
        assert_eq!(sh["tb_score"], 1.0);
        assert_eq!(sh["human_score"], 0.75);
        assert_eq!(sh["games"], 2);
        assert!(sh["example_fen"].as_str().unwrap().contains(' '));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn writes_manifest_and_shards() {
        let opt = Options {
            max_pieces: 31,
            min_elo: 0,
            require_clock: false,
        };
        let mut b = Builder::default();
        b.add(&game("1-0", &NO_CASTLE), &Fixed(Some(1)), &opt);
        let dir =
            std::env::temp_dir().join(format!("endgames-pipeline-test-{}", std::process::id()));
        b.write(&dir, &["test".into()], 31).unwrap();
        let m: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(m["shards"].as_array().unwrap().len(), 1);
        assert_eq!(m["feature_version"].as_str().unwrap().len(), 16);
        let file = m["shards"][0]["file"].as_str().unwrap();
        assert!(dir.join(file).exists());
        std::fs::remove_dir_all(dir).ok();
    }
}
