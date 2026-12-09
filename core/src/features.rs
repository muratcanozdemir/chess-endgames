//! Relative (translation-robust) features of a canonical position. The feature set is
//! versioned: [`FEATURE_VERSION`] changes whenever the spec string below changes, and the
//! pipeline writes it to the manifest so the browser can refuse mismatched data.

use crate::{is_black, role, Canon, Pos, KING, PAWN};

/// Bump the version tag when the meaning of any feature or band changes.
const SPEC: &str = "canon-v1;feat-v1;\
stm,kk_dist,opposition_parity,w_adv_rank,b_adv_rank,w_file_type,b_file_type,\
w_pawn_square,b_pawn_square,wk_to_w_pawn,bk_to_b_pawn,wk_edge,bk_edge;\
coarse-v1;stm,opposition,w_pawn_square,b_pawn_square,w_adv_band,b_adv_band,w_file,b_file,kk_band;\
adv=none/1-2/3-4/5-6;file=none/rook/other;kk=<=2/3-4/>=5";

pub const FEATURE_NAMES: [&str; 13] = [
    "stm",
    "kk_dist",
    "opposition_parity",
    "w_adv_rank",
    "b_adv_rank",
    "w_file_type",
    "b_file_type",
    "w_pawn_square",
    "b_pawn_square",
    "wk_to_w_pawn",
    "bk_to_b_pawn",
    "wk_edge",
    "bk_edge",
];

/// Names of the coarse class key, in order. Index 0 is always the side to move.
pub const COARSE_NAMES: [&str; 9] = [
    "stm",
    "opposition",
    "w_pawn_square",
    "b_pawn_square",
    "w_adv_band",
    "b_adv_band",
    "w_file",
    "b_file",
    "kk_band",
];

/// The coarse class key: banded features that are statistically useful.
///
/// The 13 fine features describe a position almost uniquely (with a few thousand games nearly
/// every fine class holds a single game). Classes are keyed by these 9 banded values instead:
/// side to move, opposition parity, rule-of-the-square verdicts, pawn rank bands
/// (none / 1-2 / 3-4 / 5-6), rook pawn vs other pawn, and king distance band (<=2 / 3-4 / >=5).
pub type Coarse = [i8; 9];

/// Reduce the fine features to the coarse class key.
pub fn coarse(f: &Features) -> Coarse {
    let band = |rank: i8| match rank {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        _ => 3,
    };
    let file = |t: i8| match t {
        0 => 0,
        1 => 1,
        _ => 2,
    };
    let kk = match f[1] {
        ..=2 => 0,
        3 | 4 => 1,
        _ => 2,
    };
    [
        f[0],
        f[2],
        f[7],
        f[8],
        band(f[3]),
        band(f[4]),
        file(f[5]),
        file(f[6]),
        kk,
    ]
}

const fn fnv1a(s: &str) -> u64 {
    let b = s.as_bytes();
    let mut h: u64 = 0xcbf29ce484222325;
    let mut i = 0;
    while i < b.len() {
        h ^= b[i] as u64;
        h = h.wrapping_mul(0x100000001b3);
        i += 1;
    }
    h
}

pub const FEATURE_VERSION: u64 = fnv1a(SPEC);

pub type Features = [i8; 13];

pub(crate) fn cheb(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// 0 = none, 1 = rook pawn (a/h), 2 = knight pawn (b/g), 3 = bishop pawn (c/f), 4 = centre (d/e).
fn file_type(f: i32) -> i8 {
    let m = f.min(7 - f);
    (m + 1) as i8
}

/// Most advanced pawn of a colour as `(file, rank_from_own_side 1..=6, board_rank)`.
pub(crate) fn advanced_pawn(pos: &Pos, black: bool) -> Option<(i32, i32, i32)> {
    let mut best: Option<(i32, i32, i32)> = None;
    for (i, &p) in pos.sq.iter().enumerate() {
        if role(p) == PAWN && is_black(p) == black {
            let (f, r) = ((i % 8) as i32, (i / 8) as i32);
            let rel = if black { 7 - r } else { r };
            if best.is_none_or(|b| rel > b.1) {
                best = Some((f, rel, r));
            }
        }
    }
    best
}

pub(crate) fn king(pos: &Pos, black: bool) -> (i32, i32) {
    let want = KING | if black { crate::BLACK } else { 0 };
    let i = pos.sq.iter().position(|&p| p == want).expect("validated");
    ((i % 8) as i32, (i / 8) as i32)
}

/// Rule of the square for a pawn against the opposing king:
/// 0 = no pawn, 1 = king outside the square (pawn runs), 2 = king inside (king catches).
fn square_rule(
    pawn: Option<(i32, i32, i32)>,
    black_pawn: bool,
    defender: (i32, i32),
    defender_to_move: bool,
) -> i8 {
    match square_info(pawn, black_pawn, defender, defender_to_move) {
        None => 0,
        Some(s) if s.caught => 2,
        Some(_) => 1,
    }
}

/// The numbers behind the rule of the square for one pawn.
pub(crate) struct SquareInfo {
    pub(crate) promo: (i32, i32),
    /// Moves the pawn needs to promote (the double step counts from the 2nd rank).
    pub(crate) steps: i32,
    /// The defending king catches the pawn if it is within this many squares of `promo`.
    pub(crate) reach: i32,
    pub(crate) caught: bool,
}

pub(crate) fn square_info(
    pawn: Option<(i32, i32, i32)>,
    black_pawn: bool,
    defender: (i32, i32),
    defender_to_move: bool,
) -> Option<SquareInfo> {
    let (f, rel, _) = pawn?;
    let promo = (f, if black_pawn { 0 } else { 7 });
    let steps = if rel == 1 { 5 } else { 7 - rel };
    let reach = steps + i32::from(defender_to_move);
    Some(SquareInfo {
        promo,
        steps,
        reach,
        caught: cheb(defender, promo) <= reach,
    })
}

/// The rule of the square for one pawn, on the position exactly as given (not canonical).
/// Squares are indices `rank * 8 + file` with a1 = 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PawnView {
    /// The most advanced pawn of its colour: the one the class features describe.
    pub sq: u8,
    pub black: bool,
    pub promo: u8,
    /// Moves the pawn needs to promote.
    pub steps: u8,
    /// A defending king within this many squares of `promo` catches the pawn.
    pub reach: u8,
    /// The defending king is inside the square.
    pub caught: bool,
}

/// Facts about a position that the page draws on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explain {
    pub pawns: Vec<PawnView>,
    /// White king and black king squares.
    pub kings: [u8; 2],
    /// Squares between the kings, counted in king moves.
    pub king_dist: u8,
    /// Both file and rank distances between the kings are even (the opposition pattern).
    pub opposition: bool,
}

/// Describe `pos` for the board overlays. Uses the same helpers as [`features`], so the two
/// never disagree.
pub fn explain(pos: &Pos) -> Explain {
    let wk = king(pos, false);
    let bk = king(pos, true);
    let idx = |(f, r): (i32, i32)| (r * 8 + f) as u8;
    let mut pawns = Vec::new();
    for black in [false, true] {
        let pawn = advanced_pawn(pos, black);
        // The defender is the other king; it is to move when the pawn's side is not.
        let (defender, defender_to_move) = if black {
            (wk, pos.white_to_move)
        } else {
            (bk, !pos.white_to_move)
        };
        if let (Some(p), Some(s)) = (pawn, square_info(pawn, black, defender, defender_to_move)) {
            pawns.push(PawnView {
                sq: idx((p.0, p.2)),
                black,
                promo: idx(s.promo),
                steps: s.steps as u8,
                reach: s.reach as u8,
                caught: s.caught,
            });
        }
    }
    Explain {
        pawns,
        kings: [idx(wk), idx(bk)],
        king_dist: cheb(wk, bk) as u8,
        opposition: (wk.0 - bk.0) % 2 == 0 && (wk.1 - bk.1) % 2 == 0,
    }
}

pub fn features(c: &Canon) -> Features {
    let wk = king(&c.pos, false);
    let bk = king(&c.pos, true);
    let wp = advanced_pawn(&c.pos, false);
    let bp = advanced_pawn(&c.pos, true);
    let w_to_move = c.pos.white_to_move;
    let opposition = i8::from((wk.0 - bk.0) % 2 == 0 && (wk.1 - bk.1) % 2 == 0);
    let edge = |k: (i32, i32)| k.0.min(7 - k.0).min(k.1).min(7 - k.1) as i8;
    let dist_own = |k: (i32, i32), p: Option<(i32, i32, i32)>| match p {
        Some((f, _, r)) => cheb(k, (f, r)) as i8,
        None => -1,
    };
    [
        i8::from(!w_to_move),
        cheb(wk, bk) as i8,
        opposition,
        wp.map_or(0, |p| p.1 as i8),
        bp.map_or(0, |p| p.1 as i8),
        wp.map_or(0, |p| file_type(p.0)),
        bp.map_or(0, |p| file_type(p.0)),
        // White pawn vs black king (black defends), and vice versa.
        square_rule(wp, false, bk, !w_to_move),
        square_rule(bp, true, wk, w_to_move),
        dist_own(wk, wp),
        dist_own(bk, bp),
        edge(wk),
        edge(bk),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{canonicalize, canonicalize_fen, Pos};

    fn f(fen: &str) -> Features {
        features(&canonicalize_fen(fen).unwrap())
    }

    #[test]
    fn version_is_stable_and_names_match_arity() {
        assert_eq!(FEATURE_NAMES.len(), 13);
        assert_eq!(FEATURE_VERSION, fnv1a(SPEC));
        // Guard: changing SPEC must be a conscious act that updates this pin.
        assert_eq!(FEATURE_VERSION, 14489268687948930855);
    }

    #[test]
    fn features_invariant_under_symmetries() {
        let fens = [
            "8/5k2/8/8/3K4/8/4P3/8 w - - 0 1",
            "8/2k5/4p3/8/1P6/3K4/8/6r1 w - - 0 1",
            "8/8/8/4k3/8/2K5/6R1/8 b - - 0 1",
        ];
        for fen in fens {
            let p = Pos::from_fen(fen).unwrap();
            let want = features(&canonicalize(&p).unwrap());
            let group: Vec<u8> = if p.has_pawns() {
                vec![0, 1]
            } else {
                (0..8).collect()
            };
            for swap in [false, true] {
                for &g in &group {
                    let got = features(&canonicalize(&p.transform(swap, g)).unwrap());
                    assert_eq!(got, want, "{fen} swap={swap} g={g}");
                }
            }
        }
    }

    #[test]
    fn coarse_bands_and_stays_invariant() {
        let a = features(&canonicalize_fen("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1").unwrap());
        let c = coarse(&a);
        assert_eq!(c.len(), COARSE_NAMES.len());
        assert_eq!(c[0], a[0]); // stm first
        assert_eq!(c[4], 1); // pawn on the 2nd rank: band 1-2
        assert_eq!(c[6], 2); // e-pawn: "other", not a rook pawn
        let rook = coarse(&f("8/5k2/8/8/3K4/8/7P/8 w - - 0 1"));
        assert_eq!(rook[6], 1);
        // Mirrored input gives the same coarse key.
        assert_eq!(coarse(&f("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1")), c);
    }

    #[test]
    fn rule_of_square_classic() {
        // White pawn e5, black king h8: white to move -> king catches (inside).
        let a = f("7k/8/8/4P3/8/8/8/K7 w - - 0 1");
        assert_eq!(a[7], 2);
        // Same but king on h4... cheb(h4,e8)=4 > 3 with white to move -> pawn runs.
        let b = f("8/8/8/4P3/7k/8/8/K7 w - - 0 1");
        assert_eq!(b[7], 1);
        // Black to move gives the defender one extra tempo: now inside.
        let c = f("8/8/8/4P3/7k/8/8/K7 b - - 0 1");
        assert_eq!(c[7], 2);
    }

    #[test]
    fn explain_reports_the_position_as_given_and_agrees_with_the_features() {
        let ex = |fen: &str| explain(&Pos::from_fen(fen).unwrap());
        // White pawn e5, black king h8, white to move: the king is inside the square.
        let a = ex("7k/8/8/4P3/8/8/8/K7 w - - 0 1");
        assert_eq!(a.pawns.len(), 1);
        let p = &a.pawns[0];
        assert_eq!(
            (p.sq, p.promo, p.steps, p.reach, p.caught, p.black),
            (36, 60, 3, 3, true, false)
        );
        assert_eq!((a.kings, a.king_dist), ([0, 63], 7));
        // King on h4: outside with white to move, inside when black is to move (extra tempo).
        let b = ex("8/8/8/4P3/7k/8/8/K7 w - - 0 1");
        assert!(!b.pawns[0].caught && b.pawns[0].reach == 3);
        let c = ex("8/8/8/4P3/7k/8/8/K7 b - - 0 1");
        assert!(c.pawns[0].caught && c.pawns[0].reach == 4);
        // The same position with colours swapped and the board turned over: black pawn e4,
        // promotion on e1, same verdict, and `explain` keeps the colours as given.
        let d = ex("k7/8/8/7K/4p3/8/8/8 b - - 0 1");
        assert!(d.pawns[0].black && d.pawns[0].promo == 4 && d.pawns[0].sq == 28);
        assert_eq!(d.pawns[0].caught, b.pawns[0].caught);
        // A pawn on its 2nd rank needs five moves, not six.
        assert_eq!(ex("8/8/8/8/8/k7/4P3/K7 w - - 0 1").pawns[0].steps, 5);
        // Agreement with the class features (white pawn, so no colour swap is involved).
        for fen in [
            "7k/8/8/4P3/8/8/8/K7 w - - 0 1",
            "8/8/8/4P3/7k/8/8/K7 w - - 0 1",
            "8/8/8/4P3/7k/8/8/K7 b - - 0 1",
            "8/5k2/8/8/3K4/8/7P/8 w - - 0 1",
        ] {
            assert_eq!(ex(fen).pawns[0].caught, f(fen)[7] == 2, "{fen}");
        }
        // Opposition parity and no pawns.
        let e = ex("8/8/8/3k4/8/3K4/8/8 w - - 0 1");
        assert!(e.pawns.is_empty() && e.opposition && e.king_dist == 2);
        assert!(!ex("8/8/8/3k4/8/4K3/8/8 w - - 0 1").opposition);
    }

    #[test]
    fn rook_pawn_and_centre_pawn_differ() {
        let rook = f("8/5k2/8/8/3K4/8/7P/8 w - - 0 1");
        let centre = f("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
        assert_ne!(rook[5], centre[5]);
    }
}
