//! Data model of a sysout: Job → DD → step → message.
//!
//! Positions: line numbers are 0-based (exclusive upper bounds) and
//! columns are byte offsets in the line, ASA character included. Sysout
//! text is ASCII in practice; the conversion to LSP UTF-16 columns
//! happens in the server.

use std::ops::Range;
use std::time::Duration;

/// Severity of an IBM message, from the last character of its ID
/// (`IEF142I`, `IEC161W`, `IGD17101E`…).
///
/// Careful: many JES2 and MVS error messages end in `I` (`IEF453I` JCL
/// ERROR, `IEF472I` abend). The actual severity of a message is decided
/// by [`crate::analysis`], not by this suffix alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// `I`: information.
    Info,
    /// `W`: warning.
    Warning,
    /// `E`: error.
    Error,
    /// `S`: severe error.
    Severe,
    /// `A`: operator action required.
    Action,
    /// `U`: unrecoverable (Enterprise COBOL compiler, `IGYPP5294-U`): the
    /// compilation stopped.
    Unrecoverable,
}

impl Severity {
    /// Severity from the suffix of a message ID.
    ///
    /// Returns `None` if the last character is not a known severity letter
    /// (for example `$HASP373`, which has no suffix).
    pub fn from_message_id(id: &str) -> Option<Self> {
        match id.chars().last()? {
            'I' => Some(Self::Info),
            'W' => Some(Self::Warning),
            'E' => Some(Self::Error),
            'S' => Some(Self::Severe),
            'A' => Some(Self::Action),
            'U' => Some(Self::Unrecoverable),
            _ => None,
        }
    }
}

/// Kind of DD, which decides how it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DdKind {
    /// Job log (`JESMSGLG`): timestamped messages, step table.
    JesMsgLg,
    /// Expanded JCL (`JESJCL`): numbered statements.
    JesJcl,
    /// System messages (`JESYSMSG`): allocations, step ends.
    JesYsMsg,
    /// Any other DD (`SYSPRINT`, `SYSOUT`, `CEEDUMP`…).
    Other,
}

/// Message recognized in a DD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Message ID (`IEF142I`).
    pub id: String,
    /// Severity from the suffix, if the ID has one.
    pub severity: Option<Severity>,
    /// Lines covered, continuation lines included.
    pub lines: Range<usize>,
    /// Columns of the ID in the first line.
    pub id_columns: Range<usize>,
    /// Text after the ID, continuation lines joined with a space.
    pub text: String,
    /// JCL statement number (`STMT NO.` column of JESYSMSG).
    pub statement: Option<u32>,
    /// Where an Enterprise COBOL compiler message (`IGYPS2121-S`) points
    /// in the program source; `None` for any other message.
    pub compiler: Option<CompilerMessage>,
}

/// Source position of a compiler message in an Enterprise COBOL listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerMessage {
    /// Source line numbers (the listing's `LineID` column): the line the
    /// message is printed for, then those of `Same message on line:`.
    /// Empty for a message about the whole compilation (options, storage).
    pub line_ids: Vec<u32>,
    /// True for a message embedded in the source listing, under the line it
    /// is about (`==000025==> IGYPS2121-S …`); false for an entry of the
    /// message summary at the end of the compilation.
    pub embedded: bool,
}

/// One program compiled by Enterprise COBOL, in the compiler listing
/// (`SYSPRINT` of an `IGYCRCTL` step).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compilation {
    /// Program name, from `End of compilation n,  program NAME, …`.
    pub program: Option<String>,
    /// Lines of the listing that belong to this program.
    pub lines: Range<usize>,
    /// Line of `End of compilation …`, if the listing has it.
    pub end_line: Option<usize>,
    /// Highest message severity as a return code (0, 4, 8, 12 or 16), from
    /// the `End of compilation` line (`no statements flagged` is 0).
    pub highest_severity: Option<u16>,
    /// Source lines of the listing: `(LineID, line in the DD)`.
    pub source_lines: Vec<(u32, usize)>,
}

impl Compilation {
    /// Line of the DD where source line `line_id` is printed.
    pub fn source_line(&self, line_id: u32) -> Option<usize> {
        self.source_lines
            .iter()
            .find(|(id, _)| *id == line_id)
            .map(|(_, line)| *line)
    }
}

/// Outcome of a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    /// Ran to the end with this return code.
    Completed {
        /// Return code (`COND CODE`).
        return_code: u16,
    },
    /// Abnormal end.
    Abended {
        /// Abend code: `S0C7` (system) or `U4038` (user).
        code: String,
        /// Reason code, if given.
        reason: Option<String>,
    },
    /// Did not run (condition codes, JCL ERROR, previous step abended).
    NotRun,
    /// Unknown outcome: step still running or end messages missing.
    Unknown,
}

/// Short text for a step duration: `0.01 s`, `2 min 05 s`, `1 h 03 min`.
pub fn duration_text(duration: Duration) -> String {
    let centis = duration.as_millis() / 10;
    let seconds = centis / 100;
    match seconds {
        0..60 => format!("{}.{:02} s", seconds, centis % 100),
        60..3600 => format!("{} min {:02} s", seconds / 60, seconds % 60),
        _ => format!("{} h {:02} min", seconds / 3600, seconds / 60 % 60),
    }
}

/// Display name of a step without a name (`// EXEC PGM=…` without a label).
pub const UNNAMED_STEP: &str = "(unnamed step)";

/// Job step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Job step name (`COBRUN`, `STEP010`); empty for an unnamed step.
    pub name: String,
    /// Step name inside the called procedure (`COBOL`, `GO`), if any.
    pub proc_step: Option<String>,
    /// Outcome of the step.
    pub status: StepStatus,
    /// Lines covered in the DD.
    pub lines: Range<usize>,
    /// Line that gives the outcome (`IEF142I`, `IEF472I`, JESMSGLG step table
    /// row…), otherwise the first line of the step.
    pub status_line: usize,
    /// Program run (`PGM=` of the EXEC statement). Only JESJCL gives it:
    /// see [`Dd::attach_programs`].
    pub program: Option<String>,
    /// Processor time: `CPU` of `IEF032I` (JESYSMSG), or the `TCB` column of
    /// the JESMSGLG step table.
    pub cpu: Option<Duration>,
    /// Elapsed time: from `IEF373I` START to `IEF032I` STOP (to the minute,
    /// JESYSMSG), or the `CLOCK` column of the JESMSGLG step table.
    pub elapsed: Option<Duration>,
    /// True if `elapsed` only counts minute changes (JESYSMSG timestamps are
    /// `hhmm`): 0 means under a minute, 1 between a second and two minutes.
    pub elapsed_in_minutes: bool,
}

impl Step {
    /// Display name: `COBRUN.COBOL` for a procedure step, otherwise `STEP010`.
    pub fn display_name(&self) -> String {
        match &self.proc_step {
            Some(proc_step) => format!("{}.{}", self.name, proc_step),
            None if self.name.is_empty() => UNNAMED_STEP.to_owned(),
            None => self.name.clone(),
        }
    }

    /// Elapsed time for display: `2 min 05 s`, or `< 1 min` and `~3 min`
    /// when only known to the minute.
    pub fn elapsed_text(&self) -> Option<String> {
        let elapsed = self.elapsed?;
        Some(match elapsed.as_secs() / 60 {
            0 if self.elapsed_in_minutes => "< 1 min".to_owned(),
            minutes if self.elapsed_in_minutes => format!("~{minutes} min"),
            _ => duration_text(elapsed),
        })
    }
}

/// Origin of a JESJCL statement, from its first two characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementOrigin {
    /// `//`: written in the job.
    Job,
    /// `XX` or `++`: from a procedure (cataloged or in-stream).
    Procedure,
    /// `X/` or `+/`: procedure statement overridden by the job.
    Override,
}

/// Numbered JCL statement of JESJCL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// Statement number (target of links from JESYSMSG).
    pub number: u32,
    /// Origin of the statement.
    pub origin: StatementOrigin,
    /// Name field (label): job, step or DD name.
    pub name: Option<String>,
    /// Operation: `JOB`, `EXEC`, `DD`, `PROC`, `SET`…
    pub operation: Option<String>,
    /// Lines covered, continuations and following comments included.
    pub lines: Range<usize>,
    /// Program of an EXEC statement (`PGM=IDCAMS`), after symbol
    /// substitution when `IEFC653I` gives it.
    pub program: Option<String>,
}

/// End of job, read from `$HASP395` and `IEF453I` (JESMSGLG).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEnd {
    /// Ended with this highest return code.
    ReturnCode(u16),
    /// Ended with an abend.
    Abend(String),
    /// Stopped with a JCL ERROR.
    JclError,
    /// Ended, no details.
    Ended,
}

/// Output DD (JESMSGLG, JESJCL, JESYSMSG, SYSPRINT…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dd {
    /// DD name, if known (file name, URI or content).
    pub name: Option<String>,
    /// Kind of DD.
    pub kind: DdKind,
    /// Job name, if the DD shows it.
    pub job_name: Option<String>,
    /// JES job ID (`JOB00823`, `TSU00812`), from the path or the content.
    pub job_id: Option<String>,
    /// True if column 1 holds an ASA carriage-control character.
    pub has_asa: bool,
    /// How far the fixed fields of a JES2 DD were from where JES2 puts them:
    /// `0` normally, `-1` without the ASA column, `+1` with an extra column
    /// in front (JESJCL from BMC AMI DevX). Columns are already corrected.
    pub column_offset: isize,
    /// Line of the document where the DD starts: 0, unless the DD was cut
    /// out of a whole spool (see [`crate::spool`]). Every line number of the
    /// DD (messages, steps, statements) counts from the top of the document.
    pub first_line: usize,
    /// Number of lines in the DD.
    pub line_count: usize,
    /// Recognized messages, in text order.
    pub messages: Vec<Message>,
    /// Steps (JESYSMSG, and the JESMSGLG step table).
    pub steps: Vec<Step>,
    /// JCL statements (JESJCL).
    pub statements: Vec<Statement>,
    /// End of job (JESMSGLG).
    pub job_end: Option<JobEnd>,
    /// Programs compiled, when the DD is an Enterprise COBOL listing.
    pub compilations: Vec<Compilation>,
}

impl Dd {
    /// Compilation of the listing that holds line `line`.
    pub fn compilation_at(&self, line: usize) -> Option<&Compilation> {
        self.compilations.iter().find(|c| c.lines.contains(&line))
    }

    /// JCL statement with this number (JESJCL).
    pub fn statement(&self, number: u32) -> Option<&Statement> {
        self.statements.iter().find(|st| st.number == number)
    }

    /// EXEC statement that runs `step` (JESJCL).
    ///
    /// A plain step is the job-level EXEC with its name. A procedure step
    /// (`COBRUN.GO`) is the EXEC named `GO` expanded under the job-level
    /// EXEC `COBRUN`; if the procedure is not expanded, the job-level EXEC.
    pub fn exec_statement(&self, step: &Step) -> Option<&Statement> {
        let is_exec = |st: &&Statement| st.operation.as_deref() == Some("EXEC");
        let job_exec = self.statements.iter().position(|st| {
            is_exec(&st)
                && st.origin == StatementOrigin::Job
                && st.name.as_deref() == Some(step.name.as_str())
        })?;
        let Some(proc_step) = step.proc_step.as_deref() else {
            return Some(&self.statements[job_exec]);
        };
        let expanded = self.statements[job_exec + 1..]
            .iter()
            .filter(is_exec)
            .take_while(|st| st.origin != StatementOrigin::Job)
            .find(|st| st.name.as_deref() == Some(proc_step));
        Some(expanded.unwrap_or(&self.statements[job_exec]))
    }

    /// True if `self` is the JESJCL of the job `dd` belongs to: same JES job
    /// ID, or, when one of them has none (a document whose name does not
    /// give it), same job name.
    pub fn is_jcl_of(&self, dd: &Dd) -> bool {
        if self.kind != DdKind::JesJcl || std::ptr::eq(self, dd) {
            return false;
        }
        match (&self.job_id, &dd.job_id) {
            (Some(a), Some(b)) => a == b,
            _ => self.job_name.is_some() && self.job_name == dd.job_name,
        }
    }

    /// Fills the program of each step from `jcl`, the JESJCL of the same
    /// job. Steps whose EXEC calls a procedure that is not expanded keep no
    /// program.
    pub fn attach_programs(&mut self, jcl: &Dd) {
        for step in &mut self.steps {
            if step.program.is_none() {
                step.program = jcl.exec_statement(step).and_then(|st| st.program.clone());
            }
        }
    }
}

/// Whole sysout of a job: aggregate of the open DDs with the same JES job ID.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Job {
    /// Job name.
    pub name: Option<String>,
    /// JES job ID (`JOB01234`).
    pub id: Option<String>,
    /// DDs in spool order.
    pub dds: Vec<Dd>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_from_suffix() {
        assert_eq!(Severity::from_message_id("IEF142I"), Some(Severity::Info));
        assert_eq!(
            Severity::from_message_id("IEC161W"),
            Some(Severity::Warning)
        );
        assert_eq!(
            Severity::from_message_id("IGD17101E"),
            Some(Severity::Error)
        );
        assert_eq!(Severity::from_message_id("IEF450S"), Some(Severity::Severe));
        assert_eq!(Severity::from_message_id("IEA995A"), Some(Severity::Action));
        assert_eq!(
            Severity::from_message_id("IGYPP5294-U"),
            Some(Severity::Unrecoverable)
        );
    }

    #[test]
    fn severity_absent() {
        assert_eq!(Severity::from_message_id("$HASP373"), None);
        assert_eq!(Severity::from_message_id(""), None);
    }

    #[test]
    fn durations() {
        assert_eq!(duration_text(Duration::ZERO), "0.00 s");
        assert_eq!(duration_text(Duration::from_millis(600)), "0.60 s");
        assert_eq!(duration_text(Duration::from_secs(125)), "2 min 05 s");
        assert_eq!(duration_text(Duration::from_secs(3780)), "1 h 03 min");
    }

    #[test]
    fn step_display_name() {
        let mut step = Step {
            name: "COBRUN".into(),
            proc_step: Some("GO".into()),
            status: StepStatus::Unknown,
            lines: 0..1,
            status_line: 0,
            program: None,
            cpu: None,
            elapsed: None,
            elapsed_in_minutes: false,
        };
        assert_eq!(step.display_name(), "COBRUN.GO");
        step.proc_step = None;
        assert_eq!(step.display_name(), "COBRUN");

        assert_eq!(step.elapsed_text(), None);
        step.elapsed = Some(Duration::from_secs(125));
        assert_eq!(step.elapsed_text().as_deref(), Some("2 min 05 s"));
        step.elapsed_in_minutes = true;
        assert_eq!(step.elapsed_text().as_deref(), Some("~2 min"));
        step.elapsed = Some(Duration::ZERO);
        assert_eq!(step.elapsed_text().as_deref(), Some("< 1 min"));
    }

    fn statement(number: u32, origin: StatementOrigin, name: &str, operation: &str) -> Statement {
        Statement {
            number,
            origin,
            name: Some(name.into()),
            operation: Some(operation.into()),
            lines: 0..1,
            program: None,
        }
    }

    fn step(name: &str, proc_step: Option<&str>) -> Step {
        Step {
            name: name.into(),
            proc_step: proc_step.map(Into::into),
            status: StepStatus::Unknown,
            lines: 0..1,
            status_line: 0,
            program: None,
            cpu: None,
            elapsed: None,
            elapsed_in_minutes: false,
        }
    }

    #[test]
    fn exec_statement_of_steps() {
        use StatementOrigin::{Job, Procedure};
        let dd = Dd {
            name: Some("JESJCL".into()),
            kind: DdKind::JesJcl,
            job_name: None,
            job_id: None,
            has_asa: true,
            column_offset: 0,
            first_line: 0,
            line_count: 0,
            messages: Vec::new(),
            steps: Vec::new(),
            statements: vec![
                statement(1, Job, "JRS0C7", "JOB"),
                statement(2, Job, "COBRUN", "EXEC"),
                statement(3, Procedure, "IGYWCLG", "PROC"),
                statement(4, Procedure, "COBOL", "EXEC"),
                statement(46, Procedure, "GO", "EXEC"),
                statement(50, Job, "STEP2", "EXEC"),
                statement(51, Procedure, "GO", "EXEC"),
            ],
            job_end: None,
            compilations: Vec::new(),
        };
        let number = |s: &Step| dd.exec_statement(s).map(|st| st.number);
        assert_eq!(number(&step("COBRUN", Some("GO"))), Some(46));
        assert_eq!(number(&step("STEP2", Some("GO"))), Some(51));
        assert_eq!(number(&step("STEP2", None)), Some(50));
        // Procedure not expanded: falls back on the job-level EXEC.
        assert_eq!(number(&step("COBRUN", Some("LKED"))), Some(2));
        assert_eq!(number(&step("MISSING", None)), None);
        assert_eq!(
            dd.statement(46).map(|st| st.name.as_deref()),
            Some(Some("GO"))
        );
        assert!(dd.statement(99).is_none());

        let mut jcl = dd.clone();
        jcl.statements[4].program = Some("*.LKED.SYSLMOD".into());
        jcl.statements[5].program = Some("IDCAMS".into());
        let mut sysmsg = dd;
        sysmsg.steps = vec![
            step("COBRUN", Some("GO")),
            step("STEP2", None),
            step("X", None),
        ];
        sysmsg.attach_programs(&jcl);
        // Neither job ID nor job name: not the same job.
        assert!(!jcl.is_jcl_of(&sysmsg));
        let mut other_run = sysmsg.clone();
        other_run.job_id = Some("JOB00002".into());
        let mut jcl_with_id = jcl.clone();
        jcl_with_id.job_id = Some("JOB00001".into());
        assert!(!jcl_with_id.is_jcl_of(&other_run));
        // Without IDs, the job name decides.
        other_run.job_id = None;
        other_run.job_name = Some("JRS0C7".into());
        jcl_with_id.job_name = Some("JRS0C7".into());
        assert!(jcl_with_id.is_jcl_of(&other_run));
        other_run.job_name = Some("OTHER".into());
        assert!(!jcl_with_id.is_jcl_of(&other_run));
        let programs: Vec<_> = sysmsg.steps.iter().map(|s| s.program.as_deref()).collect();
        assert_eq!(programs, [Some("*.LKED.SYSLMOD"), Some("IDCAMS"), None]);
    }
}
