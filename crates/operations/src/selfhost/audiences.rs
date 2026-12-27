//! `[workspaces.oidc_audiences]` (`SPEC-0387` behaviour 24): for whom the server signs tokens of its
//! workspaces, each by the name of the file its token gets.

use toml::Value;

use super::Section;

/// The key in `[workspaces]`.
pub(super) const KEY: &str = "oidc_audiences";
/// The most entries.
const MOST: usize = 8;

/// One entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Audience {
    /// The file below `oidc/` in the workspace.
    pub file: String,
    /// The token's `aud`.
    pub audience: String,
}

/// Takes the entries out of `[workspaces]`, in the order of their names. `origin` says whether the file
/// has `server.origin`, after which the issuer is named.
pub(super) fn parse(w: &mut Section, origin: bool) -> Vec<Audience> {
    let table = match w.take(KEY) {
        None => return Vec::new(),
        Some(Value::Table(t)) => t,
        Some(_) => {
            w.problem(KEY, "must be a section of <file name> = \"<audience>\"");
            return Vec::new();
        }
    };
    if !table.is_empty() && !origin {
        w.problem(KEY, "needs server.origin, which the issuer is named after");
    }
    if table.len() > MOST {
        w.problem(KEY, "has more than 8 entries");
    }
    let mut found = Vec::new();
    for (file, audience) in table {
        // The rule of a secret's file name, SPEC-0387 behaviour 22.
        let name = (1..=64).contains(&file.len())
            && file != "."
            && file != ".."
            && file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        if !name {
            w.problem(
                KEY,
                "a file name is 1 to 64 of A-Z, a-z, 0-9, '.', '_' and '-'",
            );
            continue;
        }
        match audience {
            Value::String(a)
                if (1..=255).contains(&a.len()) && a.bytes().all(|b| b.is_ascii_graphic()) =>
            {
                found.push(Audience { file, audience: a });
            }
            _ => w.problem(
                &format!("{KEY}.{file}"),
                "must be 1 to 255 visible ASCII characters without a blank",
            ),
        }
    }
    found
}
