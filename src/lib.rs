//! umask — file-creation mask engine for SigmaOS.
//!
//! Parses and renders umask values in octal and symbolic (`-S`)
//! forms, computes effective creation modes (`mode & !umask`),
//! and wraps `umask(2)` for get/set. As a standalone binary the
//! set path only affects its own process — the durable value of
//! this component is the reusable parsing/masking logic.
//!
//! Inspired by POSIX `umask` shell builtin semantics; clean-room Rust.

use std::io;

/// umask errors.
#[derive(Debug, thiserror::Error)]
pub enum UmaskError {
    /// Invalid mask string.
    #[error("invalid mask '{0}'")]
    InvalidMask(String),
    /// Invalid symbolic mode.
    #[error("invalid symbolic mode '{0}'")]
    InvalidSymbolic(String),
    /// I/O failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
}

/// Parse an octal umask string (`022`, `0022`, `0o22`) into mode bits.
/// Rejects values with bits outside `0o7777`.
pub fn parse_octal(s: &str) -> Result<u32, UmaskError> {
    let t = s.trim();
    let digits = t
        .strip_prefix("0o")
        .or_else(|| t.strip_prefix("0O"))
        .unwrap_or(t);
    if digits.is_empty() || !digits.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(UmaskError::InvalidMask(s.to_string()));
    }
    let v = u32::from_str_radix(digits, 8).map_err(|_| UmaskError::InvalidMask(s.to_string()))?;
    if v > 0o7777 {
        return Err(UmaskError::InvalidMask(s.to_string()));
    }
    Ok(v)
}

/// Parse a symbolic umask against a base mask, returning the new mask.
///
/// Symbolic modes describe the permissions that remain *allowed* after
/// masking (what `umask -S` prints): `u=rwx,g=rx,o=rx` corresponds to
/// mask `0022`. `=` replaces a who's allowed bits, `+` adds, `-`
/// removes; a clause with no who defaults to `a`. Ops apply per
/// who-class against `base`; unspecified classes keep `base`.
///
/// Supported perm letters: `r w x X` (X behaves as x). Special bits
/// (`s`/`t`) and who-copy letters (`u`/`g`/`o` in perm position) are
/// rejected — see STATUS.md.
pub fn parse_symbolic(s: &str, base: u32) -> Result<u32, UmaskError> {
    // allowed[w] = permission bits still permitted for class w (0..2)
    let mut allowed = [0o7u32; 3];
    for (i, slot) in allowed.iter_mut().enumerate() {
        *slot = (!(base >> (6 - 3 * i))) & 0o7;
    }
    let mut touched = [false; 3];

    for clause in s.split(',') {
        let clause = clause.trim();
        if clause.is_empty() {
            continue;
        }
        let op_pos = clause
            .char_indices()
            .find(|(_, c)| matches!(c, '+' | '-' | '='))
            .map(|(i, _)| i);
        let (who_part, op, perm_part) = match op_pos {
            Some(i) => {
                let op = clause[i..].chars().next().unwrap();
                (&clause[..i], op, &clause[i + op.len_utf8()..])
            }
            None => ("", '=', clause),
        };
        // empty perm part (e.g. `o=`) means "allow nothing" — valid.
        let mut classes: Vec<usize> = Vec::new(); // 0=u 1=g 2=o
        let who = if who_part.is_empty() { "a" } else { who_part };
        for c in who.chars() {
            match c {
                'u' => classes.push(0),
                'g' => classes.push(1),
                'o' => classes.push(2),
                'a' => classes.extend([0, 1, 2]),
                _ => return Err(UmaskError::InvalidSymbolic(s.to_string())),
            }
        }
        let bits = parse_perm_bits(perm_part)?;
        for &cl in &classes {
            touched[cl] = true;
            match op {
                '=' => allowed[cl] = bits & 0o7,
                '+' => allowed[cl] |= bits & 0o7,
                '-' => allowed[cl] &= !(bits & 0o7) & 0o7,
                _ => unreachable!(),
            }
        }
    }
    let mut mask = base; // untouched classes keep base mask bits
    for (i, t) in touched.iter().enumerate() {
        if *t {
            let shift = 6 - 3 * i;
            mask &= !(0o7 << shift);
            mask |= (!allowed[i] & 0o7) << shift;
        }
    }
    Ok(mask & 0o7777)
}

/// Parse a permission fragment (`rwX`, `r-x`, etc.) into 3-bit class
/// bits. Only `r`, `w`, `x`, `X` are accepted.
fn parse_perm_bits(s: &str) -> Result<u32, UmaskError> {
    let mut bits = 0u32;
    for c in s.chars() {
        match c {
            'r' => bits |= 0o4,
            'w' => bits |= 0o2,
            'x' | 'X' => bits |= 0o1,
            '-' => {} // clear bit (no-op in an allow-set)
            _ => return Err(UmaskError::InvalidSymbolic(s.to_string())),
        }
    }
    Ok(bits)
}

/// Render a umask in symbolic form showing the *allowed* permissions,
/// matching `umask -S` output: mask `0022` → `u=rwx,g=rx,o=rx`.
/// Only the nine permission bits are rendered (Linux umask has no
/// special bits).
pub fn to_symbolic(mask: u32) -> String {
    let mut parts = Vec::new();
    // (who, perm shift, special-bit mask value that *clears* the letter)
    for (who, shift, _) in [
        ('u', 6usize, 0u32),
        ('g', 3usize, 0u32),
        ('o', 0usize, 0u32),
    ] {
        let allowed = (!mask >> shift) & 0o7;
        // GNU umask -S emits only present perm letters (no dashes):
        // allowed r-x renders "rx", none renders "".
        let mut p = String::new();
        if allowed & 0o4 != 0 {
            p.push('r');
        }
        if allowed & 0o2 != 0 {
            p.push('w');
        }
        if allowed & 0o1 != 0 {
            p.push('x');
        }
        parts.push(format!("{who}={p}"));
    }
    parts.join(",")
}

/// Render umask as zero-padded octal (`0022`).
pub fn to_octal(mask: u32) -> String {
    format!("{mask:04o}")
}

/// Compute the mode a file/dir would get: `base & !mask`.
pub fn effective_mode(base: u32, mask: u32) -> u32 {
    base & !mask & 0o7777
}

/// Get the current process umask (returns previous value which equals
/// current since umask(2) sets-and-returns atomically; passing the
/// returned value back restores it — we do that immediately).
///
/// # Safety boundary
/// `libc::umask` is a thin syscall wrapper; the value round-trips
/// unchanged so the process umask is preserved.
pub fn get_umask() -> u32 {
    // SAFETY: umask(old) atomically returns old and sets old — a no-op.
    let cur = unsafe { libc::umask(0) };
    unsafe { libc::umask(cur) };
    cur & 0o7777
}

/// Set the current process umask; returns the previous value.
/// Only affects this process — callers that need persistence must
/// re-apply in each shell/process (documented limitation).
pub fn set_umask(mask: u32) -> u32 {
    // SAFETY: plain syscall wrapper; mask already masked to 0o7777.
    (unsafe { libc::umask(mask & 0o7777) }) & 0o7777
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octal_parsing() {
        assert_eq!(parse_octal("022").unwrap(), 0o022);
        assert_eq!(parse_octal("0022").unwrap(), 0o022);
        assert_eq!(parse_octal("0o022").unwrap(), 0o022);
        assert_eq!(parse_octal("0").unwrap(), 0);
        assert!(parse_octal("888").is_err());
        assert!(parse_octal("10000").is_err()); // > 0o7777
        assert!(parse_octal("").is_err());
        assert!(parse_octal("12a").is_err());
    }

    #[test]
    fn symbolic_parsing() {
        // base 0 = all perms allowed; symbolic describes allowed perms.
        // u=rw → mask user = !rw&7 = 001; g=r → 011; o= → 111.
        assert_eq!(parse_symbolic("u=rw,g=r,o=", 0).unwrap(), 0o137);
        assert_eq!(parse_symbolic("a=rwx", 0).unwrap(), 0);
        assert_eq!(parse_symbolic("go=w", 0).unwrap(), 0o055);
        assert_eq!(parse_symbolic("u=rwx,g=rx,o=", 0).unwrap(), 0o027);
        // '=' against a nonzero base: u class replaced, others kept.
        assert_eq!(parse_symbolic("u=", 0o022).unwrap(), 0o722);
        // empty perm = allow nothing for that class
        assert_eq!(parse_symbolic("o=", 0).unwrap(), 0o007);
        // '+'/'-' adjust allowed bits.
        assert_eq!(parse_symbolic("g-w", 0o0).unwrap(), 0o020);
        assert_eq!(parse_symbolic("u=", 0).unwrap(), 0o700);
        assert!(parse_symbolic("z=r", 0).is_err());
        assert!(parse_symbolic("u=rwz", 0).is_err());
    }

    #[test]
    fn symbolic_roundtrip() {
        for m in [0o022, 0o002, 0o027, 0o077, 0o0] {
            let s = to_symbolic(m);
            // allowed-perms spec parsed against base 0 reproduces mask
            assert_eq!(
                parse_symbolic(&s, 0).unwrap(),
                m & 0o777,
                "mask {m:o} -> {s}"
            );
        }
        // to_symbolic shows allowed perms: 0022 -> u=rwx,g=rx,o=rx
        assert_eq!(to_symbolic(0o022), "u=rwx,g=rx,o=rx");
        assert_eq!(to_symbolic(0o002), "u=rwx,g=rwx,o=rx");
    }

    #[test]
    fn octal_render() {
        assert_eq!(to_octal(0o22), "0022");
        assert_eq!(to_octal(0), "0000");
    }

    #[test]
    fn effective_modes() {
        // file base 0666, dir base 0777
        assert_eq!(effective_mode(0o666, 0o022), 0o644);
        assert_eq!(effective_mode(0o777, 0o022), 0o755);
        assert_eq!(effective_mode(0o666, 0o077), 0o600);
        assert_eq!(effective_mode(0o666, 0o0), 0o666);
    }

    #[test]
    fn get_set_roundtrip() {
        let orig = get_umask();
        assert_eq!(set_umask(0o027), orig);
        assert_eq!(get_umask(), 0o027);
        set_umask(orig);
        assert_eq!(get_umask(), orig);
    }
}
