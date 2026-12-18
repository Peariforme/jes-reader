//! Db2 utility and Db2 Administration Tool output (issues #29 to #32):
//! which messages are reported, and what is linked to what. Lines rebuilt
//! from the anonymized examples of the issues.

use jes_reader_core::{Finding, FindingSeverity, Options, analyze, parse_file};

fn findings(text: &str) -> Vec<Finding> {
    analyze(
        &parse_file("JOB00001/STEP1/SYSPRINT.txt", text),
        &Options::default(),
    )
}

fn codes(findings: &[Finding]) -> Vec<(&str, FindingSeverity)> {
    findings
        .iter()
        .map(|f| (f.code.as_str(), f.severity))
        .collect()
}

/// #32: the Db2 error repeated under ADB7955E is one problem, and the end
/// of the run points to its causes.
#[test]
fn admin_tool_sql_error() {
    let text = "\
ADBT050E SQLERROR ON CREATE     COMMAND, EXECUTE    FUNCTION.
 
 ADB7953I SQL statement (partial):
 ADB7955E SQL error:
 ADB7955E  DSNT408I SQLCODE = -904, ERROR:  UNSUCCESSFUL EXECUTION CAUSED BY AN
 ADB7955E           UNAVAILABLE RESOURCE. REASON 00D70025, TYPE OF RESOURCE 00000220, AND
 ADB7955E           RESOURCE NAME MYDSN
 ADB7955E  DSNT418I SQLSTATE   = 57011 SQLSTATE RETURN CODE
 ADB7955E  DSNT415I SQLERRP    = DSNXICX2 SQL PROCEDURE DETECTING ERROR
 ADB7955E  DSNT416I SQLERRD    = 130  0  0  -1  0  0 SQL DIAGNOSTIC INFORMATION
 ADB7955E  DSNT416I SQLERRD    = X'00000082'  X'00000000'  X'00000000'  X'FFFFFFFF'
 ADB7955E           X'00000000'  X'00000000' SQL DIAGNOSTIC INFORMATION
 ADB5185E The run is ending due to errors.
 ADBT010W Rollback performed due to previous error
";
    let f = findings(text);
    assert_eq!(
        codes(&f),
        [
            ("ADBT050E", FindingSeverity::Error),
            ("ADB7955E", FindingSeverity::Error),
            ("ADB5185E", FindingSeverity::Error),
            ("ADBT010W", FindingSeverity::Warning),
        ]
    );
    let sql = &f[1];
    assert!(
        sql.message
            .starts_with("SQL error details: SQL error: DSNT408I SQLCODE = -904,"),
        "{}",
        sql.message
    );
    assert!(
        sql.message
            .contains("RESOURCE NAME MYDSN DSNT418I SQLSTATE")
    );
    let end = &f[2];
    let causes: Vec<usize> = end.related.iter().map(|r| r.line).collect();
    assert_eq!(causes, [0, 3]);
    assert!(sql.related.iter().any(|r| r.line == 12));
}

/// A message repeated on the next line with its text in the same column
/// is a new message, not a continuation.
#[test]
fn repeated_message_is_not_merged() {
    let text =
        " DSNU610I    349 17:51:45.13 DSNUSUTP - SYSTABLEPART CATALOG UPDATE FOR A SUCCESSFUL
 DSNU610I    349 17:51:45.13 DSNUSUTP - SYSTABLEPART CATALOG UPDATE FOR B SUCCESSFUL
";
    let dd = parse_file("JOB00001/STEP1/SYSPRINT.txt", text);
    assert_eq!(dd.messages.len(), 2);
}

/// #31: the resource unavailable is an error, and the cause of the abend
/// of the utility.
#[test]
fn utility_abend_with_unavailable_resource() {
    let text = "\
-DSNT500I    349 17:51:45.13 DSNUGBAC - RESOURCE UNAVAILABLE
                       REASON 00D70025
                       TYPE 00000220
                       NAME DSN.MYDSN
-DSNU017I    349 17:51:45.13 DSNUGBAC - UTILITY DATA BASE SERVICES MEMORY EXECUTION ABENDED, REASON=X'00E40305'
 CAUSE=X'00D70025'
";
    let f = findings(text);
    assert_eq!(
        codes(&f),
        [
            ("DSNT500I", FindingSeverity::Error),
            ("DSNU017I", FindingSeverity::Error),
        ]
    );
    assert!(f[0].message.contains("NAME DSN.MYDSN"), "{}", f[0].message);
    assert_eq!(f[1].related.len(), 1);
    assert_eq!(f[1].related[0].line, 0);
    assert!(
        f[1].related[0]
            .message
            .starts_with("Cause: Db2 resource unavailable")
    );
    assert_eq!(f[0].related[0].line, 4);
}

/// #30: the image copy data set already used is why the utility ends with
/// return code 8.
#[test]
fn image_copy_data_set_already_used() {
    let text =
        " DSNU407I    349 18:53:39.69 DSNUBCKB - DATA SET ALREADY USED FOR PREVIOUS IMAGE COPY
                       DDNAME SYS00001
 DSNU408I    349 18:53:39.69 DSNUBCKB - 'MY.DATASET' EXISTS WITH -
                       VOLUME=(CATG)
                       FILE SEQUENCE NUMBER=0
 DSNU012I    349 18:53:39.70 DSNUGBAC - UTILITY EXECUTION TERMINATED, HIGHEST RETURN CODE=8
";
    assert_eq!(
        codes(&findings(text)),
        [("DSNU407I", FindingSeverity::Error)]
    );
}

/// #29: CHECK-pending status is why the utility ends with return code 8.
#[test]
fn check_pending() {
    let text = " DSNU321I  -DB2S 351 14:56:41.55 DSNUGDTC - CHECK PENDING ON TABLESPACE DATABASE.TB PROHIBITS PROCESSING
 DSNU012I    351 14:56:41.56 DSNUGBAC - UTILITY EXECUTION TERMINATED, HIGHEST RETURN CODE=8
";
    assert_eq!(
        codes(&findings(text)),
        [("DSNU321I", FindingSeverity::Error)]
    );
}
