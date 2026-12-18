//! Our catalog of IBM messages and abend codes (`catalog.toml`), embedded
//! in the binary: short summaries in our own words, used by hovers and
//! diagnostics, plus severity overrides for messages whose suffix is
//! misleading.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// Severity a catalog entry forces, whatever the message suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogSeverity {
    /// Reported as an error.
    Error,
    /// Reported as a warning.
    Warning,
    /// Not reported.
    Info,
}

/// Catalog entry of a message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageEntry {
    /// Short name (`OPEN failed`).
    pub title: String,
    /// What the message means.
    pub summary: String,
    /// What to check or do.
    pub action: Option<String>,
    /// Severity override.
    pub severity: Option<CatalogSeverity>,
    /// The message reports that a utility or tool stopped because of the
    /// errors reported before it (`DSNU017I`): those errors are linked to
    /// it as its causes.
    #[serde(default)]
    pub ends_run: bool,
}

/// Catalog entry of an abend code.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbendEntry {
    /// Short name (`Data exception`).
    pub title: String,
    /// What the abend means.
    pub summary: String,
    /// What to check or do.
    pub action: Option<String>,
    /// Reason code (hex, without leading zeros) to meaning.
    #[serde(default)]
    pub reasons: HashMap<String, String>,
}

impl AbendEntry {
    /// Meaning of a reason code, given as `18`, `0018` or `00000018`.
    pub fn reason(&self, code: &str) -> Option<&str> {
        let code = code.trim_start_matches('0');
        let code = if code.is_empty() { "0" } else { code };
        self.reasons
            .get(&code.to_ascii_uppercase())
            .map(String::as_str)
    }
}

/// The whole catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    messages: HashMap<String, MessageEntry>,
    abends: HashMap<String, AbendEntry>,
}

/// Compiler messages (`catalog-cobol.toml`), kept in their own file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompilerCatalog {
    messages: HashMap<String, MessageEntry>,
}

impl Catalog {
    /// Entry of a message ID (`IEC141I`, `$HASP395`). A compiler message
    /// whose severity the installation changed (`IGYPS2121-E` instead of
    /// `IGYPS2121-S`) finds the entry of the same number.
    pub fn message(&self, id: &str) -> Option<&MessageEntry> {
        self.messages.get(id).or_else(|| {
            if !crate::cobol::is_compiler_message_id(id) {
                return None;
            }
            let base = crate::cobol::base_id(id);
            ["I", "W", "E", "S", "U"]
                .iter()
                .find_map(|s| self.messages.get(&format!("{base}-{s}")))
        })
    }

    /// Entry of an abend code (`S0C7`, `U4038`).
    pub fn abend(&self, code: &str) -> Option<&AbendEntry> {
        self.abends.get(code)
    }

    /// Message IDs the catalog reports as errors.
    pub fn error_messages(&self) -> impl Iterator<Item = &str> {
        self.messages
            .iter()
            .filter(|(_, e)| e.severity == Some(CatalogSeverity::Error))
            .map(|(id, _)| id.as_str())
    }
}

/// The embedded catalog, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        // A broken catalog fails the `catalog_loads` test, never at run time
        // in a released binary.
        let mut catalog: Catalog =
            toml::from_str(include_str!("../catalog.toml")).expect("catalog.toml is valid");
        let compiler: CompilerCatalog = toml::from_str(include_str!("../catalog-cobol.toml"))
            .expect("catalog-cobol.toml is valid");
        catalog.messages.extend(compiler.messages);
        catalog
    })
}

/// z/OS release whose documentation message pages link to.
pub const ZOS_RELEASE: &str = "3.2";

/// Message prefixes documented in the z/OS library, where each message has
/// a page named `messages-<id>`. Other products (Enterprise COBOL `IGZ`,
/// Db2 `DSN`, Fault Analyzer `IDI`) are documented elsewhere: they only get
/// the search link.
const ZOS_PREFIXES: &[&str] = &[
    "$HASP", "IEF", "IEC", "IGD", "IEA", "CSV", "IDC", "ICH", "IRR", "CEE", "IEW", "IEB", "IOS",
    "ADR", "ARC",
];

/// Page of a message in the z/OS documentation
/// (`https://www.ibm.com/docs/en/zos/3.2.0?topic=messages-iec141i`), for
/// the prefixes documented there.
pub fn message_page_url(id: &str) -> Option<String> {
    ZOS_PREFIXES
        .iter()
        .any(|prefix| id.starts_with(prefix))
        .then(|| {
            format!(
                "https://www.ibm.com/docs/en/zos/{ZOS_RELEASE}.0?topic=messages-{}",
                id.trim_start_matches('$').to_ascii_lowercase()
            )
        })
}

/// A message ID or abend code escaped for a URL: national characters
/// (`$`, `#`, `@`) are percent-encoded.
fn url_escape(term: &str) -> String {
    term.chars()
        .map(|c| match c {
            '$' => "%24".to_owned(),
            '#' => "%23".to_owned(),
            '@' => "%40".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

/// IBM Docs search page for a message ID or abend code.
pub fn docs_url(term: &str) -> String {
    format!("https://www.ibm.com/docs/en/search/{}", url_escape(term))
}

/// New GitHub issue asking for a message or abend code to be added to the
/// catalog: the "Message or abend" form, with the title and the ID field
/// filled in. The example line stays for the user to write, anonymized.
pub fn catalog_issue_url(term: &str) -> String {
    let term = url_escape(term);
    format!(
        "{}/issues/new?template=message.yml&labels=catalog&title=Catalog%3A%20{term}&id={term}",
        env!("CARGO_PKG_REPOSITORY")
    )
}

/// Abend code and reason at the start of an IBM data management message
/// (`013-18,IGG0191B,…` in IEC141I): `("S013", "18")`.
pub fn leading_abend(text: &str) -> Option<(String, &str)> {
    let (code, rest) = text.split_once('-')?;
    let reason = rest.split([',', ' ']).next()?;
    let is_hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    (code.len() == 3 && is_hex(code) && (1..=2).contains(&reason.len()) && is_hex(reason))
        .then(|| (format!("S{code}"), reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_loads() {
        let c = catalog();
        assert_eq!(c.message("IEC141I").unwrap().title, "OPEN failed");
        assert!(c.message("$HASP395").is_some());
        assert_eq!(c.abend("S0C7").unwrap().title, "Data exception");
        assert!(c.message("NOPE001I").is_none());
        assert_eq!(
            c.message("IGYPS2121-S").unwrap().title,
            "Data name not defined"
        );
        // Severity changed by the installation (MSGEXIT): same entry.
        assert_eq!(c.message("IGYPS2121-E"), c.message("IGYPS2121-S"));
        assert!(c.message("IGYPS9999-S").is_none());
    }

    /// Messages whose suffix says nothing of their severity.
    #[test]
    fn severity_overrides() {
        let c = catalog();
        let severity = |id: &str| c.message(id).unwrap().severity;
        for id in [
            "ICH408I", "IEF253I", "IEFC612I", "IEC143I", "ICE007A", "$HASP106",
        ] {
            assert_eq!(severity(id), Some(CatalogSeverity::Error), "{id}");
        }
        assert_eq!(severity("IEFC657I"), Some(CatalogSeverity::Warning));
        assert_eq!(severity("IEF234E"), Some(CatalogSeverity::Info));
        assert_eq!(severity("IEF373I"), None);
    }

    /// An IEC message naming an abend code (`OPEN failed (213)`) has a
    /// catalog entry for that abend.
    #[test]
    fn iec_abends_exist() {
        let c = catalog();
        for (id, e) in &c.messages {
            if let Some(code) = e
                .title
                .strip_suffix(')')
                .and_then(|t| t.rsplit_once('('))
                .map(|(_, code)| code)
                .filter(|code| code.len() == 3 && id.starts_with("IEC"))
            {
                assert!(c.abend(&format!("S{code}")).is_some(), "{id}: S{code}");
            }
        }
    }

    #[test]
    fn reasons() {
        let s013 = catalog().abend("S013").unwrap();
        assert!(s013.reason("18").unwrap().contains("member not found"));
        assert_eq!(s013.reason("00000018"), s013.reason("18"));
        assert!(s013.reason("99").is_none());
        let s806 = catalog().abend("S806").unwrap();
        assert!(s806.reason("04").is_some());
    }

    #[test]
    fn every_entry_is_complete() {
        let c = catalog();
        for (id, e) in &c.messages {
            assert!(!e.title.is_empty() && !e.summary.is_empty(), "{id}");
            assert!(
                crate::msgid::is_message_id(id) || crate::cobol::is_compiler_message_id(id),
                "not a message ID: {id}"
            );
        }
        for (code, e) in &c.abends {
            assert!(!e.title.is_empty() && !e.summary.is_empty(), "{code}");
            let hex = &code[1..];
            assert!(
                (code.starts_with('S')
                    && hex.len() == 3
                    && hex.chars().all(|c| c.is_ascii_hexdigit()))
                    || (code.starts_with('U')
                        && hex.len() == 4
                        && hex.chars().all(|c| c.is_ascii_digit())),
                "not an abend code: {code}"
            );
            for reason in e.reasons.keys() {
                assert!(
                    !reason.starts_with('0') && reason.chars().all(|c| c.is_ascii_hexdigit()),
                    "{code} reason {reason}"
                );
            }
        }
    }

    /// The TextMate grammar colors known error messages in red: it must list
    /// every message the catalog reports as an error.
    #[test]
    fn grammar_lists_error_messages() {
        let grammar = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../editors/vscode/syntaxes/jes-sysout.tmLanguage.json"
        ))
        .unwrap();
        let line = grammar
            .lines()
            .skip_while(|l| !l.contains("\"known-messages\""))
            .find(|l| l.contains("\"match\""))
            .unwrap();
        for id in catalog().error_messages() {
            assert!(
                line.contains(id),
                "{id} missing from the grammar's known-messages"
            );
        }
    }

    #[test]
    fn message_pages() {
        assert_eq!(
            message_page_url("IEC141I").as_deref(),
            Some("https://www.ibm.com/docs/en/zos/3.2.0?topic=messages-iec141i")
        );
        assert_eq!(
            message_page_url("$HASP395").as_deref(),
            Some("https://www.ibm.com/docs/en/zos/3.2.0?topic=messages-hasp395")
        );
        assert_eq!(
            message_page_url("IEW2456E").as_deref(),
            Some("https://www.ibm.com/docs/en/zos/3.2.0?topic=messages-iew2456e")
        );
        assert_eq!(message_page_url("IGZ0035S"), None);
        assert_eq!(message_page_url("DSNT408I"), None);
    }

    #[test]
    fn docs_urls() {
        assert_eq!(
            docs_url("IEC141I"),
            "https://www.ibm.com/docs/en/search/IEC141I"
        );
        assert_eq!(
            docs_url("$HASP395"),
            "https://www.ibm.com/docs/en/search/%24HASP395"
        );
    }

    #[test]
    fn catalog_issue_urls() {
        assert_eq!(
            catalog_issue_url("$HASP999"),
            "https://github.com/Peariforme/jes-reader/issues/new?template=message.yml\
             &labels=catalog&title=Catalog%3A%20%24HASP999&id=%24HASP999"
        );
    }

    #[test]
    fn leading_abends() {
        assert_eq!(
            leading_abend("013-18,IGG0191B,JRS013,STEP010,SYSUT1"),
            Some(("S013".into(), "18"))
        );
        assert_eq!(
            leading_abend("B37-04,IFG0554A"),
            Some(("SB37".into(), "04"))
        );
        assert_eq!(leading_abend("JRS0C7 GO COBRUN - STEP"), None);
        assert_eq!(leading_abend("DATA SET X NOT FOUND"), None);
    }
}
