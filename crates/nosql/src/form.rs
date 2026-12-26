//! Store connections from the connection dialog and MCP (`SPEC-0310` behaviours 1–4, 6, 8): the
//! dialog's host/port/database/user/SSL fields become a store URL; the password goes to the
//! keychain, never into the file.

use std::path::Path;

use ferris_idea_database::{ConnectionForm, Secret, SecretStore, SslMode, secret_ref};

use crate::{
    Endpoint, MongoSession, RedisSession, StoreError, StoreProfile, System, Tls, load_stores,
    save_stores, sql_connection_ids, unique_store_id,
};

/// The store system of connector `id` when it is a non-relational store (SPEC-0300 catalogue).
pub fn store_system(id: &str) -> Option<System> {
    let c = ferris_idea_database::catalogue().get(id)?.clone();
    if !c.is_store() {
        return None;
    }
    match c.family.name() {
        "mongodb" => Some(System::Mongodb),
        "redis" => Some(System::Redis),
        _ => None,
    }
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The options of a MongoDB URL that set or weaken TLS, and Redis' own.
const TLS_OPTIONS: [&str; 6] = [
    "tls",
    "ssl",
    "tlsAllowInvalidCertificates",
    "tlsAllowInvalidHostnames",
    "tlsInsecure",
    "insecure",
];

fn is_any(key: &str, of: &[&str]) -> bool {
    of.iter().any(|o| key.eq_ignore_ascii_case(o))
}

/// An option's text for the query part; `/`, `:`, `,` and `@` may stand there as they are.
fn encode_option(s: &str) -> String {
    s.split_inclusive(['/', ':', ',', '@'])
        .map(|part| match part.char_indices().last() {
            Some((i, c)) if matches!(c, '/' | ':' | ',' | '@') => {
                format!("{}{c}", encode(&part[..i]))
            }
            _ => encode(part),
        })
        .collect()
}

/// A host as a URL needs it: a bare IPv6 address in brackets.
fn url_host(host: &str) -> String {
    if host.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

/// The SSL mode that stands for the transport security of a URL.
fn ssl_of(tls: Tls) -> SslMode {
    match tls {
        Tls::Off => SslMode::Disable,
        Tls::Unverified => SslMode::Require,
        Tls::Verified => SslMode::VerifyFull,
    }
}

/// The store URL the dialog's fields describe, if its system is a store.
pub fn form_url(form: &ConnectionForm) -> Option<Result<(System, String), StoreError>> {
    let system = store_system(form.system.as_deref()?)?;
    Some(compose(system, form, None).map(|url| (system, url)))
}

/// The URL of `form`; what only `base` (the URL being edited) says is kept (v5 behaviour 10).
fn compose(
    system: System,
    form: &ConnectionForm,
    base: Option<&Endpoint>,
) -> Result<String, StoreError> {
    let host = form.host.trim();
    if host.is_empty() {
        return Err(StoreError::Url("host is required".into()));
    }
    let port = match form.port.trim() {
        "" => None,
        p => match p.parse::<u16>() {
            Ok(p) if p > 0 => Some(p),
            _ => return Err(StoreError::Url(format!("invalid port `{p}`"))),
        },
    };
    let many = host.contains(',');
    if many && port.is_some() {
        return Err(StoreError::Url(
            "with several hosts each port stands behind its host; leave Port empty".into(),
        ));
    }
    // `prefer` off the loopback is TLS without certificate checks, as `require` (SPEC-0310 v4
    // behaviour 3, SPEC-0016 v3); plain text only for a store on the loopback.
    let ssl = match form.ssl {
        SslMode::Prefer if !ferris_idea_database::is_loopback(Some(host)) => SslMode::Require,
        mode => mode,
    };
    let tls = matches!(
        ssl,
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull
    );
    let srv = base.is_some_and(|b| b.srv);
    let scheme = match (system, tls) {
        (System::Mongodb, _) if srv => "mongodb+srv",
        (System::Mongodb, _) => "mongodb",
        (System::Redis, false) => "redis",
        (System::Redis, true) => "rediss",
    };
    let user = form.user.trim();
    let mut url = format!("{scheme}://");
    if !user.is_empty() {
        url.push_str(&encode(user));
        url.push('@');
    }
    let hosts: Vec<String> = host.split(',').map(|h| url_host(h.trim())).collect();
    url.push_str(&hosts.join(","));
    if let Some(p) = port {
        url.push_str(&format!(":{p}"));
    }
    url.push('/');
    url.push_str(&encode(form.database.trim()));
    let same_ssl = base.is_some_and(|b| ssl_of(b.tls) == ssl);
    let mut query: Vec<String> = Vec::new();
    if !same_ssl {
        match (system, ssl) {
            (System::Mongodb, SslMode::VerifyFull | SslMode::VerifyCa) => {
                query.push("tls=true".into());
            }
            (System::Mongodb, SslMode::Require) => {
                query.push("tls=true".into());
                query.push("tlsAllowInvalidCertificates=true".into());
            }
            // A seed list means TLS unless the URL says otherwise.
            (System::Mongodb, _) if srv => query.push("tls=false".into()),
            (System::Redis, SslMode::Require) => query.push("insecure=true".into()),
            _ => {}
        }
    }
    let had_user = base.is_some_and(|b| b.user.is_some());
    let mut auth_source = false;
    for (key, value) in base.map(|b| b.options.as_slice()).unwrap_or_default() {
        let of_tls =
            is_any(key, &TLS_OPTIONS) || (!tls && key.to_ascii_lowercase().starts_with("tls"));
        let of_login = is_any(key, &["authSource", "authMechanism"]);
        if (of_tls && !same_ssl) || (of_login && had_user && user.is_empty()) {
            continue;
        }
        auth_source |= is_any(key, &["authSource"]);
        query.push(format!("{}={}", encode_option(key), encode_option(value)));
    }
    // The DNS record of a seed list may name the login database, so nothing is written over it.
    let by_seed_list = srv && had_user;
    if system == System::Mongodb && !user.is_empty() && !auth_source && !by_seed_list {
        // Without `authSource` a user logs in against the URL's database, else `admin`: a changed
        // database must not move the login.
        let source = base
            .filter(|_| had_user)
            .and_then(|b| b.database.as_deref())
            .unwrap_or("admin");
        query.push(format!("authSource={}", encode_option(source)));
    }
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    Ok(url)
}

/// The profile a dialog form describes (id given), or `None` for an SQL system.
pub fn form_profile(form: &ConnectionForm, id: &str) -> Option<Result<StoreProfile, StoreError>> {
    Some(form_url(form)?.and_then(|(_, url)| profile_of(form, id, &url)))
}

fn profile_of(form: &ConnectionForm, id: &str, url: &str) -> Result<StoreProfile, StoreError> {
    let mut p = StoreProfile::from_url(&form.name, url)?;
    p.id = id.to_owned();
    p.read_only = form.read_only;
    p.validate()?;
    Ok(p)
}

/// The dialog's fields for the saved `store` (v5 behaviour 10).
pub fn store_form(store: &StoreProfile) -> Result<ConnectionForm, StoreError> {
    let e = store.endpoint()?;
    let catalogue = ferris_idea_database::catalogue();
    let id = match store.system {
        System::Mongodb => "mongodb",
        System::Redis => "redis",
    };
    let connector = catalogue
        .get(id)
        .ok_or_else(|| StoreError::Url(format!("unknown system {}", store.system.label())))?;
    let mut form = ConnectionForm::for_connector(connector);
    form.name = store.name.clone();
    (form.host, form.port) = match e.hosts.as_slice() {
        [(host, port)] => (
            host.clone(),
            port.map(|p| p.to_string()).unwrap_or_default(),
        ),
        many => {
            let each: Vec<String> = many
                .iter()
                .map(|(h, p)| match p {
                    Some(p) => format!("{}:{p}", url_host(h)),
                    None => url_host(h),
                })
                .collect();
            (each.join(","), String::new())
        }
    };
    form.database = e.database.clone().unwrap_or_default();
    form.user = e.user.clone().unwrap_or_default();
    form.ssl = ssl_of(e.tls);
    form.read_only = store.read_only;
    Ok(form)
}

/// What the URL of `store` says beyond the dialog's fields and stays when it is edited there
/// (v5 behaviour 10): the seed list scheme and the options that are not about TLS.
pub fn kept_options(store: &StoreProfile) -> Vec<String> {
    let Ok(e) = store.endpoint() else {
        return Vec::new();
    };
    let seed = e.srv.then(|| "mongodb+srv".to_owned());
    let options = e
        .options
        .iter()
        .filter(|(k, _)| !is_any(k, &TLS_OPTIONS))
        .map(|(k, v)| format!("{k}={v}"));
    seed.into_iter().chain(options).collect()
}

/// `store` as the dialog's `form` changes it (v5 behaviour 10): fields left alone leave the URL as
/// it was written.
pub fn edited_store(
    store: &StoreProfile,
    form: &ConnectionForm,
) -> Result<StoreProfile, StoreError> {
    if form.system.as_deref().and_then(store_system) != Some(store.system) {
        return Err(StoreError::Invalid {
            name: store.name.clone(),
            reason: format!(
                "a saved {} store keeps its database system; add a new connection for another one",
                store.system.label()
            ),
        });
    }
    let was = store_form(store)?;
    let fields =
        |f: &ConnectionForm| [&f.host, &f.port, &f.database, &f.user].map(|t| t.trim().to_owned());
    let url = if fields(&was) == fields(form) && was.ssl == form.ssl {
        store.url.clone()
    } else {
        compose(store.system, form, Some(&store.endpoint()?))?
    };
    let edited = profile_of(form, &store.id, &url)?;
    Ok(StoreProfile {
        secret: store.secret.clone(),
        ai: store.ai.clone(),
        ..edited
    })
}

/// The store that a `url` pasted into the dialog names (v9 behaviour 18), or `None` when it is no
/// store's URL.
pub fn pasted_store(name: &str, url: &str) -> Option<Result<StoreProfile, StoreError>> {
    let url = url.trim();
    let (scheme, _) = url.split_once("://")?;
    if !["mongodb", "mongodb+srv", "redis", "rediss"].contains(&scheme) {
        return None;
    }
    let read = StoreProfile::from_url(name, url).and_then(|p| p.endpoint().map(|_| p));
    Some(read.map_err(|e| match e {
        // The reason may quote a piece of the password when it holds a `/` or `@`.
        StoreError::Url(_) if url.contains('@') => {
            StoreError::Url("it cannot be read; a password does not belong into it".into())
        }
        e => e,
    }))
}

/// The store that saving or testing `form` means: the saved store `id` with its changes, a new one
/// (with what only the `pasted` URL says), or `None` for an SQL connection.
pub fn dialog_store(
    root: &Path,
    id: Option<&str>,
    form: &ConnectionForm,
    pasted: Option<&StoreProfile>,
) -> Option<Result<StoreProfile, StoreError>> {
    if let (None, Some(base)) = (id, pasted) {
        return Some(edited_store(base, form));
    }
    if let Some(id) = id {
        match load_stores(root) {
            Ok(stores) => {
                if let Some(store) = stores.iter().find(|s| s.id == id) {
                    return Some(edited_store(store, form));
                }
            }
            // Only a store system needs the file.
            Err(e) => {
                if form.system.as_deref().and_then(store_system).is_some() {
                    return Some(Err(e));
                }
            }
        }
    }
    form_profile(form, id.unwrap_or("new"))
}

/// Adds or changes a store from `profile`; a typed `password` goes to the keychain first. Keeps
/// the agent rights and keychain entry of the store it replaces. Returns the name.
pub fn save_store(
    root: &Path,
    mut profile: StoreProfile,
    replace: Option<&str>,
    password: Option<&str>,
    secrets: &dyn SecretStore,
) -> Result<String, StoreError> {
    let mut stores = load_stores(root)?;
    let sql = sql_connection_ids(root);
    let base = replace.and_then(|id| stores.iter().position(|s| s.id == id));
    match base {
        Some(i) => {
            profile.id = stores[i].id.clone();
            profile.ai = stores[i].ai.clone();
            profile.secret = stores[i].secret.clone();
        }
        None => profile.id = unique_store_id(&profile.name, &stores, &sql),
    }
    profile.validate()?;
    if let Some(pw) = password {
        let reference = profile
            .secret
            .clone()
            .unwrap_or_else(|| secret_ref(&profile.id));
        secrets
            .set(&reference, &Secret::new(pw))
            .map_err(|e| StoreError::Keychain(e.to_string()))?;
        profile.secret = Some(reference);
    }
    let name = profile.name.clone();
    match base {
        Some(i) => stores[i] = profile,
        None => stores.push(profile),
    }
    save_stores(root, &stores)?;
    Ok(name)
}

/// Removes store `id` and its keychain entry; returns its name.
pub fn remove_store(
    root: &Path,
    id: &str,
    secrets: &dyn SecretStore,
) -> Result<String, StoreError> {
    let mut stores = load_stores(root)?;
    let i = stores
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| StoreError::File(format!("no store `{id}`")))?;
    let removed = stores.remove(i);
    if let Some(reference) = &removed.secret {
        secrets
            .delete(reference)
            .map_err(|e| StoreError::Keychain(e.to_string()))?;
    }
    save_stores(root, &stores)?;
    Ok(removed.name)
}

/// Connects and answers "Connected: MongoDB 8.2.12" (Test Connection, SPEC-0310 behaviour 4).
pub async fn test_store(
    profile: &StoreProfile,
    password: Option<Secret>,
) -> Result<String, StoreError> {
    let version = match profile.system {
        System::Mongodb => {
            MongoSession::connect(profile, password)
                .await?
                .server_version()
                .await?
        }
        System::Redis => {
            RedisSession::connect(profile, password)
                .await?
                .server_version()
                .await?
        }
    };
    Ok(format!("Connected: {} {version}", profile.system.label()))
}

/// Test Connection from the dialog: the typed password, else the keychain's; blocking.
pub fn test_store_form(
    root: &Path,
    id: Option<&str>,
    profile: &StoreProfile,
    password: Option<&str>,
    secrets: &dyn SecretStore,
) -> Result<String, String> {
    let mut profile = profile.clone();
    if let Some(base) = id.and_then(|id| load_stores(root).ok()?.into_iter().find(|s| s.id == id)) {
        profile.secret = base.secret;
    }
    let password = match password {
        Some(pw) => Some(Secret::new(pw)),
        None => profile.password(secrets).map_err(|e| match e {
            StoreError::MissingCredentials {
                service, account, ..
            } => format!(
                "no password in the keychain for {service}/{account}; type it into the dialog"
            ),
            other => other.to_string(),
        })?,
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(test_store(&profile, password))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_database::MemoryStore;

    fn form(system: &str, ssl: SslMode) -> ConnectionForm {
        ConnectionForm {
            name: "Shop".into(),
            dialect: ferris_idea_database::Dialect::PostgreSql,
            system: Some(system.into()),
            host: "db.local".into(),
            port: "27018".into(),
            database: "shop".into(),
            user: "app user".into(),
            path: String::new(),
            ssl,
            read_only: true,
            extras: Default::default(),
        }
    }

    #[test]
    fn a_pasted_url_becomes_the_fields_and_keeps_the_rest() {
        let url = "mongodb+srv://app@cluster.example/shop?replicaSet=rs0&authSource=users";
        let pasted = pasted_store("", &format!(" {url}\n")).unwrap().unwrap();
        let mut form = store_form(&pasted).unwrap();
        assert_eq!(
            (form.host.as_str(), form.database.as_str(), form.ssl),
            ("cluster.example", "shop", SslMode::VerifyFull)
        );
        form.name = "docs".into();
        let root = std::env::temp_dir();
        let stored = |f: &ConnectionForm| {
            dialog_store(&root, None, f, Some(&pasted))
                .unwrap()
                .unwrap()
        };
        assert_eq!(
            (stored(&form).name, stored(&form).url),
            ("docs".into(), url.into())
        );
        form.database = "other".into();
        let changed = stored(&form).url;
        assert!(changed.starts_with("mongodb+srv://app@cluster.example/other?"));
        assert!(changed.contains("replicaSet=rs0") && changed.contains("authSource=users"));

        for sql in ["postgres://h/db", "h:27017", "mongodb"] {
            assert!(pasted_store("", sql).is_none(), "{sql}");
        }
        for (secret, why) in [
            ("redis://:geheim@h/0", "must not contain a password"),
            ("redis://u:geheim/x@h/0", "does not belong"),
            (
                "mongodb://h/?password=geheim",
                "must not contain a password",
            ),
        ] {
            let e = pasted_store("", secret).unwrap().unwrap_err().to_string();
            assert!(e.contains(why) && !e.contains("geheim"), "{e}");
        }
    }

    #[test]
    fn dialog_fields_become_store_urls() {
        let url = |f: &ConnectionForm| form_url(f).unwrap().unwrap().1;
        assert_eq!(
            url(&form("mongodb", SslMode::Disable)),
            "mongodb://app%20user@db.local:27018/shop?authSource=admin"
        );
        assert_eq!(
            url(&form("documentdb", SslMode::Require)),
            "mongodb://app%20user@db.local:27018/shop?tls=true&tlsAllowInvalidCertificates=true&authSource=admin"
        );
        let mut r = form("redis", SslMode::VerifyFull);
        r.database = "2".into();
        r.port.clear();
        r.user.clear();
        assert_eq!(url(&r), "rediss://db.local/2");
        r.ssl = SslMode::Require;
        assert_eq!(url(&r), "rediss://db.local/2?insecure=true");
        assert!(
            form_url(&form("tidb", SslMode::Prefer)).is_none(),
            "SQL systems stay SQL"
        );
        assert!(
            form_url(&form("cassandra", SslMode::Prefer)).is_none(),
            "planned systems"
        );
        let mut v = form("valkey", SslMode::Disable);
        v.database = "1".into();
        let p = form_profile(&v, "x").unwrap().unwrap();
        assert_eq!(
            (p.system, p.read_only, p.id.as_str()),
            (System::Redis, true, "x")
        );
    }

    /// SPEC-0310 v4 AK-10: `prefer` off the loopback is the TLS URL of `require`; plain text only
    /// for a store on the loopback.
    #[test]
    fn prefer_needs_tls_off_the_loopback() {
        let url = |f: &ConnectionForm| form_url(f).unwrap().unwrap().1;
        let at = |system: &str, host: &str| {
            let mut f = form(system, SslMode::Prefer);
            f.host = host.into();
            f.user.clear();
            f.port.clear();
            url(&f)
        };
        assert_eq!(
            at("mongodb", "db.local"),
            "mongodb://db.local/shop?tls=true&tlsAllowInvalidCertificates=true"
        );
        assert_eq!(
            at("redis", "db.local"),
            "rediss://db.local/shop?insecure=true"
        );
        assert_eq!(at("mongodb", "localhost"), "mongodb://localhost/shop");
        assert_eq!(at("redis", "127.0.0.1"), "redis://127.0.0.1/shop");
    }

    #[test]
    fn saving_keeps_the_password_in_the_keychain_and_removing_deletes_it() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-store-form-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let secrets = MemoryStore::default();
        let p = StoreProfile::from_url("Cache", "redis://default@localhost/0").unwrap();
        save_store(&dir, p.clone(), None, Some("s3cret"), &secrets).unwrap();
        let text = std::fs::read_to_string(dir.join(crate::STORE_FILE)).unwrap();
        assert!(!text.contains("s3cret"), "{text}");
        let saved = load_stores(&dir).unwrap();
        assert_eq!(
            saved[0].password(&secrets).unwrap().unwrap().expose(),
            "s3cret"
        );
        // A second store whose name gives the same id gets its own id.
        let mut q = p;
        q.name = "cache".into();
        save_store(&dir, q, None, None, &secrets).unwrap();
        assert_eq!(load_stores(&dir).unwrap()[1].id, "cache-2");
        assert_eq!(remove_store(&dir, "cache", &secrets).unwrap(), "Cache");
        assert!(secrets.get(&secret_ref("cache")).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn redis_from_the_dialog_list_is_saved_as_a_store() {
        // The form the connection dialog builds when Redis is picked from the system list.
        let redis = ferris_idea_database::catalogue()
            .get("redis")
            .unwrap()
            .clone();
        let mut f = ConnectionForm::for_connector(&redis);
        f.name = "cache".into();
        f.host = "127.0.0.1".into();
        f.port = "1".into();
        f.database = "2".into();
        let p = form_profile(&f, "new").expect("Redis is a store").unwrap();
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-store-dialog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let name = save_store(&dir, p, None, None, &MemoryStore::default()).unwrap();
        assert_eq!(name, "cache");
        let text = std::fs::read_to_string(dir.join(crate::STORE_FILE)).unwrap();
        assert!(text.contains("[ferris-idea]"), "ADR-0021 envelope: {text}");
        assert!(text.contains("kind = \"stores\""), "{text}");
        // New connections use TLS with certificate checks by default (SPEC-0016 v2, IMP-0370).
        assert!(text.contains("url = \"rediss://127.0.0.1:1/2\""), "{text}");
        assert!(
            !dir.join(".ferris-idea/connections.toml").exists(),
            "not an SQL connection"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn saved(url: &str) -> StoreProfile {
        StoreProfile::from_url("docs", url).unwrap()
    }

    /// `url` after `change` in the dialog.
    fn edited(url: &str, change: impl Fn(&mut ConnectionForm)) -> String {
        let store = saved(url);
        let mut form = store_form(&store).unwrap();
        change(&mut form);
        edited_store(&store, &form).unwrap().url
    }

    /// SPEC-0310 v5 AK-12: opening and saving changes nothing, whatever the URL says.
    #[test]
    fn editing_other_fields_keeps_the_url_as_written() {
        for url in [
            "mongodb://localhost",
            "mongodb+srv://app@cluster.example/shop?retryWrites=true&w=majority",
            "mongodb://app@a.example:1,b.example/shop?replicaSet=rs0&ssl=true",
            "mongodb://[::1]:27018/?tls=true&tlsInsecure=true",
            "redis://h",
            "rediss://default@h:1/3?insecure=true",
        ] {
            let same = edited(url, |f| {
                f.name = "renamed".into();
                f.read_only = true;
            });
            assert_eq!(same, url);
        }
    }

    #[test]
    fn editing_keeps_what_the_dialog_does_not_show() {
        assert_eq!(
            edited(
                "mongodb+srv://app@cluster.example/shop?w=majority&authSource=admin",
                |f| f.database = "stock".into()
            ),
            "mongodb+srv://app@cluster.example/stock?w=majority&authSource=admin"
        );
        let many = "mongodb://a.example:1,b.example:2/shop?replicaSet=rs0";
        assert_eq!(
            store_form(&saved(many)).unwrap().host,
            "a.example:1,b.example:2"
        );
        assert_eq!(
            edited(many, |f| f.host = "a.example:1, c.example:3".into()),
            "mongodb://a.example:1,c.example:3/shop?replicaSet=rs0"
        );
        let store = saved(many);
        let mut f = store_form(&store).unwrap();
        f.port = "5".into();
        let refused = edited_store(&store, &f).unwrap_err().to_string();
        assert!(refused.contains("leave Port empty"), "{refused}");
        assert_eq!(
            edited("mongodb://[::1]:27018/shop", |f| f.port = "1".into()),
            "mongodb://[::1]:1/shop"
        );
        assert_eq!(
            edited("mongodb://h/shop?readPreferenceTags=dc:ny,rack:1", |f| f
                .database =
                "s".into()),
            "mongodb://h:27017/s?readPreferenceTags=dc:ny,rack:1"
        );
        assert_eq!(
            kept_options(&saved(
                "mongodb+srv://c.example/?replicaSet=rs0&tls=true&w=2"
            )),
            ["mongodb+srv", "replicaSet=rs0", "w=2"]
        );
    }

    #[test]
    fn editing_the_database_does_not_move_the_login() {
        let to = |url: &str| edited(url, |f| f.database = "new".into());
        assert_eq!(
            to("mongodb://app@h:1/old"),
            "mongodb://app@h:1/new?authSource=old"
        );
        assert_eq!(
            to("mongodb://app@h:1/"),
            "mongodb://app@h:1/new?authSource=admin"
        );
        assert_eq!(
            to("mongodb+srv://app@c.example/old"),
            "mongodb+srv://app@c.example/new"
        );
        // Without a user nothing is left of the login.
        assert_eq!(
            edited("mongodb://app@h:1/old?authSource=x", |f| f.user.clear()),
            "mongodb://h:1/old"
        );
    }

    #[test]
    fn editing_the_ssl_mode_drops_the_weaker_options() {
        let strict = |url: &str| edited(url, |f| f.ssl = SslMode::VerifyFull);
        let url = strict(
            "mongodb://h:1/?tls=true&tlsAllowInvalidCertificates=true&tlsAllowInvalidHostnames=true&w=2",
        );
        assert_eq!(url, "mongodb://h:1/?tls=true&w=2");
        assert_eq!(saved(&url).endpoint().unwrap().tls, Tls::Verified);
        assert_eq!(strict("rediss://h:1/0?insecure=true"), "rediss://h:1/0");
        // A seed list is plain text only when the URL says so.
        let plain = edited("mongodb+srv://c.example/", |f| f.ssl = SslMode::Disable);
        assert_eq!(saved(&plain).endpoint().unwrap().tls, Tls::Off);
        // A host off the loopback does not become plain text by `prefer`.
        let moved = edited("redis://localhost:1/0", |f| {
            f.host = "db.example".into();
            f.ssl = SslMode::Prefer;
        });
        assert_eq!(moved, "rediss://db.example:1/0?insecure=true");
    }

    #[test]
    fn editing_keeps_id_rights_and_keychain_entry_and_refuses_another_system() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-store-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let secrets = MemoryStore::default();
        let mut store = saved("mongodb://app@localhost:1/shop?authSource=admin");
        store.ai = [ferris_idea_database::Permission::ReadSchema].into();
        save_store(&dir, store, None, Some("first"), &secrets).unwrap();
        let before = load_stores(&dir).unwrap()[0].clone();

        let mut form = store_form(&before).unwrap();
        form.name = "documents".into();
        form.port = "2".into();
        let changed = dialog_store(&dir, Some("docs"), &form, None)
            .unwrap()
            .unwrap();
        save_store(&dir, changed, Some("docs"), None, &secrets).unwrap();
        let after = load_stores(&dir).unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(
            after[0],
            StoreProfile {
                name: "documents".into(),
                url: "mongodb://app@localhost:2/shop?authSource=admin".into(),
                ..before
            }
        );
        assert_eq!(
            after[0].password(&secrets).unwrap().unwrap().expose(),
            "first"
        );

        for system in [Some("redis".to_owned()), None] {
            form.system = system;
            let e = dialog_store(&dir, Some("docs"), &form, None)
                .expect("a saved store never becomes an SQL connection")
                .unwrap_err()
                .to_string();
            assert!(e.contains("keeps its database system"), "{e}");
        }
        assert!(
            dialog_store(&dir, Some("shop"), &form, None).is_none(),
            "an SQL connection"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
