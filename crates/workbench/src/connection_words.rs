//! What `crates/database` knows about a connection, in the window's language (`SPEC-0369`
//! behaviours 1 and 14): how far a database system was tested, what a test found, what a weaker SSL
//! mode does not check.

use ferris_idea_database::connector::{Category, Status};
use ferris_idea_database::{
    ConnectionColor, ConnectionForm, ConnectionTest, Connector, SslMode, SslWarning,
};
use ferris_idea_i18n::{Protected, protected, t};

use crate::said::Said;

/// The heading of `category` in the list of database systems.
pub fn category(category: Category) -> String {
    match category {
        Category::Relational => t!("conn-category-relational"),
        Category::DistributedSql => t!("conn-category-distributed"),
        Category::Cloud => t!("conn-category-cloud"),
        Category::Analytics => t!("conn-category-analytics"),
        Category::TimeSeries => t!("conn-category-time-series"),
        Category::Embedded => t!("conn-category-embedded"),
        Category::Other => t!("conn-category-other"),
        Category::Document => t!("conn-category-document"),
        Category::KeyValue => t!("conn-category-key-value"),
        Category::WideColumn => t!("conn-category-wide-column"),
    }
}

/// The badge of a system that Ferris IDEA does not test itself.
pub fn badge(status: Status) -> Option<String> {
    match status {
        Status::Supported => None,
        Status::Beta => Some(t!("conn-badge-beta")),
        Status::User => Some(t!("conn-badge-user")),
        Status::Imported => Some(t!("conn-badge-imported")),
    }
}

/// How far Ferris IDEA vouches for `connector`.
pub fn test_level(connector: &Connector) -> String {
    match (connector.status, &connector.tested) {
        (Status::Supported, Some(system)) => {
            // The connector's file says where it was tested in English.
            let system = match system.strip_suffix(" (local reference server)") {
                Some(name) => t!("conn-level-reference-server", system = name),
                None => system.clone(),
            };
            t!("conn-level-tested", system = system)
        }
        (Status::Supported, None) => t!("conn-level-supported"),
        (Status::Beta, _) => t!("conn-level-beta"),
        (Status::User, _) => t!("conn-level-user"),
        (Status::Imported, _) => t!("conn-level-imported"),
    }
}

/// The colour of a connection, or that it has none.
pub fn color(color: Option<ConnectionColor>) -> String {
    match color {
        None => t!("conn-color-none"),
        Some(ConnectionColor::Red) => t!("conn-color-red"),
        Some(ConnectionColor::Orange) => t!("conn-color-orange"),
        Some(ConnectionColor::Yellow) => t!("conn-color-yellow"),
        Some(ConnectionColor::Green) => t!("conn-color-green"),
        Some(ConnectionColor::Blue) => t!("conn-color-blue"),
        Some(ConnectionColor::Violet) => t!("conn-color-violet"),
        Some(ConnectionColor::Gray) => t!("conn-color-gray"),
    }
}

/// What the weaker SSL mode does not check, and the mode that does (`SPEC-0016` v7 behaviour 16).
pub fn ssl_warning(warning: &SslWarning) -> Protected {
    match warning.mode {
        SslMode::Disable => protected!("conn-asks-ssl-disable"),
        SslMode::Prefer => protected!("conn-asks-ssl-prefer"),
        SslMode::Require => protected!("conn-asks-ssl-require"),
        SslMode::VerifyCa => protected!("conn-asks-ssl-verify-ca"),
        SslMode::VerifyFull => Protected::english(warning.text()),
    }
}

/// The same marker in the connection's details, where the mode stands on the line above.
pub fn not_checked(warning: &SslWarning) -> Protected {
    match warning.mode {
        SslMode::Disable => protected!("conn-asks-not-checked-disable"),
        SslMode::Prefer => protected!("conn-asks-not-checked-prefer"),
        SslMode::Require => protected!("conn-asks-not-checked-require"),
        SslMode::VerifyCa => protected!("conn-asks-not-checked-verify-ca"),
        SslMode::VerifyFull => Protected::english(warning.not_checked),
    }
}

/// The result of Test Connection and the lines under it (`SPEC-0108` v3).
pub fn tested(test: ConnectionTest) -> (Said, Vec<Said>) {
    let name = test.name.clone();
    let mut lines = Vec::new();
    let server = match &test.server_version {
        Some(version) => format!("{} {version}", test.product),
        None => test.product.clone(),
    };
    lines.push(Said::new(move || t!("conn-test-server", server = &server)));
    let driver = test.driver.clone();
    lines.push(Said::new(move || t!("conn-driver", driver = &driver)));
    let time = test.round_trip();
    lines.push(Said::new(move || t!("conn-test-round-trip", time = &time)));
    if let Some(tls) = test.tls {
        lines.push(Said::new(move || {
            if tls {
                t!("conn-test-tls-yes")
            } else {
                t!("conn-test-tls-no")
            }
        }));
    }
    if let Some(file) = test.file {
        let file = file.display().to_string();
        lines.push(Said::new(move || t!("conn-test-file", file = &file)));
    }
    if let Some(host) = test.tunnel {
        lines.push(Said::new(move || t!("conn-test-tunnel", host = &host)));
    }
    let summary = Said::new(move || t!("conn-test-connected", name = &name));
    (summary, lines)
}

/// What the dialog says about a form filled from the project's `.idea`.
pub fn from_idea(form: &ConnectionForm) -> Said {
    if form.dialect.file_based() {
        Said::new(|| t!("conn-from-idea-file"))
    } else {
        Said::new(|| t!("conn-from-idea-server"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The English of the window and of `crates/database`, which the MCP tools send, agree.
    #[test]
    fn the_english_words_are_those_of_the_database_crate() {
        let test = ConnectionTest {
            name: "shop".into(),
            product: "PostgreSQL".into(),
            server_version: Some("17.2".into()),
            driver: "sqlx".into(),
            ping: std::time::Duration::from_micros(1500),
            tls: Some(true),
            file: Some("/work/a.db".into()),
            tunnel: Some("bastion".into()),
        };
        let (summary, lines) = tested(test.clone());
        assert_eq!(summary.text(), test.summary());
        let lines: Vec<String> = lines.iter().map(Said::text).collect();
        assert_eq!(lines, test.detail_lines());
        for mode in [
            SslMode::Disable,
            SslMode::Prefer,
            SslMode::Require,
            SslMode::VerifyCa,
        ] {
            let warning = SslWarning::of(ferris_idea_database::Dialect::PostgreSql, mode).unwrap();
            assert_eq!(ssl_warning(&warning).as_str(), warning.text());
            let marker = format!("Not checked: {}", warning.not_checked);
            assert_eq!(not_checked(&warning).as_str(), marker);
        }
        for connector in ferris_idea_database::Catalogue::built_in().connectors {
            assert_eq!(test_level(&connector), connector.test_level());
            assert_eq!(category(connector.category), connector.category.label());
            assert_eq!(badge(connector.status).as_deref(), connector.status.badge());
        }
    }
}
