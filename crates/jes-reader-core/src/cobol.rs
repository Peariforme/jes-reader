//! Enterprise COBOL compiler messages (`IGYPS2121-S`).
//!
//! Form, as the Enterprise COBOL *Messages and Codes* manual describes it:
//! `IGY`, two letters naming the compiler phase that issued the message
//! (`PS`, procedure scan), a four-digit number, a hyphen, and the severity
//! letter. The severity gives the return code of the compilation:
//!
//! | Letter | Severity | Return code |
//! | --- | --- | --- |
//! | `I` | informational | 0 |
//! | `W` | warning | 4 |
//! | `E` | error | 8 |
//! | `S` | severe | 12 |
//! | `U` | unrecoverable | 16 |
//!
//! An installation can change the severity of messages 0000 to 3999 with
//! the `MSGEXIT` exit, so the letter printed in the listing is the one that
//! counts, never a fixed severity per message. Messages 8000 to 8999 flag
//! deviations from the COBOL 85 standard (`FLAGSTD` option): they are not
//! errors in the program.

use std::ops::Range;

/// True if `token` has the shape of a compiler message ID: `IGYPS2121-S`.
pub fn is_compiler_message_id(token: &str) -> bool {
    let b = token.as_bytes();
    b.len() == 11
        && b.starts_with(b"IGY")
        && b[3..5].iter().all(u8::is_ascii_uppercase)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9] == b'-'
        && b"IWESU".contains(&b[10])
}

/// Columns of a compiler message ID that starts exactly at `start` and ends
/// with a space or the end of the line.
pub fn compiler_message_id_at(line: &str, start: usize) -> Option<Range<usize>> {
    let rest = line.get(start..)?;
    let len = rest.find(' ').unwrap_or(rest.len());
    is_compiler_message_id(&rest[..len]).then_some(start..start + len)
}

/// Message ID without its severity: `IGYPS2121` for `IGYPS2121-S`.
pub fn base_id(id: &str) -> &str {
    id.split_once('-').map_or(id, |(base, _)| base)
}

/// Message number: `2121` for `IGYPS2121-S`.
fn number(id: &str) -> Option<u16> {
    base_id(id).get(5..)?.parse().ok()
}

/// True for a FIPS standard-conformance message (numbers 8000 to 8999).
pub fn is_fips(id: &str) -> bool {
    number(id).is_some_and(|n| (8000..9000).contains(&n))
}

/// Name and return code of the severity letter of a compiler message.
pub fn severity(id: &str) -> Option<(&'static str, u16)> {
    Some(match id.as_bytes().last()? {
        b'I' => ("informational", 0),
        b'W' => ("warning", 4),
        b'E' => ("error", 8),
        b'S' => ("severe error", 12),
        b'U' => ("unrecoverable error", 16),
        _ => return None,
    })
}

/// Compiler phase named by the two letters after `IGY`, from the phase
/// identifiers of the *Messages and Codes* manual. `PP` stands for any
/// phase: the 5000 and 7000 series messages.
pub fn phase(id: &str) -> Option<&'static str> {
    Some(match id.get(3..5)? {
        "CB" => "code generation and optimization",
        "DI" => "diagnostics",
        "DM" => "data map (MAP option)",
        "DS" => "scan of the IDENTIFICATION, ENVIRONMENT and DATA DIVISION",
        "FG" => "file generation (FD and SD entries)",
        "GR" => "DATA DIVISION group processing: forward references, VALUE literals",
        "IN" => "initialization",
        "LI" => "COPY, BASIS and REPLACE processing",
        "LS" => "listing",
        "OS" => "compiler options",
        "PA" => "PROCEDURE DIVISION semantic analysis",
        "PG" => "PROCEDURE DIVISION code generation",
        "PS" => "PROCEDURE DIVISION syntax",
        "SC" => "source scan",
        "SI" => "system interface",
        "XR" => "cross-reference (XREF option)",
        _ => return None,
    })
}

/// Where to look up messages of a phase: front-end messages (data and
/// procedure scan) have no individual explanation in the IBM manual, which
/// sends the reader to the Language Reference for the division concerned.
pub fn reference(id: &str) -> Option<&'static str> {
    match id.get(3..5)? {
        "DS" | "GR" => Some("DATA DIVISION"),
        "PA" | "PG" | "PS" => Some("PROCEDURE DIVISION"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        for id in ["IGYPS2121-S", "IGYDS1089-S", "IGYCB7300-W", "IGYPP5294-U"] {
            assert!(is_compiler_message_id(id), "{id}");
        }
        for token in [
            "IGYPS2121",
            "IGYPS2121S",
            "IGYPS2121-X",
            "IGYps2121-S",
            "IGY650.SIGYCOMP",
            "IGYCRCTL",
            "IGYWCLG",
            "IEF142I",
        ] {
            assert!(!is_compiler_message_id(token), "{token}");
        }
        let line = "==000025==> IGYPS2121-S \"X\" was not defined";
        assert_eq!(compiler_message_id_at(line, 12), Some(12..23));
        assert_eq!(compiler_message_id_at(line, 11), None);
    }

    #[test]
    fn parts() {
        assert_eq!(base_id("IGYPS2121-S"), "IGYPS2121");
        assert_eq!(severity("IGYPS2121-S"), Some(("severe error", 12)));
        assert_eq!(severity("IGYPS2015-I"), Some(("informational", 0)));
        assert_eq!(phase("IGYPS2121-S"), Some("PROCEDURE DIVISION syntax"));
        assert_eq!(reference("IGYGR1080-S"), Some("DATA DIVISION"));
        assert_eq!(reference("IGYCB7300-W"), None);
        assert!(is_fips("IGYPS8999-I"));
        assert!(!is_fips("IGYPS2121-S"));
    }
}
