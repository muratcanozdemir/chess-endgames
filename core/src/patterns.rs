//! Named positions from rook-and-pawn against rook endings: Lucena, Philidor and Vančura.
//!
//! These are *textbook* positions with exact definitions, so few real positions match them; the
//! pipeline measures how often the tablebase agrees with the textbook verdict
//! ([`Pattern::expected`]) and publishes that number, so a wrong detector shows up in the data.
//!
//! Definitions follow the Wikipedia articles on the [Lucena position], the [Philidor position]
//! and [rook and pawn versus rook]. The attacker is the side with the pawn; ranks are counted
//! from the attacker's side (rank 0 is its first rank), files from the a-file.
//!
//! The Vančura definition was read from a summary of the article, not its verbatim text, and is
//! the least certain of the three: it is deliberately narrow (the diagram's geometry), and the
//! tablebase agreement rate is what vouches for it.
//!
//! [Lucena position]: https://en.wikipedia.org/wiki/Lucena_position
//! [Philidor position]: https://en.wikipedia.org/wiki/Philidor_position
//! [rook and pawn versus rook]: https://en.wikipedia.org/wiki/Rook_and_pawn_versus_rook

use crate::{is_black, role, Pos, KING, PAWN, ROOK};

/// A named position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pattern {
    Lucena,
    Philidor,
    Vancura,
}

impl Pattern {
    pub const ALL: [Pattern; 3] = [Pattern::Lucena, Pattern::Philidor, Pattern::Vancura];

    /// Stable identifier used in the data and the page.
    pub fn name(self) -> &'static str {
        match self {
            Pattern::Lucena => "lucena",
            Pattern::Philidor => "philidor",
            Pattern::Vancura => "vancura",
        }
    }

    /// Result the textbook promises the *attacker* (the side with the pawn): 2 win, 1 draw.
    pub fn expected(self) -> usize {
        match self {
            Pattern::Lucena => 2,
            Pattern::Philidor | Pattern::Vancura => 1,
        }
    }
}

/// A pattern found in a position, and which side has the pawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub pattern: Pattern,
    pub attacker_black: bool,
}

/// Named positions that `pos` is an instance of (at most one in practice). Only positions with
/// exactly king, rook and pawn against king and rook can match.
pub fn patterns(pos: &Pos) -> Vec<Found> {
    // Square (file, rank) of each piece; bail out unless the material is exactly right.
    let mut pawn = None;
    let mut kings = [None; 2];
    let mut rooks = [None; 2];
    for (i, &p) in pos.sq.iter().enumerate() {
        if p == 0 {
            continue;
        }
        let at = ((i % 8) as i32, (i / 8) as i32);
        let side = usize::from(is_black(p));
        let slot = match role(p) {
            KING => &mut kings[side],
            ROOK => &mut rooks[side],
            PAWN if pawn.is_none() => {
                pawn = Some((at, side));
                continue;
            }
            _ => return Vec::new(),
        };
        if slot.is_some() {
            return Vec::new();
        }
        *slot = Some(at);
    }
    let (Some(((pf, praw), attacker)), [Some(k0), Some(k1)], [Some(r0), Some(r1)]) =
        (pawn, kings, rooks)
    else {
        return Vec::new();
    };
    let attacker_black = attacker == 1;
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
    fn expected_results_follow_the_textbook() {
        assert_eq!(Pattern::Lucena.expected(), 2);
        assert_eq!(Pattern::Philidor.expected(), 1);
        assert_eq!(Pattern::Vancura.expected(), 1);
        let names: Vec<_> = Pattern::ALL.iter().map(|x| x.name()).collect();
        assert_eq!(names, ["lucena", "philidor", "vancura"]);
    }
}
