//! Named positions with a textbook verdict: Lucena, Philidor and Vančura (rook and pawn against
//! rook), and key squares, a runaway pawn, the rook-pawn corner and the wrong-coloured bishop
//! (king and pawn, and bishop and pawn, against king).
//!
//! These are *textbook* positions with exact definitions, so few real positions match them; the
//! pipeline measures how often the tablebase agrees with the textbook verdict
//! ([`Pattern::expected`]) and publishes that number, so a wrong detector shows up in the data.
//! Opposition is not here: it has no fixed result, and is already part of the class key.
//!
//! Definitions follow the Wikipedia articles on the [Lucena position], the [Philidor position],
//! [rook and pawn versus rook], [king and pawn versus king] and the [wrong rook pawn]. The attacker is the side with the pawn; ranks are counted
//! from the attacker's side (rank 0 is its first rank), files from the a-file.
//!
//! The Vančura definition was read from a summary of the article, not its verbatim text, and is
//! the least certain of the three: it is deliberately narrow (the diagram's geometry), and the
//! tablebase agreement rate is what vouches for it.
//!
//! [Lucena position]: https://en.wikipedia.org/wiki/Lucena_position
//! [Philidor position]: https://en.wikipedia.org/wiki/Philidor_position
//! [rook and pawn versus rook]: https://en.wikipedia.org/wiki/Rook_and_pawn_versus_rook
//! [king and pawn versus king]: https://en.wikipedia.org/wiki/King_and_pawn_versus_king_endgame
//! [wrong rook pawn]: https://en.wikipedia.org/wiki/Wrong_rook_pawn

use crate::features::{advanced_pawn, cheb, king, square_info};
use crate::{is_black, role, Pos, BISHOP, KING, PAWN, ROOK};

/// A named position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pattern {
    Lucena,
    Philidor,
    Vancura,
    /// King and pawn against king: the attacking king stands on a key square.
    KeySquares,
    /// King and pawn against king: the defending king is outside the pawn's square.
    RunawayPawn,
    /// King and rook pawn against king: the defending king is in front of the pawn or in the corner.
    RookPawnCorner,
    /// King, bishop and rook pawn against king: the bishop is the wrong colour and the defending
    /// king is in the corner.
    WrongBishop,
}

impl Pattern {
    pub const ALL: [Pattern; 7] = [
        Pattern::Lucena,
        Pattern::Philidor,
        Pattern::Vancura,
        Pattern::KeySquares,
        Pattern::RunawayPawn,
        Pattern::RookPawnCorner,
        Pattern::WrongBishop,
    ];

    /// Stable identifier used in the data and the page.
    pub fn name(self) -> &'static str {
        match self {
            Pattern::Lucena => "lucena",
            Pattern::Philidor => "philidor",
            Pattern::Vancura => "vancura",
            Pattern::KeySquares => "key-squares",
            Pattern::RunawayPawn => "runaway-pawn",
            Pattern::RookPawnCorner => "rook-pawn-corner",
            Pattern::WrongBishop => "wrong-bishop",
        }
    }

    /// Result the textbook promises the *attacker* (the side with the pawn): 2 win, 1 draw.
    pub fn expected(self) -> usize {
        match self {
            Pattern::Lucena | Pattern::KeySquares | Pattern::RunawayPawn => 2,
            Pattern::Philidor
            | Pattern::Vancura
            | Pattern::RookPawnCorner
            | Pattern::WrongBishop => 1,
        }
    }
}

/// A pattern found in a position, and which side has the pawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub pattern: Pattern,
    pub attacker_black: bool,
}

/// Named positions that `pos` is an instance of (at most a few in practice). The material has to
/// be exactly right: king, rook and pawn against king and rook; king and pawn against king; or
/// king, bishop and pawn against king.
pub fn patterns(pos: &Pos) -> Vec<Found> {
    let mut pieces: Vec<(u8, bool, (i32, i32))> = Vec::new(); // (role, black, (file, rank))
    for (i, &p) in pos.sq.iter().enumerate() {
        if p != 0 {
            pieces.push((role(p), is_black(p), ((i % 8) as i32, (i / 8) as i32)));
        }
    }
    let count = |r: u8, black: bool| pieces.iter().filter(|p| p.0 == r && p.1 == black).count();
    let find = |r: u8, black: bool| {
        pieces
            .iter()
            .find(|p| p.0 == r && p.1 == black)
            .map(|p| p.2)
    };
    let pawns = count(PAWN, false) + count(PAWN, true);
    let both_kings = count(KING, false) == 1 && count(KING, true) == 1;
    match pieces.len() {
        5 if pawns == 1 && (0..2).all(|c| count(KING, c == 1) == 1 && count(ROOK, c == 1) == 1) => {
            rook_endings(&find)
        }
        3 if pawns == 1 && both_kings => pawn_ending(pos),
        4 if pawns == 1 => {
            let attacker_black = count(PAWN, true) == 1;
            if count(BISHOP, attacker_black) == 1 && both_kings {
                wrong_bishop(pos, attacker_black, find(BISHOP, attacker_black))
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// Lucena, Philidor and Vančura: king, rook and pawn against king and rook.
fn rook_endings(find: &dyn Fn(u8, bool) -> Option<(i32, i32)>) -> Vec<Found> {
    let pawn = find(PAWN, false)
        .map(|at| (at, false))
        .or_else(|| find(PAWN, true).map(|at| (at, true)));
    let (Some(((pf, praw), attacker_black)), [Some(k0), Some(k1)], [Some(r0), Some(r1)]) = (
        pawn,
        [find(KING, false), find(KING, true)],
        [find(ROOK, false), find(ROOK, true)],
    ) else {
        return Vec::new();
    };
    // Rank from the attacker's side.
    let rel = |(f, r): (i32, i32)| (f, if attacker_black { 7 - r } else { r });
    let pr = rel((pf, praw)).1;
    let (ak, dk) = if attacker_black { (k1, k0) } else { (k0, k1) };
    let (ar, dr) = if attacker_black { (r1, r0) } else { (r0, r1) };
    let (ak, dk, ar, dr) = (rel(ak), rel(dk), rel(ar), rel(dr));

    let mut out = Vec::new();
    let mut found = |pattern| {
        out.push(Found {
            pattern,
            attacker_black,
        })
    };

    // Lucena: a non-rook pawn on the 7th rank, the attacking king on its queening square, the
    // attacking rook cutting the defending king off by at least one file, and the defending
    // rook on the other side of the pawn.
    if (1..=6).contains(&pf) && pr == 6 && ak == (pf, 7) {
        let side = (dk.0 - pf).signum();
        let cut_off = side != 0 && (ar.0 - pf) * side > 0 && (dk.0 - ar.0) * side > 0;
        let rook_other_side = side != 0 && (dr.0 - pf) * side < 0;
        if cut_off && rook_other_side {
            found(Pattern::Lucena);
        }
    }

    // Philidor: the pawn is not past the attacker's 5th rank, the defending king is on the
    // queening rank on the pawn's file or next to it, the defending rook holds the attacker's
    // 6th rank, and the attacking king has not got past that rook.
    if (1..=4).contains(&pr) && dk.1 == 7 && (dk.0 - pf).abs() <= 1 && dr.1 == 5 && ak.1 <= 4 {
        found(Pattern::Philidor);
    }

    // Vančura: a rook pawn on the 6th rank, the attacking rook in front of it, the defending
    // rook attacking the pawn from the side along the 6th rank, and the defending king on the
    // 7th rank on the far side of its rook, near the opposite corner.
    if (pf == 0 || pf == 7) && pr == 5 && ar.0 == pf && ar.1 >= 6 && dr.1 == 5 && dr.0 != pf {
        let away = (dr.0 - pf).signum();
        if dk.1 == 6 && (dk.0 - dr.0) * away > 0 && (dk.0 - pf).abs() >= 6 {
            found(Pattern::Vancura);
        }
    }
    out
}

/// King and pawn against king: key squares, a runaway pawn and the rook-pawn corner.
fn pawn_ending(pos: &Pos) -> Vec<Found> {
    let Some(attacker_black) = [false, true]
        .into_iter()
        .find(|&b| advanced_pawn(pos, b).is_some())
    else {
        return Vec::new();
    };
    let Some((pf, pr, praw)) = advanced_pawn(pos, attacker_black) else {
        return Vec::new();
    };
    // Coordinates with ranks counted from the attacker's side.
    let rel = |(f, r): (i32, i32)| (f, if attacker_black { 7 - r } else { r });
    let ak = rel(king(pos, attacker_black));
    let dk_board = king(pos, !attacker_black);
    let dk = rel(dk_board);
    let defender_to_move = pos.white_to_move == attacker_black;
    let pawn = (pf, pr);
    let mut out = Vec::new();
    let mut found = |pattern| {
        out.push(Found {
            pattern,
            attacker_black,
        })
    };

    // Key squares (not for rook pawns): with the attacking king on one of them the pawn
    // promotes whoever is to move, as long as the defending king cannot simply take the pawn.
    if (1..=6).contains(&pf) {
        let squares: Vec<(i32, i32)> = match pr {
            1..=3 => (pf - 1..=pf + 1).map(|f| (f, pr + 2)).collect(),
            4 | 5 => (pf - 1..=pf + 1)
                .flat_map(|f| [(f, pr + 1), (f, pr + 2)])
                .collect(),
            _ => vec![(pf - 1, 6), (pf + 1, 6), (pf - 1, 7), (pf, 7), (pf + 1, 7)],
        };
        let pawn_hangs = cheb(dk, pawn) == 1 && cheb(ak, pawn) > 1;
        if squares.contains(&ak) && !pawn_hangs {
            found(Pattern::KeySquares);
        }
    }

    // Runaway pawn: the defending king is outside the pawn's square (counting the tempo when
    // it is the defender's move) and the attacking king is not standing in the pawn's way.
    if let Some(sq) = square_info(
        Some((pf, pr, praw)),
        attacker_black,
        dk_board,
        defender_to_move,
    ) {
        let in_the_way = ak.0 == pf && ak.1 > pr;
        if !sq.caught && !in_the_way {
            found(Pattern::RunawayPawn);
        }
    }

    // Rook-pawn corner: the defending king stands in front of a rook pawn, or on the queening
    // rank next to the queening square, and cannot be driven away.
    if pf == 0 || pf == 7 {
        let in_front = dk.0 == pf && dk.1 > pr;
        let corner = dk.1 == 7 && (dk.0 - pf).abs() == 1;
        if in_front || corner {
            found(Pattern::RookPawnCorner);
        }
    }
    out
}

/// Wrong-coloured bishop: king, bishop and rook pawn against king, where the bishop does not
/// control the queening square and the defending king is in or next to the corner.
fn wrong_bishop(pos: &Pos, attacker_black: bool, bishop: Option<(i32, i32)>) -> Vec<Found> {
    let (Some(b), Some((pf, _, _))) = (bishop, advanced_pawn(pos, attacker_black)) else {
        return Vec::new();
    };
    if pf != 0 && pf != 7 {
        return Vec::new();
    }
    let promo = (pf, if attacker_black { 0 } else { 7 });
    let wrong_colour = (b.0 + b.1) % 2 != (promo.0 + promo.1) % 2;
    if wrong_colour && cheb(king(pos, !attacker_black), promo) <= 1 {
        vec![Found {
            pattern: Pattern::WrongBishop,
            attacker_black,
        }]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(fen: &str) -> Vec<Pattern> {
        patterns(&Pos::from_fen(fen).unwrap())
            .into_iter()
            .map(|f| f.pattern)
            .collect()
    }

    #[test]
    fn the_textbook_diagrams_match() {
        // Lucena diagram (Wikipedia): Kb8 Pb7 Rc1 against Kd8 Ra2, either side to move.
        assert_eq!(p("1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1"), [Pattern::Lucena]);
        assert_eq!(p("1K1k4/1P6/8/8/8/8/r7/2R5 b - - 0 1"), [Pattern::Lucena]);
        // Philidor diagram: Black defends against White's e4 pawn with Ke8 and Rb6.
        assert_eq!(p("4k3/7R/1r6/5K2/4P3/8/8/8 b - - 0 1"), [Pattern::Philidor]);
        // Vančura diagram: Ra8 Pa6 Kc4 against Kg7 Rf6.
        assert_eq!(p("R7/6k1/P4r2/8/2K5/8/8/8 w - - 0 1"), [Pattern::Vancura]);
    }

    #[test]
    fn colours_and_mirror_images_do_not_matter() {
        // Lucena with colours swapped and the board turned over (black pawn on b2).
        let f = patterns(&Pos::from_fen("2r5/R7/8/8/8/8/1p6/1k1K4 b - - 0 1").unwrap());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].pattern, Pattern::Lucena);
        assert!(f[0].attacker_black);
        // Mirrored a<->h: pawn g7, king g8, defending king e8, rook f1, defending rook h2.
        assert_eq!(p("4k1K1/6P1/8/8/8/8/7r/5R2 w - - 0 1"), [Pattern::Lucena]);
        // Vančura mirrored: pawn h6, rook h8, defending rook c6, king b7.
        assert_eq!(p("7R/1k6/2r4P/8/5K2/8/8/8 w - - 0 1"), [Pattern::Vancura]);
    }

    #[test]
    fn near_misses_do_not_match() {
        // Lucena needs a non-rook pawn: a7 does not count.
        assert!(p("K1k5/P7/8/8/8/8/6r1/4R3 w - - 0 1").is_empty());
        // The defending king is not cut off: it stands on the other side of the pawn from the rook.
        assert!(p("1K6/1P6/k7/8/8/8/r7/2R5 w - - 0 1").is_empty());
        // Pawn on the 6th rank is not Lucena, and a Philidor rook on the wrong rank is not Philidor.
        assert!(p("1K1k4/8/1P6/8/8/8/r7/2R5 w - - 0 1").is_empty());
        assert!(p("4k3/7R/8/5K2/4P3/8/1r6/8 b - - 0 1").is_empty());
        // Vančura with the king on f7 (not near the corner) is excluded.
        assert!(p("R7/5k2/P4r2/8/2K5/8/8/8 w - - 0 1").is_empty());
        // Other material never matches.
        assert!(p("1K1k4/1P6/8/8/8/8/r7/2B5 w - - 0 1").is_empty());
        assert!(p("1K1k4/1P6/8/8/8/8/rp6/2R5 w - - 0 1").is_empty());
    }

    #[test]
    fn pawn_endings_match_their_textbook_positions() {
        // Key squares: pawn e4, the king on e6 (two ranks ahead) wins with either side to move.
        assert_eq!(p("8/8/4K3/8/4P3/8/8/k7 w - - 0 1"), [Pattern::KeySquares]);
        assert_eq!(p("8/8/4K3/8/4P3/8/8/k7 b - - 0 1"), [Pattern::KeySquares]);
        // ...but not from behind the pawn, and not with a rook pawn (a4, Kb6: not covered).
        assert!(p("8/8/8/4K3/4P3/8/8/k7 w - - 0 1").is_empty());
        assert!(!p("8/8/1K6/8/P7/8/8/k7 w - - 0 1").contains(&Pattern::KeySquares));
        // Pawn on the 6th: the squares touching it on the 7th and 8th ranks are key squares.
        assert!(p("8/2K5/3P4/8/8/8/8/7k w - - 0 1").contains(&Pattern::KeySquares));
        // A king on a key square does not help if the defending king takes the pawn.
        assert!(p("8/8/4K3/8/3kP3/8/8/8 b - - 0 1").is_empty());
        // Runaway pawn: the defending king is far outside the square.
        assert_eq!(p("8/8/8/8/4P3/8/8/k6K w - - 0 1"), [Pattern::RunawayPawn]);
        // Inside the square (a8 against pawn e4, White to move) the pawn is caught.
        assert!(p("k7/8/8/8/4P3/8/8/7K w - - 0 1").is_empty());
        // The defender's move gives it a tempo: king a3 is outside with White to move, inside
        // with Black to move.
        assert!(p("8/8/8/8/4P3/k7/8/7K w - - 0 1").contains(&Pattern::RunawayPawn));
        assert!(!p("8/8/8/8/4P3/k7/8/7K b - - 0 1").contains(&Pattern::RunawayPawn));
        // The attacking king standing in the pawn's way is not a runaway pawn.
        assert!(!p("8/8/4K3/4P3/8/8/8/k7 w - - 0 1").contains(&Pattern::RunawayPawn));
        // Rook-pawn corner: the defending king in front of the pawn (a8 against a5).
        assert_eq!(p("k7/8/8/P7/8/8/8/K7 w - - 0 1"), [Pattern::RookPawnCorner]);
        // Mirrored (h-file) and colour-swapped (black pawn h4, black king h1... defender on h1).
        assert_eq!(p("7k/8/8/7P/8/8/8/7K w - - 0 1"), [Pattern::RookPawnCorner]);
        let f = patterns(&Pos::from_fen("k7/8/8/8/p7/8/8/K7 b - - 0 1").unwrap());
        assert!(f
            .iter()
            .any(|x| x.pattern == Pattern::RookPawnCorner && x.attacker_black));
        // The defending king far from the corner: not a corner draw.
        assert!(p("8/8/8/P7/8/8/8/k6K w - - 0 1")
            .iter()
            .all(|x| *x != Pattern::RookPawnCorner));
    }

    #[test]
    fn the_wrong_bishop_needs_the_wrong_colour_and_the_corner() {
        // Müller and Lamprecht: Ka8 against Kb6, Be7, pawn a6 (the bishop cannot control a8).
        assert_eq!(p("k7/4B3/PK6/8/8/8/8/8 w - - 0 1"), [Pattern::WrongBishop]);
        // The right-coloured bishop (d7 controls a8): not this pattern.
        assert!(p("k7/3B4/PK6/8/8/8/8/8 w - - 0 1").is_empty());
        // Mednis: the defending king on h6 is too far from the corner h8.
        assert!(p("5K2/5B2/7k/7P/8/8/8/8 w - - 0 1").is_empty());
        // A knight pawn is not a rook pawn.
        assert!(p("1k6/4B3/1PK5/8/8/8/8/8 w - - 0 1").is_empty());
    }

    #[test]
    fn material_must_be_exact() {
        // Two pawns, or an extra piece, never match.
        assert!(p("8/8/4K3/8/4P3/8/4P3/k7 w - - 0 1").is_empty());
        assert!(p("k7/8/8/P7/8/8/8/K1N5 w - - 0 1").is_empty());
        assert!(p("k7/8/8/P7/8/8/8/K1BB4 w - - 0 1").is_empty());
    }

    #[test]
    fn expected_results_follow_the_textbook() {
        assert_eq!(Pattern::Lucena.expected(), 2);
        assert_eq!(Pattern::Philidor.expected(), 1);
        assert_eq!(Pattern::Vancura.expected(), 1);
        assert_eq!(Pattern::KeySquares.expected(), 2);
        assert_eq!(Pattern::RunawayPawn.expected(), 2);
        assert_eq!(Pattern::RookPawnCorner.expected(), 1);
        assert_eq!(Pattern::WrongBishop.expected(), 1);
        let names: Vec<_> = Pattern::ALL.iter().map(|x| x.name()).collect();
        assert_eq!(
            names,
            [
                "lucena",
                "philidor",
                "vancura",
                "key-squares",
                "runaway-pawn",
                "rook-pawn-corner",
                "wrong-bishop"
            ]
        );
    }
}
