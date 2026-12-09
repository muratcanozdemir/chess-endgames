//! Minimal PGN reader: headers + SAN movetext. No external parser (and no regex).
//!
//! Commentary is kept, not discarded: every move carries its annotation glyph (`?!`, `!!`,
//! or the equivalent NAG such as `$2`) and the `{...}` comment that follows it. Only
//! variations in parentheses are skipped. The SAN text itself never contains glyphs, so it
//! can be fed straight to a SAN parser.

use std::io::BufRead;

/// One move with its commentary.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MoveRec {
    /// Clean SAN, e.g. `Nf3`.
    pub san: String,
    /// Annotation glyph: one of `!`, `!!`, `?`, `??`, `!?`, `?!`, or empty.
    pub glyph: String,
    /// Concatenated `{...}` comments after the move (e.g. `[%clk ...]`, `[%eval ...]`).
    pub comment: String,
}

impl MoveRec {
    /// A mistake or blunder (`?` or `??`).
    pub fn is_error(&self) -> bool {
        self.glyph == "?" || self.glyph == "??"
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Game {
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    /// "1-0", "0-1", "1/2-1/2" or "*".
    pub result: String,
    pub moves: Vec<MoveRec>,
    pub has_clock: bool,
    /// Player names, tournament and game URL, as given in the headers (may be empty).
    pub white: String,
    pub black: String,
    pub event: String,
    pub url: String,
    /// `[Date]` as written (`1927.09.17`, `1927.??.??`), and a free-text `[Note]`: why a game in
    /// the historic library is there.
    pub date: String,
    pub note: String,
    /// Custom start position (`[FEN]`) or a variant: replaying from the standard start would be wrong.
    pub non_standard: bool,
}

/// Standard annotation glyph for a numeric annotation glyph (NAG), if it is a move-quality one.
fn nag_glyph(nag: &str) -> &'static str {
    match nag {
        "$1" => "!",
        "$2" => "?",
        "$3" => "!!",
        "$4" => "??",
        "$5" => "!?",
        "$6" => "?!",
        _ => "",
    }
}

fn parse_movetext(movetext: &str) -> Vec<MoveRec> {
    let mut moves: Vec<MoveRec> = Vec::new();
    let mut depth = 0usize;
    let mut word = String::new();
    let mut chars = movetext.chars();

    let flush = |word: &mut String, depth: usize, moves: &mut Vec<MoveRec>| {
        if word.is_empty() {
            return;
        }
        let w = std::mem::take(word);
        if depth > 0 || matches!(w.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*") {
            return;
        }
        if w.starts_with('$') {
            let g = nag_glyph(&w);
            if let Some(last) = moves.last_mut() {
                if last.glyph.is_empty() {
                    last.glyph = g.to_string();
                }
            }
            return;
        }
        // Drop move numbers such as "12." or "12..." (possibly glued: "12.e4").
        let t = w.trim_start_matches(|c: char| c.is_ascii_digit());
        let t = t.trim_start_matches('.');
        // Split the annotation glyph from the SAN, keeping both.
        let san = t.trim_end_matches(['!', '?']);
        let glyph = &t[san.len()..];
        if !san.is_empty() {
            moves.push(MoveRec {
                san: san.to_string(),
                glyph: glyph.to_string(),
                comment: String::new(),
            });
        }
    };

    while let Some(c) = chars.next() {
        match c {
            '{' => {
                flush(&mut word, depth, &mut moves);
                let mut body = String::new();
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    body.push(c);
                }
                if depth == 0 {
                    if let Some(last) = moves.last_mut() {
                        if !last.comment.is_empty() {
                            last.comment.push(' ');
                        }
                        last.comment.push_str(body.trim());
                    }
                }
            }
            '(' => {
                flush(&mut word, depth, &mut moves);
                depth += 1;
            }
            ')' => {
                flush(&mut word, depth, &mut moves);
                depth = depth.saturating_sub(1);
            }
            c if c.is_whitespace() => flush(&mut word, depth, &mut moves),
            _ => word.push(c),
        }
    }
    flush(&mut word, depth, &mut moves);
    moves
}

fn header(line: &str) -> Option<(&str, &str)> {
    let l = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (k, v) = l.split_once(' ')?;
    Some((k, v.trim().trim_matches('"')))
}

/// Read all games from a PGN stream.
pub fn read_games<R: BufRead>(r: R) -> impl Iterator<Item = Game> {
    let mut lines = r.lines().map_while(Result::ok);
    let mut pending: Option<String> = None;
    std::iter::from_fn(move || {
        let mut g = Game::default();
        let mut text = String::new();
        let mut saw_header = false;
        let mut in_moves = false;
        while let Some(line) = pending.take().or_else(|| lines.next()) {
            let t = line.trim();
            if t.starts_with('[') {
                if in_moves {
                    pending = Some(line);
                    break;
                }
                saw_header = true;
                if let Some((k, v)) = header(t) {
                    match k {
                        "WhiteElo" => g.white_elo = v.parse().ok(),
                        "BlackElo" => g.black_elo = v.parse().ok(),
                        "Result" => g.result = v.to_string(),
                        "White" => g.white = v.to_string(),
                        "Black" => g.black = v.to_string(),
                        "BroadcastName" => g.event = v.to_string(),
                        "Event" if g.event.is_empty() => g.event = v.to_string(),
                        "GameURL" => g.url = v.to_string(),
                        // Curated games carry the page they were taken from.
                        "Source" if g.url.is_empty() => g.url = v.to_string(),
                        "Date" => g.date = v.to_string(),
                        "Note" => g.note = v.to_string(),
                        "FEN" => g.non_standard = true,
                        "Variant" if !matches!(v, "Standard" | "From Position") => {
                            g.non_standard = true
                        }
                        _ => {}
                    }
                }
            } else if !t.is_empty() {
                in_moves = true;
                text.push_str(t);
                text.push(' ');
            }
        }
        if !saw_header && text.is_empty() {
            return None;
        }
        g.moves = parse_movetext(&text);
        g.has_clock = g.moves.iter().any(|m| m.comment.contains("[%clk"));
        Some(g)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[Event "A"]
[Result "1-0"]
[WhiteElo "2650"]
[BlackElo "2601"]
[White "Alpha, A"]
[Black "Beta, B"]
[BroadcastName "Test Open 2026"]
[GameURL "https://lichess.org/broadcast/x/round-1/abc/def"]

1. e4 { [%clk 1:30:00] } e5 2. Nf3 (2. f4 exf4) 2... Nc6 $2 3.Bb5?! Nf6!! 4. O-O?? { hangs a pawn } 1-0

[Event "B"]
[Result "1/2-1/2"]

1. d4 d5 1/2-1/2

[Event "C"]
[Variant "Chess960"]
[FEN "bbqnnrkr/pppppppp/8/8/8/8/PPPPPPPP/BBQNNRKR w KQkq - 0 1"]

1. g3 e6 1-0
"#;

    #[test]
    fn parses_games_and_keeps_commentary() {
        let games: Vec<Game> = read_games(SAMPLE.as_bytes()).collect();
        assert_eq!(games.len(), 3);
        assert!(!games[0].non_standard && games[2].non_standard);
        let a = &games[0];
        let san: Vec<&str> = a.moves.iter().map(|m| m.san.as_str()).collect();
        assert_eq!(san, ["e4", "e5", "Nf3", "Nc6", "Bb5", "Nf6", "O-O"]);
        let glyphs: Vec<&str> = a.moves.iter().map(|m| m.glyph.as_str()).collect();
        assert_eq!(glyphs, ["", "", "", "?", "?!", "!!", "??"]); // `$2` became "?"
        assert_eq!(a.moves[0].comment, "[%clk 1:30:00]");
        assert_eq!(a.moves[6].comment, "hangs a pawn");
        assert!(a.moves[6].is_error() && a.moves[3].is_error() && !a.moves[4].is_error());
        assert_eq!(a.white_elo, Some(2650));
        assert_eq!(
            (a.white.as_str(), a.black.as_str()),
            ("Alpha, A", "Beta, B")
        );
        assert_eq!(a.event, "Test Open 2026");
        assert!(a.url.ends_with("/abc/def"));
        assert!(a.has_clock);
        assert_eq!(a.result, "1-0");
        assert_eq!(games[1].moves.len(), 2);
        assert!(!games[1].has_clock);
    }
}
