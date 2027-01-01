//! What other crates say in English for agents and the log, in the language of the interface
//! (`SPEC-0369` behaviour 19): a plugin under review, what it contributes and may do, and why a
//! project is trusted. All of them are protected messages: they stand beside a decision about
//! rights.

use std::path::Path;

use ferris_idea_core::trust::{TRUST_ENV, TrustKind, TrustSource};
use ferris_idea_i18n::protected;
use ferris_idea_plugins::{
    ActionKind, Holder, Manifest, NetworkGrant, Permission, Review, ReviewKind,
};

/// What a permission lets a plugin do.
pub(super) fn right(p: Permission) -> String {
    match p {
        Permission::ProjectRead => protected!("settings-plugin-reads"),
        Permission::SuggestCommands => protected!("settings-plugin-suggests"),
        Permission::ProfileNetwork => protected!("settings-plugin-connects"),
    }
    .into()
}

fn named(name: &str, version: &str) -> String {
    format!("{name} {version}").trim_end().to_owned()
}

/// What installing the plugin under review will do.
pub(super) fn headline(r: &Review) -> String {
    let (name, to) = (r.manifest.name.as_str(), r.manifest.version.as_str());
    let plugin = named(name, to);
    match &r.kind {
        ReviewKind::Install => protected!("settings-plugin-install", plugin = plugin),
        ReviewKind::Update { from } => {
            protected!(
                "settings-plugin-update",
                plugin = name,
                from = from,
                to = to
            )
        }
        ReviewKind::Reinstall => protected!("settings-plugin-reinstall", plugin = plugin),
        ReviewKind::Downgrade { from } => {
            protected!(
                "settings-plugin-downgrade",
                plugin = name,
                from = from,
                to = to
            )
        }
        ReviewKind::Replace { from_name, from } => {
            let old = named(from_name, from);
            protected!("settings-plugin-replace", old = old, plugin = plugin)
        }
    }
    .into()
}

/// What installing it did.
pub(super) fn installed(r: &Review) -> String {
    let (name, to) = (r.manifest.name.as_str(), r.manifest.version.as_str());
    let plugin = named(name, to);
    match &r.kind {
        ReviewKind::Install => protected!("settings-plugin-installed", plugin = plugin),
        ReviewKind::Update { from } => {
            protected!(
                "settings-plugin-updated",
                plugin = name,
                from = from,
                to = to
            )
        }
        ReviewKind::Reinstall => protected!("settings-plugin-reinstalled", plugin = plugin),
        ReviewKind::Downgrade { from } => {
            protected!(
                "settings-plugin-downgraded",
                plugin = name,
                from = from,
                to = to
            )
        }
        ReviewKind::Replace { from_name, from } => {
            let old = named(from_name, from);
            protected!("settings-plugin-replaced", old = old, plugin = plugin)
        }
    }
    .into()
}

/// What a plugin adds, as `ferris_idea_plugins::contributions` says it in English.
pub(super) fn contributions(m: &Manifest) -> Vec<String> {
    let has = |kind: ActionKind| m.actions.iter().any(|a| a.kind == kind);
    let actions = m.actions.iter().filter(|a| !a.kind.is_extension()).count();
    let mut out: Vec<String> = Vec::new();
    if actions > 0 {
        out.push(protected!("settings-plugin-actions", n = actions).into());
    }
    if has(ActionKind::Complete) {
        out.push(protected!("settings-plugin-completion").into());
    }
    if has(ActionKind::Inspect) {
        out.push(protected!("settings-plugin-inspections").into());
    }
    if has(ActionKind::Status) {
        out.push(protected!("settings-plugin-status-bar").into());
    }
    if has(ActionKind::Panel) {
        out.push(protected!("settings-plugin-tool-window").into());
    }
    if has(ActionKind::RunConfig) {
        out.push(protected!("settings-plugin-run-configurations").into());
    }
    if has(ActionKind::Connector) {
        out.push(protected!("settings-plugin-database-connector").into());
    }
    if !m.file_types.is_empty() {
        let types: Vec<String> = (m.file_types.iter())
            .map(|t| {
                let ends: Vec<String> = t.extensions.iter().map(|e| format!(".{e}")).collect();
                format!("{} ({})", t.name, ends.join(", "))
            })
            .collect();
        out.push(protected!("settings-plugin-file-types", types = types.join(", ")).into());
    }
    out
}

/// A host a plugin may reach and for whom.
pub(super) fn network_grant(g: &NetworkGrant) -> String {
    let host = g.target().label();
    let date = g.granted.get(..10).unwrap_or(&g.granted);
    match g.holder {
        Holder::User => protected!("settings-plugin-network-you", host = host, date = date),
        Holder::Agent => protected!("settings-plugin-network-agents", host = host, date = date),
    }
    .into()
}

/// The protocols whose TLS request the host makes for the plugin.
pub(super) fn tls_upgrade(m: &Manifest) -> Option<String> {
    let line = ferris_idea_plugins::tls_upgrade_line(m)?;
    // The line is "TLS upgrade: <protocols> (request sent by Ferris IDEA)".
    let protocols = line.split_once(": ")?.1.rsplit_once(" (")?.0;
    Some(protected!("settings-plugin-tls", protocols = protocols).into())
}

/// Why the project is trusted.
pub(super) fn trusted(source: &TrustSource) -> String {
    let path = |p: &Path| ferris_idea_core::verbatim::shown(p);
    match source {
        TrustSource::NotEnforced => protected!("settings-trust-by-switch"),
        TrustSource::Environment(v) => {
            let variable = format!("{TRUST_ENV}={v}");
            protected!("settings-trust-by-environment", variable = variable)
        }
        TrustSource::Process(p) => protected!("settings-trust-by-session", path = path(p)),
        TrustSource::Location(l) => match l.kind {
            TrustKind::Project => protected!("settings-trust-by-project", path = path(&l.path)),
            TrustKind::Folder => protected!("settings-trust-by-folder", path = path(&l.path)),
        },
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::trust::TrustedLocation;

    /// In English the window says what the other crates say.
    #[test]
    fn the_english_is_that_of_the_other_crates() {
        for p in [
            Permission::ProjectRead,
            Permission::SuggestCommands,
            Permission::ProfileNetwork,
        ] {
            assert_eq!(right(p), p.describe());
        }
        let at = |kind| TrustedLocation {
            path: "/w/shop".into(),
            kind,
        };
        for s in [
            TrustSource::NotEnforced,
            TrustSource::Environment("1".into()),
            TrustSource::Process("/w/shop".into()),
            TrustSource::Location(at(TrustKind::Project)),
            TrustSource::Location(at(TrustKind::Folder)),
        ] {
            let said = format!("This project is trusted: {}", s.describe());
            assert_eq!(trusted(&s), said);
        }
    }
}
