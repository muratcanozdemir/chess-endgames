//! The rules in `endgames-core` (written for the browser) checked against `shakmaty` on random
//! games: at every position the legal moves, their notation, the resulting FEN and the game
//! status must agree.

use endgames_core::{Move, State, Status};
use shakmaty::{
    fen::Fen, san::SanPlus, uci::UciMove, CastlingMode, Chess, EnPassantMode, Position,
};

/// Deterministic pseudo-random numbers (no extra dependency).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn uci(m: Move) -> String {
    let name = |sq: u8| format!("{}{}", (b'a' + sq % 8) as char, sq / 8 + 1);
    let promo = match m.promo {
        2 => "n",
        3 => "b",
        4 => "r",
        5 => "q",
        _ => "",
    };
    format!("{}{}{}", name(m.from), name(m.to), promo)
}

fn shakmaty_pos(fen: &str) -> Chess {
    fen.parse::<Fen>()
        .unwrap()
        .into_position(CastlingMode::Standard)
        .unwrap()
}

/// Positions without castling rights: pawns about to promote or capture en passant, rooks,
/// bishops and knights, queens, and a few that are already mate or stalemate.
const STARTS: &[&str] = &[
    "4k3/4P3/8/8/8/8/8/4K3 w - - 0 1",
    "4k3/8/8/8/8/8/p7/4K3 b - - 0 1",
    "8/4P1k1/8/8/8/8/8/K7 w - - 0 1",
    "4k3/pppp4/8/8/8/8/PPPP4/4K3 w - - 0 1",
    "4k3/1p4p1/8/2P3P1/8/8/8/4K3 w - - 0 1",
    "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
    "8/8/8/KPp4r/8/8/8/7k w - c6 0 1",
    "r3k3/8/8/8/8/8/8/R3K3 w - - 0 1",
    "3k4/8/8/8/8/8/4R3/R3K3 w - - 0 1",
    "4k3/8/8/8/3q4/8/3Q4/4K3 w - - 0 1",
    "2k5/8/8/3b4/8/2N5/8/4K1B1 w - - 0 1",
    "4k3/8/4n3/8/8/3B4/8/4K3 b - - 0 1",
    "8/8/8/8/8/5k2/4p3/4K3 b - - 0 1",
    "7k/8/8/8/8/8/5q2/K7 w - - 0 1",
    "4k3/8/8/8/8/8/3pp3/R3K3 w - - 0 1",
    "8/P6k/8/8/8/8/6Kp/8 w - - 0 1",
    // Queen and rook against a bare king mate (or stalemate) quickly; the pawn starts give an
    // en passant capture a chance to arise.
    "8/8/8/8/8/2k5/8/K6Q w - - 0 1",
    "8/8/8/8/8/2k5/8/K6R w - - 0 1",
    "8/8/8/4k3/8/8/8/R3K2Q w - - 0 1",
    "4k3/8/8/8/1p1p4/8/2P5/4K3 w - - 0 1",
    "4k3/2p5/8/1P1P4/8/8/8/4K3 b - - 0 1",
];

#[test]
fn legal_moves_notation_fen_and_status_agree_with_shakmaty() {
    let mut rng = Lcg(0x5eed);
    let (mut positions, mut promotions, mut en_passant, mut mates, mut stalemates, mut draws) =
        (0, 0, 0, 0, 0, 0);
    for round in 0..20 {
        for start in STARTS {
            let mut ours =
                State::from_fen(start).unwrap_or_else(|e| panic!("start {start}: {e:?}"));
            let mut theirs = shakmaty_pos(start);
            for ply in 0..160 {
                positions += 1;
                // Same position?
                let their_fen = Fen::from_position(&theirs, EnPassantMode::Legal).to_string();
                assert_eq!(
                    ours.to_fen(),
                    their_fen,
                    "fen after {ply} plies from {start} (round {round})"
                );

                // Same legal moves, same notation.
                let our_moves = ours.legal_moves();
                let mut a: Vec<(String, String)> =
                    our_moves.iter().map(|&m| (uci(m), ours.san(m))).collect();
                let their_moves = theirs.legal_moves();
                let mut b: Vec<(String, String)> = their_moves
                    .iter()
                    .map(|m| {
                        (
                            UciMove::from_move(*m, CastlingMode::Standard).to_string(),
                            SanPlus::from_move(theirs.clone(), *m).to_string(),
                        )
                    })
                    .collect();
                a.sort();
                b.sort();
                assert_eq!(a, b, "moves from {their_fen}");

                // Same verdict.
                let status = ours.status();
                assert_eq!(
                    status == Status::Checkmate,
                    theirs.is_checkmate(),
                    "mate in {their_fen}"
                );
                assert_eq!(
                    status == Status::Stalemate,
                    theirs.is_stalemate(),
                    "stalemate in {their_fen}"
                );
                if status == Status::InsufficientMaterial {
                    assert!(
                        theirs.is_insufficient_material(),
                        "insufficient in {their_fen}"
                    );
                }
                match status {
                    Status::Checkmate => mates += 1,
                    Status::Stalemate => stalemates += 1,
                    Status::InsufficientMaterial | Status::FiftyMoves => draws += 1,
                    Status::Ongoing => {}
                }
                if status != Status::Ongoing || our_moves.is_empty() {
                    break;
                }

                // Play the same random move on both.
                let pick = rng.next(our_moves.len());
                let m = our_moves[pick];
                if m.promo != 0 {
                    promotions += 1;
                }
                if ours.san(m).contains('x') && ours.pos.sq[m.to as usize] == 0 {
                    en_passant += 1;
                }
                let want = uci(m);
                let theirs_m = *their_moves
                    .iter()
                    .find(|t| UciMove::from_move(**t, CastlingMode::Standard).to_string() == want)
                    .unwrap();
                ours = ours.play(m);
                theirs.play_unchecked(theirs_m);
            }
        }
    }
    println!("{positions} positions, {promotions} promotions, {en_passant} en passant captures, {mates} mates, {stalemates} stalemates, {draws} other draws");
    // The walk has to reach the interesting cases, or the agreement above proves little.
    assert!(positions > 10_000, "{positions}");
    assert!(promotions > 100, "{promotions}");
    assert!(en_passant >= 3, "{en_passant}");
    assert!(mates >= 10, "{mates}");
    assert!(stalemates >= 5, "{stalemates}");
}
