//! Canonical form and features for endgame position classes.
//!
//! Symmetry rules (the same ones Syzygy tablebases rely on):
//! * no pawns: all 8 board symmetries (rotations/reflections) apply;
//! * pawns present: only the a<->h mirror applies;
//! * colour swap (flip ranks, swap colours, swap side to move) always applies;
//! * castling rights are rejected (they block the mirror and never survive to endgames
//!   that we classify); the en-passant square is ignored.
//!
//! This crate has no dependencies on purpose: the offline pipeline and the WASM module
//! must compute byte-identical keys.

mod features;
mod patterns;
mod rules;

pub use features::{
    coarse, explain, features, Coarse, Explain, Features, PawnView, COARSE_NAMES, FEATURE_NAMES,
    FEATURE_VERSION,
};
pub use patterns::{patterns, Found, Pattern};
pub use rules::{attacked, in_check, insufficient_material, Move, State, Status};

/// Piece roles. Codes: P=1 N=2 B=3 R=4 Q=5 K=6; black adds [`BLACK`].
pub const PAWN: u8 = 1;
pub const KNIGHT: u8 = 2;
pub const BISHOP: u8 = 3;
pub const ROOK: u8 = 4;
pub const QUEEN: u8 = 5;
pub const KING: u8 = 6;
pub const BLACK: u8 = 8;

#[inline]
pub fn role(p: u8) -> u8 {
    p & 7
}
#[inline]
pub fn is_black(p: u8) -> bool {
    p & BLACK != 0
}

/// A position: `sq[rank * 8 + file]`, a1 = 0, 0 = empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pos {
    pub sq: [u8; 64],
    pub white_to_move: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    BadFen(&'static str),
    Castling,
    BadKings,
}

impl Pos {
    /// Parse the first four FEN fields. Castling rights other than `-` are an error.
    pub fn from_fen(fen: &str) -> Result<Pos, Error> {
        let mut it = fen.split_whitespace();
        let board = it.next().ok_or(Error::BadFen("missing board"))?;
        let stm = it.next().ok_or(Error::BadFen("missing side to move"))?;
        let castling = it.next().ok_or(Error::BadFen("missing castling"))?;
        if castling != "-" {
            return Err(Error::Castling);
        }
        let white_to_move = match stm {
            "w" => true,
            "b" => false,
            _ => return Err(Error::BadFen("bad side to move")),
        };
        let mut sq = [0u8; 64];
        let ranks: Vec<&str> = board.split('/').collect();
        if ranks.len() != 8 {
            return Err(Error::BadFen("need 8 ranks"));
        }
        for (i, row) in ranks.iter().enumerate() {
            let rank = 7 - i;
            let mut file = 0usize;
            for ch in row.chars() {
                if let Some(d) = ch.to_digit(10) {
                    file += d as usize;
                    continue;
                }
                if file > 7 {
                    return Err(Error::BadFen("rank too long"));
                }
                let r = match ch.to_ascii_lowercase() {
                    'p' => PAWN,
                    'n' => KNIGHT,
                    'b' => BISHOP,
                    'r' => ROOK,
                    'q' => QUEEN,
                    'k' => KING,
                    _ => return Err(Error::BadFen("bad piece")),
                };
                sq[rank * 8 + file] = if ch.is_ascii_uppercase() {
                    r
                } else {
                    r | BLACK
                };
                file += 1;
            }
            if file != 8 {
                return Err(Error::BadFen("rank must have 8 files"));
            }
        }
        let p = Pos { sq, white_to_move };
        p.validate()?;
        Ok(p)
    }

    fn validate(&self) -> Result<(), Error> {
        let wk = self.sq.iter().filter(|&&p| p == KING).count();
        let bk = self.sq.iter().filter(|&&p| p == KING | BLACK).count();
        if wk != 1 || bk != 1 {
            return Err(Error::BadKings);
        }
        Ok(())
    }

    pub fn has_pawns(&self) -> bool {
        self.sq.iter().any(|&p| role(p) == PAWN)
    }

    /// Apply a board symmetry `g` (bit 0: mirror files, bit 1: flip ranks, bit 2: transpose,
    /// transpose applied first) and optionally the colour swap.
    pub fn transform(&self, swap: bool, g: u8) -> Pos {
        let mut out = [0u8; 64];
        for (i, &p) in self.sq.iter().enumerate() {
            if p == 0 {
                continue;
            }
            let (mut f, mut r) = (i % 8, i / 8);
            if g & 4 != 0 {
                std::mem::swap(&mut f, &mut r);
            }
            if g & 1 != 0 {
                f = 7 - f;
            }
            if g & 2 != 0 {
                r = 7 - r;
            }
            let mut piece = p;
            if swap {
                r = 7 - r;
                piece ^= BLACK;
            }
            out[r * 8 + f] = piece;
        }
        Pos {
            sq: out,
            white_to_move: self.white_to_move != swap,
        }
    }

    /// Piece counts `[Q, R, B, N, P]` for one colour.
    fn tuple(&self, black: bool) -> [u8; 5] {
        let mut t = [0u8; 5];
        for &p in &self.sq {
            if p != 0 && is_black(p) == black {
                match role(p) {
                    QUEEN => t[0] += 1,
                    ROOK => t[1] += 1,
                    BISHOP => t[2] += 1,
                    KNIGHT => t[3] += 1,
                    PAWN => t[4] += 1,
                    _ => {}
                }
            }
        }
        t
    }

    /// Material signature such as `KRPvKR` (White's pieces first, in K Q R B N P order).
    pub fn signature(&self) -> String {
        let side = |black: bool| {
            let mut s = String::from("K");
            let t = self.tuple(black);
            for (n, c) in t.iter().zip(['Q', 'R', 'B', 'N', 'P']) {
                for _ in 0..*n {
                    s.push(c);
                }
            }
            s
        };
        format!("{}v{}", side(false), side(true))
    }

    fn key(&self) -> [u8; 65] {
        let mut k = [0u8; 65];
        k[0] = if self.white_to_move { 0 } else { 1 };
        k[1..].copy_from_slice(&self.sq);
        k
    }
}

/// A position reduced to its canonical representative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canon {
    pub pos: Pos,
    /// Piece-set label, e.g. `KRPvKR`. White is the side with the larger material tuple.
    pub signature: String,
    /// Canonical key: side to move followed by 64 square codes.
    pub key: [u8; 65],
}

/// Reduce `pos` to its canonical form under the symmetry rules in the module docs.
pub fn canonicalize(pos: &Pos) -> Result<Canon, Error> {
    pos.validate()?;
    let (tw, tb) = (pos.tuple(false), pos.tuple(true));
    // Put the side with the larger tuple on the White side; if equal, try both.
    let swaps: &[bool] = if tw > tb {
        &[false]
    } else if tw < tb {
        &[true]
    } else {
        &[false, true]
    };
    let group: &[u8] = if pos.has_pawns() {
        &[0, 1]
    } else {
        &[0, 1, 2, 3, 4, 5, 6, 7]
    };
    let mut best: Option<Pos> = None;
    for &s in swaps {
        for &g in group {
            let cand = pos.transform(s, g);
            if best.as_ref().is_none_or(|b| cand.key() < b.key()) {
                best = Some(cand);
            }
        }
    }
    let best = best.expect("at least one candidate");
    Ok(Canon {
        signature: best.signature(),
        key: best.key(),
        pos: best,
    })
}

/// Convenience: FEN -> canonical form.
pub fn canonicalize_fen(fen: &str) -> Result<Canon, Error> {
    canonicalize(&Pos::from_fen(fen)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FENS: &[&str] = &[
        "8/8/8/4k3/8/2K5/6R1/8 w - - 0 1",     // KRvK, no pawns
        "8/5k2/8/8/3K4/8/4P3/8 w - - 0 1",     // KPvK
        "8/8/1k6/3p4/8/2K2B2/8/8 b - - 0 1",   // KBvKP
        "8/2k5/4p3/8/1P6/3K4/8/6r1 w - - 0 1", // KPvKRP
        "8/8/4k3/3n4/8/1B6/3K4/2N5 w - - 0 1", // KBNvKN
    ];

    #[test]
    fn rejects_castling_and_bad_input() {
        assert_eq!(
            Pos::from_fen("r3k3/8/8/8/8/8/8/4K3 w q - 0 1"),
            Err(Error::Castling)
        );
        assert!(Pos::from_fen("8/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(Pos::from_fen("garbage").is_err());
    }

    #[test]
    fn canonical_form_is_invariant_under_all_allowed_symmetries() {
        for fen in FENS {
            let p = Pos::from_fen(fen).unwrap();
            let want = canonicalize(&p).unwrap();
            let group: Vec<u8> = if p.has_pawns() {
                vec![0, 1]
            } else {
                (0..8).collect()
            };
            for swap in [false, true] {
                for &g in &group {
                    let t = p.transform(swap, g);
                    let got = canonicalize(&t).unwrap();
                    assert_eq!(got.key, want.key, "{fen} swap={swap} g={g}");
                    assert_eq!(got.signature, want.signature);
                }
            }
        }
    }

    #[test]
    fn pawn_positions_do_not_collapse_under_vertical_flip() {
        // Flipping ranks without swapping colours is NOT a symmetry when pawns exist.
        let p = Pos::from_fen("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1").unwrap();
        let flipped = p.transform(false, 2);
        assert_ne!(
            canonicalize(&p).unwrap().key,
            canonicalize(&flipped).unwrap().key
        );
    }

    #[test]
    fn side_to_move_is_part_of_the_key() {
        let a = canonicalize_fen("8/8/8/4k3/8/2K5/6R1/8 w - - 0 1").unwrap();
        let b = canonicalize_fen("8/8/8/4k3/8/2K5/6R1/8 b - - 0 1").unwrap();
        assert_ne!(a.key, b.key);
    }

    #[test]
    fn signature_puts_larger_side_first() {
        assert_eq!(canonicalize_fen(FENS[0]).unwrap().signature, "KRvK");
        // Black has the extra rook: swap puts it on the White side.
        let c = canonicalize_fen("8/8/8/4k3/8/2K5/6r1/8 w - - 0 1").unwrap();
        assert_eq!(c.signature, "KRvK");
        assert_eq!(canonicalize_fen(FENS[3]).unwrap().signature, "KRPvKP");
        assert_eq!(canonicalize_fen(FENS[4]).unwrap().signature, "KBNvKN");
    }

    #[test]
    fn distinct_positions_stay_distinct() {
        let a = canonicalize_fen("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1").unwrap();
        let b = canonicalize_fen("8/5k2/8/8/3K4/4P3/8/8 w - - 0 1").unwrap();
        assert_ne!(a.key, b.key);
    }
}
