//! WASM interface to [`endgames_core`], with no JS-glue generator.
//!
//! Protocol (all strings UTF-8):
//! 1. JS calls `alloc(n)`, writes the FEN into linear memory at the returned pointer.
//! 2. JS calls `analyze(ptr, n)`; it returns `0` on success, `1` on error. `dealloc(ptr, n)` frees the input.
//! 3. JS reads `result_len()` bytes at `result_ptr()`: a JSON object
//!    `{"ok":true,"signature":..,"features":[..],"coarse":[..],"swapped":bool,"key":"<hex>","version":"<hex>"}` or
//!    `{"ok":false,"error":..}`.
//!
//! The same [`analyze_json`] function is unit-tested natively, so the browser and the
//! offline pipeline share one code path.

use endgames_core::{canonicalize, coarse, features, Error, Pos, FEATURE_VERSION};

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
            (
                true,
                format!(
                    "{{\"ok\":true,\"signature\":\"{}\",\"features\":[{}],\"coarse\":[{}],\"swapped\":{},\"key\":\"{}\",\"version\":\"{:016x}\"}}",
                    c.signature,
                    list(&f),
                    list(&coarse(&f)),
                    swapped,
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
    use super::analyze_json;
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
        let bytes = std::slice::from_raw_parts(p, n);
        let (ok, json) = match std::str::from_utf8(bytes) {
            Ok(s) => analyze_json(s),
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

    #[test]
    fn symmetric_inputs_give_identical_json() {
        let a = analyze_json("8/5k2/8/8/3K4/8/4P3/8 w - - 0 1");
        // Same position mirrored a<->h.
        let b = analyze_json("8/2k5/8/8/4K3/8/3P4/8 w - - 0 1");
        assert_eq!(a, b);
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        assert!(!analyze_json("nonsense").0);
        let (ok, j) = analyze_json("r3k3/8/8/8/8/8/8/4K3 w q - 0 1");
        assert!(!ok && j.contains("castling"));
    }
}
