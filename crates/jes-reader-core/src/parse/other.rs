//! Application DDs (`SYSPRINT`, `SYSOUT`, `CEEDUMP`…): only IBM messages
//! at the start of a line.
//!
//! ```text
//! 0IDC3012I ENTRY JESREAD.INEXIST.DELETE NOT FOUND
//!  IGZ0035S There was an unsuccessful OPEN or CLOSE of file INFILE …
//!           Neither FILE STATUS nor an ERROR declarative were specified.
//! ```
//!
//! The ID is in column 2 after an ASA character, in column 1 otherwise
//! (or column 2 after a space, in a DD whose first line lost its ASA
//! character). Indented lines continue a message, and so do lines that
//! repeat its ID with their text further right, as Db2 Administration Tool
//! writes a Db2 error:
//!
//! ```text
//!  ADB7955E SQL error:
//!  ADB7955E  DSNT408I SQLCODE = -904, ERROR:  UNSUCCESSFUL EXECUTION CAUSED BY AN
//!  ADB7955E           UNAVAILABLE RESOURCE. REASON 00D70025, …
//! ```

use super::Messages;
use crate::model::Dd;
use crate::msgid::message_id_at;

pub(super) fn parse(lines: &[&str], dd: &mut Dd) {
    let start = usize::from(dd.has_asa);
    let mut messages = Messages::new();
    // ID and text column of the open message.
    let mut open: Option<(&str, usize)> = None;
    for (i, line) in lines.iter().enumerate() {
        let body = line.get(start..).unwrap_or("");
        let id = message_id_at(line, start).or_else(|| {
            (!dd.has_asa && line.starts_with(' '))
                .then(|| message_id_at(line, 1))
                .flatten()
        });
        if let Some(id) = id {
            let rest = &line[id.end..];
            let text_column = id.end + rest.len() - rest.trim_start().len();
            let name = &line[id.clone()];
            match open {
                Some((open_id, open_column)) if open_id == name && text_column > open_column => {
                    messages.extend(i, rest);
                }
                _ => {
                    messages.start(i, line, id, None);
                    open = Some((name, text_column));
                }
            }
        } else if body.starts_with(' ') && !body.trim().is_empty() {
            messages.extend(i, body);
        } else {
            messages.close();
            open = None;
        }
    }
    dd.messages = messages.finish();
}
