//! Minimal PGN reader: headers + SAN movetext. No external parser (and no regex).

use std::io::BufRead;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Game {
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    /// "1-0", "0-1", "1/2-1/2" or "*".
    pub result: String,
    pub moves: Vec<String>,
    pub has_clock: bool,
}

/// Strip `{...}` comments (noting `[%clk`), `;` line comments, `(...)` variations, NAGs.
fn tokens(movetext: &str) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut clk = false;
    let mut depth = 0usize;
    let mut cur = String::new();
    let mut chars = movetext.chars().peekable();
    let flush = |cur: &mut String, depth: usize, out: &mut Vec<String>| {
        if !cur.is_empty() {
            if depth == 0 {
                out.push(std::mem::take(cur));
            } else {
                cur.clear();
            }
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                flush(&mut cur, depth, &mut out);
                let mut body = String::new();
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    body.push(c);
                }
                clk |= body.contains("[%clk");
            }
            '(' => {
                flush(&mut cur, depth, &mut out);
                depth += 1;
            }
            ')' => {
                flush(&mut cur, depth, &mut out);
                depth = depth.saturating_sub(1);
            }
            c if c.is_whitespace() => flush(&mut cur, depth, &mut out),
            _ => cur.push(c),
        }
    }
    flush(&mut cur, depth, &mut out);
    let moves = out
        .into_iter()
        .filter_map(|t| {
            if matches!(t.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*") || t.starts_with('$') {
                return None;
            }
            // Drop move numbers such as "12." or "12..." (possibly glued: "12.e4").
            let t = t.trim_start_matches(|c: char| c.is_ascii_digit());
            let t = t.trim_start_matches('.');
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        })
        .collect();
    (moves, clk)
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
        let (moves, clk) = tokens(&text);
        g.moves = moves;
        g.has_clock = clk;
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

1. e4 { [%clk 1:30:00] } e5 2. Nf3 (2. f4 exf4) 2... Nc6 $1 3.Bb5 1-0

[Event "B"]
[Result "1/2-1/2"]

1. d4 d5 1/2-1/2
"#;

    #[test]
    fn parses_two_games() {
        let games: Vec<Game> = read_games(SAMPLE.as_bytes()).collect();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].moves, ["e4", "e5", "Nf3", "Nc6", "Bb5"]);
        assert_eq!(games[0].white_elo, Some(2650));
        assert!(games[0].has_clock);
        assert_eq!(games[0].result, "1-0");
        assert_eq!(games[1].moves, ["d4", "d5"]);
        assert_eq!(games[1].white_elo, None);
        assert!(!games[1].has_clock);
    }
}
