//! The rules of chess for the positions this project handles, so a board can be played.
//!
//! There is no castling (positions with castling rights are rejected, and with five pieces or
//! fewer it hardly arises), but everything else is here: legal moves, check, checkmate,
//! stalemate, promotion, en passant, and the draws that need only the position and the move
//! clock (insufficient material, the fifty-move rule). Repetition needs the history, so the
//! caller counts it.
//!
//! The module is deliberately independent of [`Pos`]'s canonical form: it works on the position
//! exactly as it stands, plus the en passant square and the move counters in [`State`]. The
//! pipeline's tests check it against `shakmaty` (move lists, positions and SAN) on random games.

use crate::{is_black, role, Error, Pos, BISHOP, BLACK, KING, KNIGHT, PAWN, QUEEN, ROOK};

/// A move: squares are `rank * 8 + file` (a1 = 0); `promo` is the role a pawn becomes, or 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: u8,
}

/// A position plus what the rules need beyond it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub pos: Pos,
    /// The square a pawn that just advanced two ranks passed over, only when it can be captured
    /// en passant (the form FEN uses with a legal-capture rule).
    pub ep: Option<u8>,
    /// Half-moves since the last capture or pawn move.
    pub halfmove: u32,
    pub fullmove: u32,
}

/// How a position stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ongoing,
    Checkmate,
    Stalemate,
    /// Neither side can mate: bare kings, one minor piece, or only same-coloured bishops.
    InsufficientMaterial,
    /// 100 half-moves without a capture or pawn move.
    FiftyMoves,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Ongoing => "ongoing",
            Status::Checkmate => "checkmate",
            Status::Stalemate => "stalemate",
            Status::InsufficientMaterial => "insufficient",
            Status::FiftyMoves => "fifty",
        }
    }
}

const KNIGHT_STEPS: [(i32, i32); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const KING_STEPS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const DIAGONALS: [(i32, i32); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
const STRAIGHTS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// The piece at (file, rank), `None` off the board, `Some(0)` when empty.
fn at(pos: &Pos, f: i32, r: i32) -> Option<u8> {
    if (0..8).contains(&f) && (0..8).contains(&r) {
        Some(pos.sq[(r * 8 + f) as usize])
    } else {
        None
    }
}

fn file_of(sq: u8) -> i32 {
    (sq % 8) as i32
}
fn rank_of(sq: u8) -> i32 {
    (sq / 8) as i32
}

/// Whether a piece of the given colour attacks `sq`.
pub fn attacked(pos: &Pos, sq: u8, by_black: bool) -> bool {
    let (f, r) = (file_of(sq), rank_of(sq));
    let theirs =
        |p: u8, roles: &[u8]| p != 0 && is_black(p) == by_black && roles.contains(&role(p));
    let pawn_rank = if by_black { r + 1 } else { r - 1 };
    for df in [-1, 1] {
        if at(pos, f + df, pawn_rank).is_some_and(|p| theirs(p, &[PAWN])) {
            return true;
        }
    }
    for (df, dr) in KNIGHT_STEPS {
        if at(pos, f + df, r + dr).is_some_and(|p| theirs(p, &[KNIGHT])) {
            return true;
        }
    }
    for (df, dr) in KING_STEPS {
        if at(pos, f + df, r + dr).is_some_and(|p| theirs(p, &[KING])) {
            return true;
        }
    }
    for (dirs, roles) in [(DIAGONALS, [BISHOP, QUEEN]), (STRAIGHTS, [ROOK, QUEEN])] {
        for (df, dr) in dirs {
            let (mut x, mut y) = (f + df, r + dr);
            while let Some(p) = at(pos, x, y) {
                if p != 0 {
                    if theirs(p, &roles) {
                        return true;
                    }
                    break;
                }
                x += df;
                y += dr;
            }
        }
    }
    false
}

/// Whether the king of the given colour is attacked.
pub fn in_check(pos: &Pos, black: bool) -> bool {
    let king = KING | if black { BLACK } else { 0 };
    pos.sq
        .iter()
        .position(|&p| p == king)
        .is_some_and(|i| attacked(pos, i as u8, !black))
}

impl State {
    /// Parse a FEN: board, side to move, `-` for castling, then optionally the en passant
    /// square, half-move clock and full-move number. The side that just moved must not be left
    /// in check.
    pub fn from_fen(fen: &str) -> Result<State, Error> {
        let pos = Pos::from_fen(fen)?;
        let mut it = fen.split_whitespace().skip(3);
        let ep = match it.next() {
            None | Some("-") => None,
            Some(s) => {
                let b = s.as_bytes();
                if b.len() != 2 || !(b'a'..=b'h').contains(&b[0]) || !(b'1'..=b'8').contains(&b[1])
                {
                    return Err(Error::BadFen("bad en passant square"));
                }
                Some((b[1] - b'1') * 8 + (b[0] - b'a'))
            }
        };
        let halfmove = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let fullmove = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        // `in_check` takes the colour of the king; the side that just moved is the one not to move.
        if in_check(&pos, pos.white_to_move) {
            return Err(Error::BadFen("the side that just moved is in check"));
        }
        let mut state = State {
            pos,
            ep,
            halfmove,
            fullmove,
        };
        // Keep an en passant square only if the capture is really possible.
        if let Some(t) = state.ep {
            if !state
                .legal_moves()
                .iter()
                .any(|m| m.to == t && self_is_ep(&state, m))
            {
                state.ep = None;
            }
        }
        Ok(state)
    }

    /// The full FEN (castling is always `-`).
    pub fn to_fen(&self) -> String {
        let mut rows = Vec::new();
        for r in (0..8).rev() {
            let mut row = String::new();
            let mut gap = 0;
            for f in 0..8 {
                let p = self.pos.sq[r * 8 + f];
                if p == 0 {
                    gap += 1;
                    continue;
                }
                if gap > 0 {
                    row.push_str(&gap.to_string());
                    gap = 0;
                }
                let c = ['?', 'p', 'n', 'b', 'r', 'q', 'k'][role(p) as usize];
                row.push(if is_black(p) {
                    c
                } else {
                    c.to_ascii_uppercase()
                });
            }
            if gap > 0 {
                row.push_str(&gap.to_string());
            }
            rows.push(row);
        }
        let ep = self.ep.map_or("-".to_string(), |s| {
            format!("{}{}", (b'a' + (s % 8)) as char, s / 8 + 1)
        });
        format!(
            "{} {} - {} {} {}",
            rows.join("/"),
            if self.pos.white_to_move { "w" } else { "b" },
            ep,
            self.halfmove,
            self.fullmove
        )
    }

    /// Moves that obey the piece rules but may leave the own king attacked.
    fn pseudo_legal(&self) -> Vec<Move> {
        let pos = &self.pos;
        let black = !pos.white_to_move;
        let mut out = Vec::new();
        let mut push = |from: u8, to: u8, promo: u8| out.push(Move { from, to, promo });
        for from in 0..64u8 {
            let p = pos.sq[from as usize];
            if p == 0 || is_black(p) != black {
                continue;
            }
            let (f, r) = (file_of(from), rank_of(from));
            let enemy = |q: u8| q != 0 && is_black(q) != black;
            match role(p) {
                PAWN => {
                    let dir = if black { -1 } else { 1 };
                    let start = if black { 6 } else { 1 };
                    let last = if black { 0 } else { 7 };
                    let mut add = |to_f: i32, to_r: i32| {
                        let to = (to_r * 8 + to_f) as u8;
                        if to_r == last {
                            for promo in [QUEEN, ROOK, BISHOP, KNIGHT] {
                                push(from, to, promo);
                            }
                        } else {
                            push(from, to, 0);
                        }
                    };
                    if at(pos, f, r + dir) == Some(0) {
                        add(f, r + dir);
                        if r == start && at(pos, f, r + 2 * dir) == Some(0) {
                            add(f, r + 2 * dir);
                        }
                    }
                    for df in [-1, 1] {
                        match at(pos, f + df, r + dir) {
                            Some(q) if enemy(q) => add(f + df, r + dir),
                            Some(0) if self.ep == Some(((r + dir) * 8 + f + df) as u8) => {
                                add(f + df, r + dir)
                            }
                            _ => {}
                        }
                    }
                }
                KNIGHT | KING => {
                    let steps = if role(p) == KNIGHT {
                        &KNIGHT_STEPS
                    } else {
                        &KING_STEPS
                    };
                    for &(df, dr) in steps {
                        if let Some(q) = at(pos, f + df, r + dr) {
                            if q == 0 || enemy(q) {
                                push(from, ((r + dr) * 8 + f + df) as u8, 0);
                            }
                        }
                    }
                }
                role_ => {
                    let dirs: Vec<(i32, i32)> = match role_ {
                        BISHOP => DIAGONALS.to_vec(),
                        ROOK => STRAIGHTS.to_vec(),
                        _ => KING_STEPS.to_vec(),
                    };
                    for (df, dr) in dirs {
                        let (mut x, mut y) = (f + df, r + dr);
                        while let Some(q) = at(pos, x, y) {
                            if q == 0 || enemy(q) {
                                push(from, (y * 8 + x) as u8, 0);
                            }
                            if q != 0 {
                                break;
                            }
                            x += df;
                            y += dr;
                        }
                    }
                }
            }
        }
        out
    }

    /// The position after `mv` (no legality check), and whether it was a capture or a pawn move.
    fn make(&self, mv: Move) -> (Pos, bool) {
        let mut pos = self.pos.clone();
        let p = pos.sq[mv.from as usize];
        let mut reset = role(p) == PAWN || pos.sq[mv.to as usize] != 0;
        if self_is_ep(self, &mv) {
            // The captured pawn stands beside the moving pawn, on the departure rank.
            pos.sq[(rank_of(mv.from) * 8 + file_of(mv.to)) as usize] = 0;
            reset = true;
        }
        pos.sq[mv.from as usize] = 0;
        pos.sq[mv.to as usize] = if mv.promo != 0 {
            mv.promo | if is_black(p) { BLACK } else { 0 }
        } else {
            p
        };
        pos.white_to_move = !pos.white_to_move;
        (pos, reset)
    }

    /// All legal moves.
    pub fn legal_moves(&self) -> Vec<Move> {
        let black = !self.pos.white_to_move;
        self.pseudo_legal()
            .into_iter()
            .filter(|&m| !in_check(&self.make(m).0, black))
            .collect()
    }

    /// The state after a legal move.
    pub fn play(&self, mv: Move) -> State {
        let (pos, reset) = self.make(mv);
        let black_moved = !self.pos.white_to_move;
        let mut next = State {
            pos,
            ep: None,
            halfmove: if reset { 0 } else { self.halfmove + 1 },
            fullmove: self.fullmove + u32::from(black_moved),
        };
        let p = self.pos.sq[mv.from as usize];
        if role(p) == PAWN && (rank_of(mv.to) - rank_of(mv.from)).abs() == 2 {
            let target = ((mv.from as u16 + mv.to as u16) / 2) as u8;
            next.ep = Some(target);
            if !next
                .legal_moves()
                .iter()
                .any(|m| m.to == target && self_is_ep(&next, m))
            {
                next.ep = None;
            }
        }
        next
    }

    /// Where the game stands.
    pub fn status(&self) -> Status {
        if self.legal_moves().is_empty() {
            return if in_check(&self.pos, !self.pos.white_to_move) {
                Status::Checkmate
            } else {
                Status::Stalemate
            };
        }
        if insufficient_material(&self.pos) {
            Status::InsufficientMaterial
        } else if self.halfmove >= 100 {
            Status::FiftyMoves
        } else {
            Status::Ongoing
        }
    }

    /// Standard algebraic notation for a legal move (with `+` and `#`).
    pub fn san(&self, mv: Move) -> String {
        let p = self.pos.sq[mv.from as usize];
        let target = self.pos.sq[mv.to as usize];
        let capture = target != 0 || self_is_ep(self, &mv);
        let mut s = String::new();
        let sq_name = |sq: u8| format!("{}{}", (b'a' + (sq % 8)) as char, sq / 8 + 1);
        if role(p) == PAWN {
            if capture {
                s.push((b'a' + (mv.from % 8)) as char);
            }
        } else {
            s.push(['?', 'P', 'N', 'B', 'R', 'Q', 'K'][role(p) as usize]);
            // Disambiguate against other legal moves of the same kind of piece to the same square.
            let rivals: Vec<u8> = self
                .legal_moves()
                .iter()
                .filter(|m| m.to == mv.to && m.from != mv.from && self.pos.sq[m.from as usize] == p)
                .map(|m| m.from)
                .collect();
            if !rivals.is_empty() {
                let same_file = rivals.iter().any(|&q| q % 8 == mv.from % 8);
                let same_rank = rivals.iter().any(|&q| q / 8 == mv.from / 8);
                if !same_file {
                    s.push((b'a' + (mv.from % 8)) as char);
                } else if !same_rank {
                    s.push((b'1' + (mv.from / 8)) as char);
                } else {
                    s.push_str(&sq_name(mv.from));
                }
            }
        }
        if capture {
            s.push('x');
        }
        s.push_str(&sq_name(mv.to));
        if mv.promo != 0 {
            s.push('=');
            s.push(['?', 'P', 'N', 'B', 'R', 'Q', 'K'][mv.promo as usize]);
        }
        let after = self.play(mv);
        if in_check(&after.pos, !after.pos.white_to_move) {
            s.push(if after.legal_moves().is_empty() {
                '#'
            } else {
                '+'
            });
        }
        s
    }
}

/// A pawn moving diagonally onto the (empty) en passant square.
fn self_is_ep(state: &State, mv: &Move) -> bool {
    let p = state.pos.sq[mv.from as usize];
    role(p) == PAWN
        && state.ep == Some(mv.to)
        && file_of(mv.from) != file_of(mv.to)
        && state.pos.sq[mv.to as usize] == 0
}

/// No sequence of legal moves can end in checkmate: only kings, one minor piece, or bishops
/// that all stand on squares of one colour.
pub fn insufficient_material(pos: &Pos) -> bool {
    let mut minors: Vec<(u8, usize)> = Vec::new();
    for (i, &p) in pos.sq.iter().enumerate() {
        match role(p) {
            0 | KING => {}
            KNIGHT | BISHOP => minors.push((role(p), i)),
            _ => return false,
        }
    }
    match minors.len() {
        0 | 1 => true,
        _ => {
            minors.iter().all(|m| m.0 == BISHOP)
                && minors
                    .iter()
                    .all(|m| (m.1 / 8 + m.1 % 8) % 2 == (minors[0].1 / 8 + minors[0].1 % 8) % 2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(fen: &str) -> State {
        State::from_fen(fen).unwrap()
    }
    fn mv(s: &str) -> Move {
        let sq = |t: &str| (t.as_bytes()[1] - b'1') * 8 + (t.as_bytes()[0] - b'a');
        let promo = match s.chars().nth(4) {
            Some('q') => QUEEN,
            Some('r') => ROOK,
            Some('b') => BISHOP,
            Some('n') => KNIGHT,
            _ => 0,
        };
        Move {
            from: sq(&s[0..2]),
            to: sq(&s[2..4]),
            promo,
        }
    }
    fn sans(fen: &str) -> Vec<String> {
        let s = st(fen);
        let mut v: Vec<String> = s.legal_moves().iter().map(|&m| s.san(m)).collect();
        v.sort();
        v
    }

    #[test]
    fn kings_cannot_step_next_to_each_other_or_into_check() {
        let s = st("8/8/8/8/8/5k2/8/4K2R w - - 0 1");
        let m = s.legal_moves();
        // The white king cannot go to e2/f2/g2 (next to the black king); the rook is free.
        assert!(!m.contains(&mv("e1f2")) && !m.contains(&mv("e1e2")));
        assert!(m.contains(&mv("e1d1")) && m.contains(&mv("h1h3")));
    }

    #[test]
    fn a_pinned_piece_cannot_leave_the_line() {
        let s = st("4r3/8/8/8/8/8/4N3/4K2k w - - 0 1");
        // The knight on e2 (square 12) is pinned by the rook on e8: it has no legal move.
        assert!(s.legal_moves().iter().all(|m| m.from != 12));
    }

    #[test]
    fn check_must_be_answered() {
        let s = st("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1");
        // The rook on e2 attacks the e-file and the 2nd rank; it is undefended, so it can be taken.
        assert_eq!(
            sans("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1"),
            ["Kd1", "Kf1", "Kxe2"]
        );
        assert!(in_check(&s.pos, false));
    }

    #[test]
    fn checkmate_stalemate_and_ongoing() {
        assert_eq!(
            st("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").status(),
            Status::Stalemate
        );
        assert_eq!(
            st("R6k/8/6K1/8/8/8/8/8 b - - 0 1").status(),
            Status::Checkmate
        );
        assert_eq!(
            st("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").status(),
            Status::Ongoing
        );
    }

    #[test]
    fn promotion_offers_four_pieces_and_notates_them() {
        let v = sans("8/4P1k1/8/8/8/8/8/K7 w - - 0 1");
        assert_eq!(v.iter().filter(|s| s.starts_with("e8=")).count(), 4);
        assert!(v.contains(&"e8=Q".to_string()));
        assert!(v.contains(&"e8=N+".to_string())); // a knight on e8 attacks g7
    }

    #[test]
    fn en_passant_is_only_offered_right_after_the_double_step() {
        let s = st("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1");
        let after = s.play(mv("e2e4"));
        assert_eq!(after.ep, Some(20)); // e3
        assert_eq!(after.to_fen(), "4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1");
        let m = after.legal_moves();
        assert!(m.contains(&mv("d4e3")));
        let taken = after.play(mv("d4e3"));
        assert_eq!(taken.pos.sq[28], 0); // the e4 pawn is gone
        assert_eq!(after.san(mv("d4e3")), "dxe3");
        // A double step nobody can capture leaves no en passant square.
        assert_eq!(
            st("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").play(mv("e2e4")).ep,
            None
        );
    }

    #[test]
    fn a_capture_that_would_expose_the_king_is_not_en_passant_legal() {
        // Both pawns leave the 5th rank: the black rook then checks the king along it.
        let s = st("8/8/8/KPp4r/8/8/8/7k w - c6 0 1");
        assert!(!s.legal_moves().contains(&mv("b5c6")));
        assert_eq!(s.ep, None); // an en passant square nobody can use is dropped
    }

    #[test]
    fn san_disambiguates_by_file_rank_or_both() {
        // Rooks on a1 and h1 both reach d1 (the king is off the first rank): the file tells them apart.
        let v = sans("4k3/8/8/8/8/8/4K3/R6R w - - 0 1");
        assert!(v.contains(&"Rad1".to_string()) && v.contains(&"Rhd1".to_string()));
        // Two rooks on the same file reach a3 from a1 and a5: the rank tells them apart.
        let v = sans("4k3/8/8/R7/8/8/8/R3K3 w - - 0 1");
        assert!(v.contains(&"R1a3".to_string()) && v.contains(&"R5a3".to_string()));
        // Queens on a1, a3 and c3 all reach b2: file alone, rank alone, and both are needed.
        let v = sans("4k3/8/8/8/8/Q1Q5/8/Q3K3 w - - 0 1");
        assert!(v.contains(&"Q1b2".to_string()), "{v:?}");
        assert!(v.contains(&"Qa3b2".to_string()), "{v:?}");
        assert!(v.contains(&"Qcb2".to_string()), "{v:?}");
    }

    #[test]
    fn draws_by_material_and_by_the_clock() {
        assert_eq!(
            st("8/8/8/4k3/8/8/8/K7 w - - 0 1").status(),
            Status::InsufficientMaterial
        );
        assert_eq!(
            st("8/8/8/4k3/8/8/8/KB6 w - - 0 1").status(),
            Status::InsufficientMaterial
        );
        // Bishops on the same colour (c1 and f4 are both dark squares) cannot mate; on opposite
        // colours (c1 dark, f5 light) they can.
        assert_eq!(
            st("8/8/8/4k3/5b2/8/8/K1B5 w - - 0 1").status(),
            Status::InsufficientMaterial
        );
        assert_eq!(
            st("8/8/8/4kb2/8/8/8/K1B5 w - - 0 1").status(),
            Status::Ongoing
        );
        assert_eq!(
            st("8/8/8/4k3/8/8/8/KN1N4 w - - 0 1").status(),
            Status::Ongoing
        );
        assert_eq!(
            st("8/8/8/4k3/8/8/4P3/K7 w - - 99 70").status(),
            Status::Ongoing
        );
        assert_eq!(
            st("8/8/8/4k3/8/8/4P3/K7 w - - 100 70").status(),
            Status::FiftyMoves
        );
        // A move that resets the clock.
        let after = st("8/8/8/4k3/8/8/4P3/K7 w - - 99 70").play(mv("e2e3"));
        assert_eq!(after.halfmove, 0);
    }

    #[test]
    fn fen_round_trip_and_counters() {
        let s = st("4k3/8/8/8/8/8/4P3/4K3 b - - 7 12");
        assert_eq!(s.to_fen(), "4k3/8/8/8/8/8/4P3/4K3 b - - 7 12");
        let after = s.play(mv("e8d8"));
        assert_eq!(after.to_fen(), "3k4/8/8/8/8/8/4P3/4K3 w - - 8 13");
        // The side that just moved cannot be in check.
        assert!(State::from_fen("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1").is_err());
        assert!(State::from_fen("4k3/8/8/8/8/8/8/4K3 w KQ - 0 1").is_err());
    }
}
