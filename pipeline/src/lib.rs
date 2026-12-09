//! Offline pipeline: PGN games -> first position with at most N pieces -> tablebase result ->
//! equivalence classes (piece set, tablebase result, discrete feature vector) -> JSON shards.

pub mod pgn;

use endgames_core::{
    canonicalize_fen, coarse, features, patterns, Coarse, Found, Pattern, Pos, COARSE_NAMES,
    FEATURE_VERSION,
};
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

    /// Like [`Oracle::wdl`] for a position that need not directly follow a capture or pawn move
    /// (`after_zeroing` says whether it does). `None` when the tables cannot answer exactly.
    fn wdl_in_play(&self, pos: &Chess, after_zeroing: bool) -> Option<Wdl3> {
        let _ = after_zeroing;
        self.wdl(pos)
    }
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

    fn wdl_in_play(&self, pos: &Chess, after_zeroing: bool) -> Option<Wdl3> {
        if after_zeroing {
            return self.wdl(pos);
        }
        // Without knowing the previous move the WDL tables alone can be ambiguous. "Maybe win"
        // and "maybe loss" could be a win or loss or a cursed/blessed one (a draw for us), so
        // those positions are skipped rather than guessed.
        use shakmaty_syzygy::AmbiguousWdl as A;
        match self.0.probe_wdl(pos).ok()? {
            A::Loss => Some(0),
            A::Win => Some(2),
            A::BlessedLoss | A::Draw | A::CursedWin => Some(1),
            A::MaybeLoss | A::MaybeWin => None,
        }
    }
}

/// The position in the form `endgames-core` works with (squares `rank * 8 + file`).
fn to_core(pos: &Chess) -> Pos {
    let mut sq = [0u8; 64];
    for s in shakmaty::Square::ALL {
        if let Some(p) = pos.board().piece_at(s) {
            sq[usize::from(s)] = p.role as u8
                + if p.color == shakmaty::Color::Black {
                    8
                } else {
                    0
                };
        }
    }
    Pos {
        sq,
        white_to_move: pos.turn() == shakmaty::Color::White,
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
    /// The rest of the game from `fen` to its end, in move notation with move numbers, annotation
    /// glyphs and human commentary, ending with the result (see [`continuation`]).
    pub moves: String,
}

/// The game from ply `from` (plies already played) to the end as text, e.g.
/// `74... Kg7 75. Rd8?! {a slip} 1-0`. Annotation glyphs and plain commentary are kept; the
/// machine tags that Lichess writes in comments (`[%clk ...]`, `[%eval ...]`) are left out
/// because they are noise here and would dominate the size of the data.
pub fn continuation(game: &Game, from: usize) -> String {
    let mut out = String::new();
    for (i, m) in game.moves.iter().enumerate().skip(from) {
        if !out.is_empty() {
            out.push(' ');
        }
        if i % 2 == 0 {
            out.push_str(&format!("{}. ", i / 2 + 1));
        } else if i == from {
            out.push_str(&format!("{}... ", i / 2 + 1));
        }
        out.push_str(&m.san);
        out.push_str(&m.glyph);
        let text = plain_comment(&m.comment);
        if !text.is_empty() {
            out.push_str(&format!(" {{{text}}}"));
        }
    }
    if !game.result.is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&game.result);
    }
    out
}

/// A PGN comment without its `[%command ...]` tags.
fn plain_comment(comment: &str) -> String {
    let mut text = String::new();
    let mut rest = comment;
    while let Some(i) = rest.find("[%") {
        text.push_str(&rest[..i]);
        rest = match rest[i..].find(']') {
            Some(j) => &rest[i + j + 1..],
            None => "",
        };
    }
    text.push_str(rest);
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['{', '}'], "")
}

/// Examples kept per class.
pub const MAX_EXAMPLES: usize = 3;

/// Examples kept per named position.
pub const MAX_PATTERN_EXAMPLES: usize = 6;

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
    /// Extra class entries from games that played on into fewer pieces (see `file_smaller`).
    pub smaller: u64,
}

type Key = (String, usize, Coarse);

/// Why a position could not be filed.
enum Skip {
    NoResult,
    Unsupported,
    NoTablebase,
}

/// A real game that reached a named position. `tb` is the tablebase result for the side to move
/// in `fen` (like [`Example::human`]).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PatternExample {
    #[serde(flatten)]
    pub example: Example,
    pub tb: Wdl3,
}

/// What happened in the games that reached one named position, from the point of view of the
/// side with the pawn (the *attacker*): `[loss, draw, win]`.
#[derive(Debug, Default, Clone, Serialize, PartialEq, Eq)]
pub struct PatternStat {
    pub games: u32,
    /// Tablebase results. If the textbook verdict is right, nearly all land on one entry.
    pub tb: [u32; 3],
    /// How the games actually ended.
    pub human: [u32; 3],
    /// Games with a `?` or `??` move after the position was reached.
    pub flagged: u32,
    pub examples: Vec<PatternExample>,
}

/// A hand-picked game from chess history whose endgame is in the library. These games are shown,
/// not counted: a curated list is not a sample, so it never enters the class statistics.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LibraryGame {
    #[serde(flatten)]
    pub example: Example,
    /// Piece set and coarse class key of the endgame position, so the page can compare the game
    /// with the class it belongs to.
    pub signature: String,
    pub coarse: Coarse,
    /// Tablebase result for the side to move in the position (0 loss, 1 draw, 2 win).
    pub tb: Wdl3,
    /// `[Date]` as written in the source, e.g. `1927.09.17` or `1927.??.??`.
    pub date: String,
    /// Why the game is in the library (empty if the source gave no note).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The same game again, from a later position with fewer pieces than its first library entry.
    /// Such an entry is used to find games for smaller piece sets and is not listed on its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
}

/// The library record for the position after `ply` plies of `game`.
fn library_entry(
    game: &Game,
    pos: &Chess,
    ply: usize,
    oracle: &dyn Oracle,
    later: bool,
) -> Result<LibraryGame, String> {
    let human = human_result(&game.result, pos.turn() == shakmaty::Color::White)
        .ok_or("no result (1-0, 0-1 or 1/2-1/2)")?;
    let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    let canon = canonicalize_fen(&fen)
        .map_err(|_| "castling rights remain in the endgame position".to_string())?;
    let tb = oracle
        .wdl(pos)
        .ok_or("the tablebase has no result for the position")?;
    Ok(LibraryGame {
        example: Example {
            url: game.url.clone(),
            white: game.white.clone(),
            black: game.black.clone(),
            event: game.event.clone(),
            fen,
            human,
            entry: ply,
            flagged: game.moves[ply..].iter().any(|m| m.is_error()),
            moves: continuation(game, ply),
        },
        signature: canon.signature.clone(),
        coarse: coarse(&features(&canon)),
        tb,
        date: game.date.clone(),
        note: game.note.clone(),
        later,
    })
}

#[derive(Default)]
pub struct Builder {
    classes: BTreeMap<Key, Class>,
    patterns: BTreeMap<Pattern, PatternStat>,
    library: Vec<LibraryGame>,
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
        let entry_pos = pos.clone();
        match self.file(game, &pos, entry, oracle) {
            Ok(()) => {}
            Err(Skip::NoResult) => return self.stats.no_result += 1,
            Err(Skip::Unsupported) => return self.stats.unsupported += 1,
            Err(Skip::NoTablebase) => return self.stats.no_tablebase += 1,
        }
        self.file_smaller(game, &entry_pos, entry, oracle);
        self.scan_patterns(game, &entry_pos, entry, oracle);
        self.stats.kept += 1;
    }

    /// File the position after `ply` plies in its class, with how the game ended and the rest of
    /// the game as an example.
    fn file(
        &mut self,
        game: &Game,
        pos: &Chess,
        ply: usize,
        oracle: &dyn Oracle,
    ) -> Result<(), Skip> {
        let stm_white = pos.turn() == shakmaty::Color::White;
        let human = human_result(&game.result, stm_white).ok_or(Skip::NoResult)?;
        let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
        // The core requires no castling rights; shakmaty prints them if still present.
        let canon = canonicalize_fen(&fen).map_err(|_| Skip::Unsupported)?;
        let tb = oracle.wdl(pos).ok_or(Skip::NoTablebase)?;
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
        let flagged = game.moves[ply..].iter().any(|m| m.is_error());
        class.flagged += u32::from(flagged);
        let example = Example {
            url: game.url.clone(),
            white: game.white.clone(),
            black: game.black.clone(),
            event: game.event.clone(),
            fen,
            human,
            entry: ply,
            flagged,
            moves: continuation(game, ply),
        };
        class.examples.push(example);
        let tb = class.tb;
        class
            .examples
            .sort_by(|a, b| a.priority(tb).cmp(&b.priority(tb)));
        class.examples.truncate(MAX_EXAMPLES);
        Ok(())
    }

    /// A game that is at its entry position with, say, five pieces usually plays on into four
    /// and three. File it again at the first position with each smaller piece count (three at
    /// the least), so that a king and pawn ending, a bishop ending or a rook against a pawn has
    /// real games too. Only a capture lowers the count, so the tablebase probe is exact.
    fn file_smaller(&mut self, game: &Game, entry_pos: &Chess, entry: usize, oracle: &dyn Oracle) {
        let mut pos = entry_pos.clone();
        let mut least = pos.board().occupied().count();
        for (i, m) in game.moves.iter().enumerate().skip(entry) {
            let Some(mv) = m.san.parse::<San>().ok().and_then(|s| s.to_move(&pos).ok()) else {
                break;
            };
            pos.play_unchecked(mv);
            let n = pos.board().occupied().count();
            if n < least {
                least = n;
                if n >= 3 && self.file(game, &pos, i + 1, oracle).is_ok() {
                    self.stats.smaller += 1;
                }
            }
        }
    }

    /// Add a curated historic game to the library. Unlike [`Builder::add`] this changes no class
    /// statistics, and it says why a game was left out instead of dropping it silently.
    pub fn add_library(
        &mut self,
        game: &Game,
        oracle: &dyn Oracle,
        max_pieces: u32,
    ) -> Result<(), String> {
        if game.non_standard {
            return Err("not a standard game from the standard start position".into());
        }
        // A curated game must replay in full: a typo in the source would otherwise look like
        // "never reaches the piece limit".
        let mut replay = Chess::default();
        let mut least = replay.board().occupied().count();
        for (i, m) in game.moves.iter().enumerate() {
            let mv = m
                .san
                .parse::<San>()
                .ok()
                .and_then(|s| s.to_move(&replay).ok());
            let Some(mv) = mv else {
                return Err(format!(
                    "illegal or unreadable move {} ({})",
                    i / 2 + 1,
                    m.san
                ));
            };
            replay.play_unchecked(mv);
            least = least.min(replay.board().occupied().count());
        }
        let (pos, entry) = first_endgame(game, max_pieces).ok_or_else(|| {
            format!("the game never gets down to {max_pieces} pieces (fewest: {least})")
        })?;
        let entry_game = library_entry(game, &pos, entry, oracle, false)?;
        let same = |g: &LibraryGame| {
            !g.later
                && g.example.white == entry_game.example.white
                && g.example.black == entry_game.example.black
                && g.date == entry_game.date
                && g.example.fen == entry_game.example.fen
        };
        if self.library.iter().any(same) {
            return Err("already in the library (same players, date and position)".into());
        }
        self.library.push(entry_game);
        // Like `file_smaller`: the same game again at each smaller piece count, so the page can
        // offer it for a king and pawn ending too. These are marked `later` and not listed.
        let mut at = pos.clone();
        let mut least = at.board().occupied().count();
        for (i, m) in game.moves.iter().enumerate().skip(entry) {
            let Some(mv) = m.san.parse::<San>().ok().and_then(|s| s.to_move(&at).ok()) else {
                break;
            };
            at.play_unchecked(mv);
            let n = at.board().occupied().count();
            if n < least {
                least = n;
                if n >= 3 {
                    if let Ok(g) = library_entry(game, &at, i + 1, oracle, true) {
                        self.library.push(g);
                    }
                }
            }
        }
        self.library.sort_by(|a, b| {
            (&a.date, &a.example.url, &a.example.fen).cmp(&(
                &b.date,
                &b.example.url,
                &b.example.fen,
            ))
        });
        Ok(())
    }

    /// The games added with [`Builder::add_library`], oldest first, including the extra entries
    /// for smaller piece counts (see [`LibraryGame::later`]).
    pub fn library(&self) -> &[LibraryGame] {
        &self.library
    }

    /// How many games the library holds (each counted once).
    pub fn library_games(&self) -> usize {
        self.library.iter().filter(|g| !g.later).count()
    }

    /// Replay the endgame and count the game under each named position it reaches, once per
    /// position: the first time the game gets there, with the tablebase result at that moment.
    fn scan_patterns(&mut self, game: &Game, entry_pos: &Chess, entry: usize, oracle: &dyn Oracle) {
        let mut seen: Vec<Pattern> = Vec::new();
        let mut pos = entry_pos.clone();
        let mut ply = entry;
        let mut zeroing = true; // the entry position directly follows a capture
        loop {
            let found: Vec<_> = patterns(&to_core(&pos))
                .into_iter()
                .filter(|f| !seen.contains(&f.pattern))
                .collect();
            if !found.is_empty() {
                let stm_white = pos.turn() == shakmaty::Color::White;
                if let (Some(human), Some(tb)) = (
                    human_result(&game.result, stm_white),
                    oracle.wdl_in_play(&pos, zeroing),
                ) {
                    let example = Example {
                        url: game.url.clone(),
                        white: game.white.clone(),
                        black: game.black.clone(),
                        event: game.event.clone(),
                        fen: Fen::from_position(&pos, EnPassantMode::Legal).to_string(),
                        human,
                        entry: ply,
                        flagged: game.moves[ply..].iter().any(|m| m.is_error()),
                        moves: continuation(game, ply),
                    };
                    for f in found {
                        seen.push(f.pattern);
                        self.record(f, stm_white, example.clone(), tb);
                    }
                }
            }
            let Some(m) = game.moves.get(ply) else { break };
            let Some(mv) = m.san.parse::<San>().ok().and_then(|s| s.to_move(&pos).ok()) else {
                break;
            };
            zeroing = mv.is_zeroing();
            pos.play_unchecked(mv);
            ply += 1;
        }
    }

    /// Add one game to a named position's statistics. Results arrive from the side to move;
    /// the statistics are from the point of view of the side with the pawn.
    fn record(&mut self, found: Found, white_to_move: bool, example: Example, tb: Wdl3) {
        let stm_is_attacker = white_to_move != found.attacker_black;
        let rel = |x: Wdl3| if stm_is_attacker { x } else { 2 - x };
        let stat = self.patterns.entry(found.pattern).or_default();
        stat.games += 1;
        stat.tb[rel(tb)] += 1;
        stat.human[rel(example.human)] += 1;
        stat.flagged += u32::from(example.flagged);
        stat.examples.push(PatternExample { example, tb });
        stat.examples
            .sort_by(|a, b| a.example.priority(a.tb).cmp(&b.example.priority(b.tb)));
        stat.examples.truncate(MAX_PATTERN_EXAMPLES);
    }

    /// Statistics per named position (patterns nobody reached are absent).
    pub fn pattern_stats(&self) -> &BTreeMap<Pattern, PatternStat> {
        &self.patterns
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
            distinct_games: self.stats.kept,
            shards: entries,
            library: (!self.library.is_empty()).then(|| ManifestLibrary {
                file: "library.json".into(),
                games: self.library_games(),
            }),
            patterns: Pattern::ALL
                .iter()
                .map(|&p| {
                    let stat = self.patterns.get(&p).cloned().unwrap_or_default();
                    let agree = stat.tb[p.expected()] as f64 / f64::from(stat.games.max(1));
                    ManifestPattern {
                        name: p.name(),
                        expected: p.expected(),
                        tb_agreement: (agree * 1000.0).round() / 1000.0,
                        stat,
                    }
                })
                .collect(),
        };
        if !self.library.is_empty() {
            let lib = Library {
                feature_version: format!("{FEATURE_VERSION:016x}"),
                games: &self.library,
            };
            std::fs::write(out.join("library.json"), serde_json::to_vec(&lib)?)?;
        }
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
    /// Games behind the data, each counted once. A game that plays on into fewer pieces is also
    /// filed under those smaller piece sets, so the shards' `games` add up to more than this.
    distinct_games: u64,
    shards: Vec<ManifestShard>,
    /// Named positions (Lucena, Philidor, Vančura): how often the tablebase agrees with the
    /// textbook verdict, and how players fared. Optional for readers: older data has none.
    patterns: Vec<ManifestPattern>,
    /// Curated games from chess history, in their own file. Absent when there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    library: Option<ManifestLibrary>,
}

#[derive(Serialize)]
struct ManifestLibrary {
    file: String,
    games: usize,
}

#[derive(Serialize)]
struct Library<'a> {
    feature_version: String,
    games: &'a [LibraryGame],
}

#[derive(Serialize)]
struct ManifestPattern {
    name: &'static str,
    /// Textbook result for the side with the pawn: 0 loss, 1 draw, 2 win.
    expected: usize,
    /// Share of games whose tablebase result is the textbook one (1.0 = detector and theory agree).
    tb_agreement: f64,
    #[serde(flatten)]
    stat: PatternStat,
}

// `CastlingMode` is re-exported for callers that build positions from FEN.
#[allow(unused_imports)]
use CastlingMode as _;

#[cfg(test)]
mod tests {
    #[test]
    fn continuation_numbers_moves_and_keeps_glyphs_and_commentary() {
        let mv = |san: &str, glyph: &str, comment: &str| pgn::MoveRec {
            san: san.into(),
            glyph: glyph.into(),
            comment: comment.into(),
        };
        let game = Game {
            result: "0-1".into(),
            moves: vec![
                mv("e4", "", "[%clk 0:03:00]"),
                mv("e5", "", ""),
                mv("Rd8", "?!", "[%eval 0.3] a slip [%clk 0:01:00]"),
                mv("Kg7", "", ""),
                mv("Rd7", "??", "{odd}"),
            ],
            ..Game::default()
        };
        // From black's move: the number carries three dots; clock and eval tags are left out.
        assert_eq!(continuation(&game, 3), "2... Kg7 3. Rd7?? {odd} 0-1");
        assert_eq!(
            continuation(&game, 2),
            "2. Rd8?! {a slip} Kg7 3. Rd7?? {odd} 0-1"
        );
        // Past the end: only the result.
        assert_eq!(continuation(&game, 5), "0-1");
    }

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
    fn library_games_are_kept_apart_from_the_class_statistics() {
        let mut g = game("1/2-1/2", &NO_CASTLE);
        g.white = "Lasker".into();
        g.black = "Capablanca".into();
        g.date = "1914.04.21".into();
        g.note = "a note".into();
        g.url = "https://example.org/game".into();
        let mut b = Builder::default();
        // 31 pieces after the last capture: a limit of 31 makes that position the entry.
        b.add_library(&g, &Fixed(Some(1)), 31).unwrap();
        assert_eq!(b.library().len(), 1);
        let lg = &b.library()[0];
        assert_eq!((lg.tb, lg.example.human, lg.example.entry), (1, 1, 9));
        assert_eq!(
            (lg.date.as_str(), lg.note.as_str()),
            ("1914.04.21", "a note")
        );
        // No class statistics were touched.
        assert!(b.shards().is_empty());
        assert_eq!(b.stats.games, 0);
        // A game that plays on into fewer pieces is also kept at those, but listed once.
        let mut longer = NO_CASTLE.to_vec();
        longer.extend(["Nxe4", "Nxf7"]);
        let mut gl = game("1/2-1/2", &longer);
        gl.white = "A".into();
        gl.black = "B".into();
        let mut lib = Builder::default();
        lib.add_library(&gl, &Fixed(Some(1)), 31).unwrap();
        assert_eq!((lib.library().len(), lib.library_games()), (3, 1));
        assert_eq!(lib.library().iter().filter(|g| g.later).count(), 2);
        // The same game again is refused, with a reason.
        assert!(b
            .add_library(&g, &Fixed(Some(1)), 31)
            .unwrap_err()
            .contains("already"));
        // So are a game that never gets there and one without a result.
        assert!(b.add_library(&g, &Fixed(Some(1)), 5).is_err());
        let mut open = g.clone();
        open.result = "*".into();
        open.date = "1914.04.22".into();
        assert!(b
            .add_library(&open, &Fixed(Some(1)), 31)
            .unwrap_err()
            .contains("result"));
        assert!(b.add_library(&g, &Fixed(None), 31).is_err());
    }

    #[test]
    fn a_game_is_filed_again_at_each_smaller_piece_count() {
        // After 9 plies there are 31 pieces (the entry); the next three captures leave 30, 29, 28.
        let mut moves = NO_CASTLE.to_vec();
        moves.extend(["Nxe4", "Nxf7", "Kxf7"]);
        let g = game("1/2-1/2", &moves);
        let mut b = Builder::default();
        let opt = Options {
            max_pieces: 31,
            min_elo: 0,
            require_clock: false,
        };
        b.add(&g, &Fixed(Some(1)), &opt);
        // One game, but a class for each of 31, 30, 29 and 28 pieces.
        assert_eq!(b.stats.kept, 1);
        assert_eq!(b.stats.smaller, 3);
        let counts: Vec<usize> = b
            .shards()
            .keys()
            .map(|sig| sig.chars().filter(|c| c.is_ascii_uppercase()).count())
            .collect();
        assert_eq!(counts.len(), 4);
        // The example of each class starts where that class begins.
        let mut entries: Vec<usize> = b
            .shards()
            .values()
            .flat_map(|cs| cs.iter().flat_map(|c| c.examples.iter().map(|e| e.entry)))
            .collect();
        entries.sort();
        assert_eq!(entries, vec![9, 10, 11, 12]);
        // A game that has no smaller count adds nothing extra.
        let mut c = Builder::default();
        c.add(&game("1/2-1/2", &NO_CASTLE), &Fixed(Some(1)), &opt);
        assert_eq!((c.stats.kept, c.stats.smaller), (1, 0));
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
    fn named_positions_are_counted_from_the_pawn_side() {
        let ex = |fen: &str, human: Wdl3| Example {
            url: String::new(),
            white: String::new(),
            black: String::new(),
            event: String::new(),
            fen: fen.to_string(),
            human,
            entry: 0,
            flagged: false,
            moves: String::new(),
        };
        let lucena_w = "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1"; // attacker (White) to move
        let lucena_b = "1K1k4/1P6/8/8/8/8/r7/2R5 b - - 0 1"; // defender to move
        let mut b = Builder::default();
        let tally = |b: &mut Builder, e: Example, tb: Wdl3| {
            let pos = Pos::from_fen(&e.fen).unwrap();
            for f in patterns(&pos) {
                b.record(f, pos.white_to_move, e.clone(), tb);
            }
        };
        // Attacker to move: tablebase win (2), the attacker won (2).
        tally(&mut b, ex(lucena_w, 2), 2);
        // Defender to move: its tablebase result is a loss (0) and it drew (1): the attacker
        // was promised a win but only drew.
        tally(&mut b, ex(lucena_b, 1), 0);
        // Not a named position: ignored.
        tally(&mut b, ex("8/5k2/8/8/3K4/8/4PP2/8 w - - 0 1", 2), 2);
        let s = &b.pattern_stats()[&Pattern::Lucena];
        assert_eq!((s.games, s.tb, s.human), (2, [0, 0, 2], [0, 1, 1]));
        assert_eq!(b.pattern_stats().len(), 1);

        let dir =
            std::env::temp_dir().join(format!("endgames-pipeline-pat-{}", std::process::id()));
        b.write(&dir, &["t".into()], 5).unwrap();
        let m: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        let pats = m["patterns"].as_array().unwrap();
        assert_eq!(pats.len(), 7); // all known patterns are listed, even with no games
        assert_eq!(pats[0]["name"], "lucena");
        assert_eq!(pats[0]["expected"], 2);
        assert_eq!(pats[0]["tb_agreement"], 1.0);
        assert_eq!(pats[0]["games"], 2);
        assert!(pats[0]["examples"][0]["tb"].as_u64().is_some());
        assert_eq!(pats[1]["games"], 0);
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
