//! WASM interface to [`endgames_core`], with no JS-glue generator.
//!
//! Protocol (all strings UTF-8):
//! 1. JS calls `alloc(n)`, writes the FEN into linear memory at the returned pointer.
//! 2. JS calls `analyze(ptr, n)`; it returns `0` on success, `1` on error. `dealloc(ptr, n)` frees the input.
//! 3. JS reads `result_len()` bytes at `result_ptr()`: a JSON object
//!    `{"ok":true,"signature":..,"features":[..],"coarse":[..],"swapped":bool,"explain":{..},"key":"<hex>","version":"<hex>"}` or
//!    `{"ok":false,"error":..}`.
//!
//! `explain` (see [`endgames_core::explain`]) describes the position exactly as given, not the
//! canonical one, so the page can draw it on the board: the most advanced pawn of each colour
//! (`sq`, `promo`, `steps`, `reach`, `caught`), the king squares and their distance, and the
//! opposition parity. Squares are `rank * 8 + file` with a1 = 0. Everything else in the
//! document is invariant under the symmetries the class key ignores; `explain` is not. The same
//! holds for `patterns`: the named rook-ending positions (Lucena, Philidor, Vančura) the position
//! is an instance of, each with `attacker_black` (which side has the pawn).
//!
//! The same [`analyze_json`] function is unit-tested natively, so the browser and the
//! offline pipeline share one code path.

use endgames_core::{
    canonicalize, coarse, explain, features, in_check, patterns, Error, Pos, State, FEATURE_VERSION,
};

/// The rules for a position, as JSON: `{"ok":true,"fen":..,"check":bool,"status":..,"moves":[..]}`
/// where `status` is `ongoing`, `checkmate`, `stalemate`, `insufficient` or `fifty`, and each
/// move is `{"from":..,"to":..,"promo":..,"san":"..","fen":".."}`: squares as `rank * 8 + file`,
/// `promo` the role a pawn becomes (2 knight, 3 bishop, 4 rook, 5 queen) or 0, and `fen` the
/// position after the move, so playing is just picking a move. The FEN may carry the en passant
/// square, the half-move clock and the move number after the castling field.
pub fn legal_json(fen: &str) -> (bool, String) {
    match State::from_fen(fen) {
        Ok(state) => {
            let moves = state
                .legal_moves()
                .iter()
                .map(|&m| {
                    format!(
                        "{{\"from\":{},\"to\":{},\"promo\":{},\"san\":\"{}\",\"fen\":\"{}\"}}",
                        m.from,
                        m.to,
                        m.promo,
                        state.san(m),
                        state.play(m).to_fen()
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            (
                true,
                format!(
                    "{{\"ok\":true,\"fen\":\"{}\",\"check\":{},\"status\":\"{}\",\"moves\":[{}]}}",
                    state.to_fen(),
                    in_check(&state.pos, !state.pos.white_to_move),
                    state.status().name(),
                    moves
                ),
            )
        }
        Err(e) => (
            false,
            format!("{{\"ok\":false,\"error\":\"{}\"}}", error_text(&e)),
        ),
    }
}

fn error_text(e: &Error) -> &'static str {
    match e {
        Error::BadFen(m) => m,
        Error::Castling => "castling rights present: not an endgame class position",
        Error::BadKings => "each side needs exactly one king",
    }
}

/// Analyse a FEN and return the JSON document described in the crate docs.
pub fn analyze_json(fen: &str) -> (bool, String) {
    let result = Pos::from_fen(fen).and_then(|pos| canonicalize(&pos).map(|c| (pos, c)));
    match result {
        Ok((pos, c)) => {
            let f = features(&c);
            let list = |v: &[i8]| {
                v.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let key: String = c.key.iter().map(|b| format!("{b:02x}")).collect();
            // The colour swap keeps the player to move the same but toggles the side to move.
            let swapped = c.pos.white_to_move != pos.white_to_move;
            // What the board overlays draw, on the position exactly as the user set it up.
            let ex = explain(&pos);
            let pawns = ex
                .pawns
                .iter()
                .map(|p| {
                    format!(
                        "{{\"sq\":{},\"black\":{},\"promo\":{},\"steps\":{},\"reach\":{},\"caught\":{}}}",
                        p.sq, p.black, p.promo, p.steps, p.reach, p.caught
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            // Named positions (Lucena, Philidor, Vancura) the position is an instance of.
            let named = patterns(&pos)
                .iter()
                .map(|f| {
                    format!(
                        "{{\"name\":\"{}\",\"attacker_black\":{}}}",
                        f.pattern.name(),
                        f.attacker_black
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            (
                true,
                format!(
                    "{{\"ok\":true,\"signature\":\"{}\",\"features\":[{}],\"coarse\":[{}],\"swapped\":{},\"explain\":{{\"pawns\":[{}],\"kings\":[{},{}],\"king_dist\":{},\"opposition\":{}}},\"patterns\":[{}],\"key\":\"{}\",\"version\":\"{:016x}\"}}",
                    c.signature,
                    list(&f),
                    list(&coarse(&f)),
                    swapped,
                    pawns,
                    ex.kings[0],
                    ex.kings[1],
                    ex.king_dist,
                    ex.opposition,
                    named,
                    key,
                    FEATURE_VERSION
                ),
            )
        }
        Err(e) => {
            let msg = match e {
                Error::BadFen(m) => format!("invalid FEN: {m}"),
                Error::Castling => {
                    "castling rights present: not an endgame class position".to_string()
                }
                Error::BadKings => "each side needs exactly one king".to_string(),
            };
            (false, format!("{{\"ok\":false,\"error\":\"{msg}\"}}"))
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod ffi {
    use super::{analyze_json, legal_json};
    use std::cell::UnsafeCell;

    struct Out(UnsafeCell<Vec<u8>>);
    // SAFETY: wasm32-unknown-unknown is single-threaded here.
    unsafe impl Sync for Out {}
    static OUT: Out = Out(UnsafeCell::new(Vec::new()));

    #[no_mangle]
    pub extern "C" fn alloc(n: usize) -> *mut u8 {
        let mut v = Vec::<u8>::with_capacity(n);
        let p = v.as_mut_ptr();
        std::mem::forget(v);
        p
    }

    /// # Safety
    /// `p` and `n` must come from a matching `alloc(n)` call.
    #[no_mangle]
    pub unsafe extern "C" fn dealloc(p: *mut u8, n: usize) {
        drop(Vec::from_raw_parts(p, 0, n));
    }

    /// # Safety
    /// `p..p+n` must be readable memory, e.g. from `alloc`.
    #[no_mangle]
    pub unsafe extern "C" fn analyze(p: *const u8, n: usize) -> i32 {
        run(p, n, analyze_json)
    }

    /// The legal moves and status of a FEN, as JSON (see `legal_json`).
    ///
    /// # Safety
    /// `p..p+n` must be readable memory, e.g. from `alloc`.
    #[no_mangle]
    pub unsafe extern "C" fn legal(p: *const u8, n: usize) -> i32 {
        run(p, n, legal_json)
    }

    unsafe fn run(p: *const u8, n: usize, f: fn(&str) -> (bool, String)) -> i32 {
        let bytes = std::slice::from_raw_parts(p, n);
        let (ok, json) = match std::str::from_utf8(bytes) {
            Ok(s) => f(s),
            Err(_) => (
                false,
                "{\"ok\":false,\"error\":\"input is not UTF-8\"}".to_string(),
            ),
        };
        *OUT.0.get() = json.into_bytes();
        i32::from(!ok)
    }

    #[no_mangle]
    pub extern "C" fn result_ptr() -> *const u8 {
        unsafe { (*OUT.0.get()).as_ptr() }
    }

    #[no_mangle]
    pub extern "C" fn result_len() -> usize {
        unsafe { (*OUT.0.get()).len() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_legal_moves_with_notation_and_the_position_after_each() {
        let (ok, j) = legal_json("4k3/4P3/8/8/8/8/8/4K3 w - - 0 1");
        assert!(ok, "{j}");
        assert!(j.contains("\"status\":\"ongoing\"") && j.contains("\"check\":false"));
        // Pushing the pawn is blocked by nothing: e8 is the black king's square, so no
        // promotion; the pawn can go nowhere but the king can move.
        assert!(j.contains("\"san\":\"Kd2\""), "{j}");
        assert!(!j.contains("e8="), "{j}");
        let (_, p) = legal_json("8/4P1k1/8/8/8/8/8/K7 w - - 0 1");
        assert!(
            p.contains("\"san\":\"e8=N+\"") && p.contains("\"promo\":5"),
            "{p}"
        );
        assert!(
            p.contains("\"fen\":\"4N3/6k1/8/8/8/8/8/K7 b - - 0 1\""),
            "{p}"
        );
    }

    #[test]
    fn reports_check_mate_and_stalemate() {
        let (_, c) = legal_json("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1");
        assert!(
            c.contains("\"check\":true") && c.contains("\"status\":\"ongoing\""),
            "{c}"
        );
        let (_, m) = legal_json("R6k/8/6K1/8/8/8/8/8 b - - 0 1");
        assert!(
            m.contains("\"status\":\"checkmate\"") && m.contains("\"moves\":[]"),
            "{m}"
        );
        let (_, s) = legal_json("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert!(s.contains("\"status\":\"stalemate\""), "{s}");
        let (ok, e) = legal_json("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1");
        assert!(!ok && e.contains("just moved"), "{e}");
    }

    #[test]
    fn ok_result_is_valid_shape() {
        let (ok, j) = analyze_json("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
        assert!(ok);
        assert!(j.starts_with("{\"ok\":true,\"signature\":\"KPvK\""));
        assert!(j.contains(&format!("\"version\":\"{:016x}\"", FEATURE_VERSION)));
    }

    #[test]
    fn reports_coarse_key_and_colour_swap() {
        // White has the extra pawn: no swap needed. Black has it: swapped.
        let (_, a) = analyze_json("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
        let (_, b) = analyze_json("8/4p3/8/3k4/8/8/5K2/8 b - - 0 1");
        assert!(a.contains("\"swapped\":false"), "{a}");
        assert!(b.contains("\"swapped\":true"), "{b}");
        assert!(a.contains("\"coarse\":["));
    }

    /// The JSON without the `explain` part, which describes the position as given.
    fn class_part(json: &str) -> String {
        let start = json.find("\"explain\":").unwrap();
        let end = json.find(",\"key\"").unwrap();
        format!("{}{}", &json[..start], &json[end..])
    }

    #[test]
    fn names_the_textbook_positions() {
        // Lucena diagram, and its colour-swapped, turned-over twin.
        let (_, a) = analyze_json("1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1");
        assert!(
            a.contains("\"patterns\":[{\"name\":\"lucena\",\"attacker_black\":false}]"),
            "{a}"
        );
        let (_, b) = analyze_json("2r5/R7/8/8/8/8/1p6/1k1K4 b - - 0 1");
        assert!(
            b.contains("\"patterns\":[{\"name\":\"lucena\",\"attacker_black\":true}]"),
            "{b}"
        );
        // Colours swapped: the class is the same (so is the swap flag logic), the naming is not.
        assert!(a.contains("\"signature\":\"KRPvKR\"") && b.contains("\"signature\":\"KRPvKR\""));
    }

    #[test]
    fn symmetric_inputs_give_identical_class_json() {
        let a = analyze_json("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
        // Same position mirrored a<->h.
        let b = analyze_json("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1");
        assert_eq!(class_part(&a.1), class_part(&b.1));
        // The overlay facts follow the position as given, so they differ.
        assert_ne!(a.1, b.1);
    }

    #[test]
    fn explains_the_position_as_given() {
        // White pawn e5, black king h8, white to move: the king is inside the square.
        let (ok, j) = analyze_json("7k/8/8/4P3/8/8/8/K7 w - - 0 1");
        assert!(ok);
        assert!(
            j.contains("\"explain\":{\"pawns\":[{\"sq\":36,\"black\":false,\"promo\":60,\"steps\":3,\"reach\":3,\"caught\":true}],\"kings\":[0,63],\"king_dist\":7,\"opposition\":false}"),
            "{j}"
        );
        // No named position here: an empty list.
        assert!(j.contains("\"patterns\":[]"), "{j}");
        // No pawns: an empty list.
        let (_, k) = analyze_json("8/8/8/3k4/8/3K4/8/8 w - - 0 1");
        assert!(
            k.contains("\"pawns\":[]") && k.contains("\"opposition\":true"),
            "{k}"
        );
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        assert!(!analyze_json("nonsense").0);
        let (ok, j) = analyze_json("r3k3/8/8/8/8/8/8/4K3 w q - 0 1");
        assert!(!ok && j.contains("castling"));
    }
}
