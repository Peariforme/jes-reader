//! Enterprise COBOL compiler listing (`SYSPRINT` of `IGYCRCTL`).
//!
//! Compiler messages appear in two places:
//!
//! ```text
//!    000025                MOVE WS-TOTAL TO WS-OUT.
//! ==000025==> IGYPS2121-S "WS-TOTAL" was not defined as a data-name.  The
//!                         statement was discarded.
//! …
//! 0LineID  Message code  Message text
//!
//!      25  IGYPS2121-S   "WS-TOTAL" was not defined as a data-name.  The
//!                        statement was discarded.
//!
//!                        Same message on line:     31
//! -Messages    Total    Informational    Warning    Error    Severe    Terminating
//! 0Printed:       2                                            2
//! …
//! 0End of compilation 1,  program PAYROLL,  highest severity 12.
//! 0Return code 12
//! ```
//!
//! Embedded messages (under the source line, with the `FLAG(x,y)` option)
//! and the summary (always printed when there is a message) are both read.
//! A listing can hold several programs (batch compilation): each ends with
//! its `End of compilation` line, and line numbers start again.
//!
//! Older releases and `LANGUAGE(UENGLISH)` print the same layout in upper
//! case: keywords are compared without case.

use super::Messages;
use crate::cobol::compiler_message_id_at;
use crate::model::{Compilation, CompilerMessage, Dd};

/// True if `lines` look like an Enterprise COBOL listing: the page header
/// names the compiler, or the listing has a message summary or a message
/// embedded in the source.
pub(super) fn is_listing(lines: &[&str]) -> bool {
    lines
        .iter()
        .take(200)
        .any(|l| l.to_ascii_uppercase().contains("IBM ENTERPRISE COBOL"))
        || lines.iter().any(|l| {
            let lower = l.to_ascii_lowercase();
            let lower = lower.trim_start_matches([' ', '0', '-', '1']);
            (lower.starts_with("lineid") && lower.contains("message code")) || embedded(l).is_some()
        })
}

/// `==000025==> IGYPS2121-S …`: source line number and ID columns.
fn embedded(line: &str) -> Option<(u32, std::ops::Range<usize>)> {
    let trimmed = line.trim_start();
    let at = line.len() - trimmed.len();
    let digits = trimmed.strip_prefix("==")?;
    let (number, rest) = digits.split_once("==>")?;
    if number.is_empty() || !number.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let after = at + 2 + number.len() + 3;
    let id_start = after + (rest.len() - rest.trim_start().len());
    let id = compiler_message_id_at(line, id_start)?;
    Some((number.parse().ok()?, id))
}

/// `     25  IGYPS2121-S   …` (summary, with its source line number) or
/// `        IGYOS9999-W   …` (no line): optional line number and ID columns.
fn entry(line: &str, start: usize) -> Option<(Option<u32>, std::ops::Range<usize>)> {
    let body = line.get(start..)?;
    let trimmed = body.trim_start();
    let mut at = start + body.len() - trimmed.len();
    let first = trimmed.split(' ').next()?;
    let mut line_id = None;
    if !first.is_empty() && first.bytes().all(|c| c.is_ascii_digit()) {
        line_id = Some(first.parse().ok()?);
        let rest = &line[at + first.len()..];
        at += first.len() + (rest.len() - rest.trim_start().len());
    }
    compiler_message_id_at(line, at).map(|id| (line_id, id))
}

/// Where the text of a message starts: after the ID and its spaces.
fn text_column(line: &str, id_end: usize) -> usize {
    let rest = &line[id_end..];
    id_end + rest.len() - rest.trim_start().len()
}

/// Line numbers after `Same message on line:`, or on a line that holds
/// nothing else.
fn numbers(text: &str) -> Option<Vec<u32>> {
    text.split_whitespace().map(|n| n.parse().ok()).collect()
}

/// `End of compilation 1,  program PAYROLL,  highest severity 12.`
fn end_of_compilation(text: &str) -> (Option<String>, Option<u16>) {
    let lower = text.to_ascii_lowercase();
    let program = lower.find("program ").and_then(|i| {
        let name = text[i + 8..].split([',', ' ']).next()?;
        (!name.is_empty()).then(|| name.to_owned())
    });
    let severity = if lower.contains("no statements flagged") {
        Some(0)
    } else {
        lower.find("highest severity").and_then(|i| {
            text[i + 16..]
                .trim_start()
                .trim_end_matches('.')
                .split(['.', ' '])
                .next()?
                .parse()
                .ok()
        })
    };
    (program, severity)
}

/// State of the compilation being read.
#[derive(Default)]
struct Current {
    start: usize,
    in_source: bool,
    source_lines: Vec<(u32, usize)>,
}

pub(super) fn parse(lines: &[&str], dd: &mut Dd) {
    let start = usize::from(dd.has_asa);
    let mut messages = Messages::new();
    // Column at or after which a line continues the open message.
    let mut text_col: Option<usize> = None;
    // The previous line was `Same message on line:` (or more numbers).
    let mut same = false;
    let mut current = Current::default();
    let mut compilations: Vec<Compilation> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        let body = line.get(start..).unwrap_or("");
        let trimmed = body.trim_start();
        let lower = trimmed.to_ascii_lowercase();
        let indent = line.len() - trimmed.len();

        if trimmed.is_empty() {
            // A blank line keeps the summary entry open for its
            // `Same message on line:`, but nothing continues it.
            continue;
        }
        if let Some((line_id, id)) = embedded(line) {
            text_col = Some(text_column(line, id.end));
            same = false;
            messages.start(i, line, id, None);
            set_compiler(&mut messages, vec![line_id], true);
            continue;
        }
        if let Some(rest) = lower.strip_prefix("same message on line") {
            let list = rest.trim_start_matches([':', 's']);
            if let Some(ids) = numbers(list).filter(|_| text_col.is_some()) {
                add_line_ids(&mut messages, i, ids);
                same = true;
                continue;
            }
        }
        if same && let Some(ids) = numbers(trimmed) {
            add_line_ids(&mut messages, i, ids);
            continue;
        }
        same = false;
        if let Some((line_id, id)) = entry(line, start) {
            text_col = Some(text_column(line, id.end));
            messages.start(i, line, id, None);
            set_compiler(&mut messages, line_id.into_iter().collect(), false);
            continue;
        }
        if let Some(col) = text_col
            && indent >= col
        {
            messages.extend(i, body);
            continue;
        }
        messages.close();
        text_col = None;

        if lower.starts_with("lineid") && lower.contains("message code") {
            current.in_source = false;
        } else if trimmed.contains("*A-1-B") {
            current.in_source = true;
        } else if lower.starts_with("end of compilation") {
            let (program, highest_severity) = end_of_compilation(trimmed);
            let done = std::mem::take(&mut current);
            compilations.push(Compilation {
                program,
                lines: done.start..i + 1,
                end_line: Some(i),
                highest_severity,
                source_lines: done.source_lines,
            });
            current.start = i + 1;
        } else if lower.starts_with("return code") {
            // Printed once after the last program.
            if let Some(last) = compilations.last_mut()
                && last.lines.end == current.start
            {
                last.lines.end = i + 1;
                current.start = i + 1;
            }
        } else if current.in_source {
            let first = trimmed.split(' ').next().unwrap_or("");
            if first.len() == 6
                && first.bytes().all(|c| c.is_ascii_digit())
                && let Ok(id) = first.parse()
                && !current.source_lines.iter().any(|(n, _)| *n == id)
            {
                current.source_lines.push((id, i));
            }
        }
    }

    dd.messages = messages.finish();
    let unfinished = dd.messages.iter().any(|m| m.lines.start >= current.start);
    if unfinished || !current.source_lines.is_empty() {
        compilations.push(Compilation {
            program: None,
            lines: current.start..lines.len(),
            end_line: None,
            highest_severity: None,
            source_lines: current.source_lines,
        });
    }
    dd.compilations = compilations;
}

fn set_compiler(messages: &mut Messages, line_ids: Vec<u32>, embedded: bool) {
    if let Some(last) = messages.messages.last_mut() {
        last.compiler = Some(CompilerMessage { line_ids, embedded });
    }
}

/// `Same message on line:` attaches more source lines to the open message.
fn add_line_ids(messages: &mut Messages, line_no: usize, ids: Vec<u32>) {
    if let Some(last) = messages.messages.last_mut()
        && let Some(compiler) = &mut last.compiler
    {
        compiler.line_ids.extend(ids);
        last.lines.end = line_no + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_file;

    #[test]
    fn end_lines() {
        assert_eq!(
            end_of_compilation("End of compilation 1,  program PAYROLL,  highest severity 12."),
            (Some("PAYROLL".into()), Some(12))
        );
        assert_eq!(
            end_of_compilation("End of compilation 1,  program NAMES,  no statements flagged."),
            (Some("NAMES".into()), Some(0))
        );
        assert_eq!(
            end_of_compilation("END OF COMPILATION 1,  PROGRAM COBOL5,  HIGHEST SEVERITY 12."),
            (Some("COBOL5".into()), Some(12))
        );
    }

    #[test]
    fn upper_case_summary() {
        let text = "\
0LINEID  MESSAGE CODE  MESSAGE TEXT
    114  IGYPS2121-S   \"PROCEDURE-POINTER\" WAS NOT DEFINED AS A DATA-NAME.  THE STATEMENT WAS DISCARDED.
    116  IGYPS0037-S   \"COBOL5\" WAS NOT A UNIQUELY DEFINED NAME.  THE DEFINITION
                       TO BE USED COULD NOT BE DETERMINED FROM THE CONTEXT.
-MESSAGES    TOTAL    INFORMATIONAL    WARNING    ERROR    SEVERE    TERMINATING
0PRINTED:       2                                            2
0END OF COMPILATION 1,  PROGRAM COBOL5,  HIGHEST SEVERITY 12.
0RETURN CODE 12
";
        let dd = parse_file("JOB1/COBOL/SYSPRINT.txt", text);
        let ids: Vec<_> = dd.messages.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["IGYPS2121-S", "IGYPS0037-S"]);
        assert_eq!(dd.messages[1].lines, 2..4);
        assert!(dd.messages[1].text.ends_with("FROM THE CONTEXT."));
        assert_eq!(dd.compilations.len(), 1);
        assert_eq!(dd.compilations[0].program.as_deref(), Some("COBOL5"));
        assert_eq!(dd.compilations[0].lines, 0..8);
    }

    /// Without `FLAG(x,y)`, only the summary: each entry is reported, with
    /// links to its source lines. Severities follow the letter printed.
    #[test]
    fn summary_only() {
        use crate::analysis::{FindingSeverity, Options, analyze};
        let text = "\
1PP 5655-EC6 IBM Enterprise COBOL for z/OS  6.5.0 P260922       DEMO      Date 11/25/2026  Time 10:31:34   Page     3
   LineID  PL SL  ----+-*A-1-B--+----2----+----3----+----4----+----5----+----6----+----7-|--+----8 Map and Cross Reference
0  000010                PROCEDURE DIVISION.
   000011                    MOVE WS-INN TO WS-OUT.
   000012                    MOVE WS-INN TO WS-OUT.
0LineID  Message code  Message text

         IGYOS9999-W   A compiler option was ignored.
     11  IGYPS2121-S   \"WS-INN\" was not defined as a data-name.  The statement was
                       discarded.

                       Same message on line:     12
     12  IGYPS2015-I   The paragraph or section prior to paragraph or section \"X\" did
                       not contain any statements.
     12  IGYPS8999-I   A standard-conformance message.
-Messages    Total    Informational    Warning    Error    Severe    Terminating
0Printed:       4           2              1                  1
-* Statistics for COBOL program DEMO:
0End of compilation 1,  program DEMO,  highest severity 12.
0Return code 12
";
        let dd = parse_file("JOB1/COBOL/SYSPRINT.txt", text);
        assert_eq!(dd.messages.len(), 4);
        let m = &dd.messages[1];
        assert_eq!(m.lines, 8..12);
        assert_eq!(
            m.text,
            "\"WS-INN\" was not defined as a data-name.  The statement was discarded."
        );
        let c = &dd.compilations[0];
        assert_eq!(c.source_line(11), Some(3));
        assert_eq!(c.source_line(12), Some(4));
        assert_eq!(c.lines, 0..20);

        let findings = analyze(&dd, &Options::default());
        let summary: Vec<_> = findings
            .iter()
            .map(|f| (f.severity, f.code.as_str(), f.line))
            .collect();
        assert_eq!(
            summary,
            [
                (FindingSeverity::Error, "IGYPS2121-S", 8),
                (FindingSeverity::Error, "RC", 18),
                (FindingSeverity::Warning, "IGYOS9999-W", 7),
            ]
        );
        assert!(
            findings[0]
                .message
                .starts_with("Lines 11, 12: Data name not defined: ")
        );
        let related: Vec<_> = findings[0]
            .related
            .iter()
            .map(|r| (r.line, r.message.as_str()))
            .collect();
        assert_eq!(related, [(3, "Source line 11"), (4, "Source line 12")]);
        assert_eq!(
            findings[1].message,
            "Compilation of DEMO failed: highest severity 12 (severe errors)"
        );
        assert_eq!(findings[1].related.len(), 1);
        assert_eq!(findings[2].message, "A compiler option was ignored.");
    }

    /// A clean compilation reports nothing; a listing with two programs
    /// keeps their line numbers apart.
    #[test]
    fn batch_compilation() {
        use crate::analysis::{Options, analyze};
        let text = "\
1PP 5655-EC6 IBM Enterprise COBOL for z/OS  6.5.0 P260922       ONE       Date 11/25/2026  Time 10:31:34   Page     1
   LineID  PL SL  ----+-*A-1-B--+----2----+----3----+----4----+----5----+----6----+----7-|--+----8 Map and Cross Reference
0  000001                IDENTIFICATION DIVISION.
0End of compilation 1,  program ONE,  no statements flagged.
1PP 5655-EC6 IBM Enterprise COBOL for z/OS  6.5.0 P260922       TWO       Date 11/25/2026  Time 10:31:34   Page     2
   LineID  PL SL  ----+-*A-1-B--+----2----+----3----+----4----+----5----+----6----+----7-|--+----8 Map and Cross Reference
0  000001                IDENTIFICATION DIVISION.
 ==000001==> IGYDS0001-W A blank was missing before character \".\" in column 23.  A blank was assumed.
0End of compilation 2,  program TWO,  highest severity 4.
0Return code 4
";
        let dd = parse_file("JOB1/COBOL/SYSPRINT.txt", text);
        let programs: Vec<_> = dd
            .compilations
            .iter()
            .map(|c| (c.program.as_deref(), c.lines.clone(), c.source_line(1)))
            .collect();
        assert_eq!(
            programs,
            [(Some("ONE"), 0..4, Some(2)), (Some("TWO"), 4..10, Some(6))]
        );
        let findings = analyze(&dd, &Options::default());
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, "IGYDS0001-W");
        assert_eq!(findings[0].line, 7);
        assert!(findings[0].related.is_empty());
    }

    #[test]
    fn not_a_listing() {
        let dd = parse_file(
            "JOB1/STEP1/SYSPRINT.txt",
            " IDC0002I IDCAMS PROCESSING COMPLETE\n",
        );
        assert!(dd.compilations.is_empty());
        assert_eq!(dd.messages[0].id, "IDC0002I");
    }
}
