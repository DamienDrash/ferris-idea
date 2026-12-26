//! From what a workspace is made (`SPEC-0386` behaviour 53): the image, the features, each lifecycle
//! command and the other settings of a plan, to tell a start from the project's last one.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use ferris_idea_containers::devcontainer::{Plan, Source, Step};
use ferris_idea_core::beneath::Entry;
use ferris_idea_operations::last_start::{Change, Parts, UNREAD, fingerprint};

/// The largest Dockerfile compared; a larger one always counts as changed.
const MAX_DOCKERFILE: u64 = 1 << 20;

/// The parts of `plan`, each by the name its property has.
pub(super) fn of(plan: &Plan) -> Parts {
    let mut parts = Parts::new();
    let image = match &plan.source {
        Some(Source::Image(image)) => image.clone(),
        Some(Source::Build {
            dockerfile,
            args,
            target,
            context,
        }) => read(&plan.project, dockerfile).map_or(UNREAD.into(), |text| {
            fingerprint(&(text, dockerfile, context, args, target))
        }),
        None => UNREAD.into(),
    };
    parts.insert("image".into(), image);
    if !plan.features.is_empty() {
        parts.insert("features".into(), fingerprint(&plan.features));
    }
    let mut stages: BTreeMap<&str, Vec<&Step>> = BTreeMap::new();
    for step in &plan.steps {
        stages.entry(step.stage).or_default().push(step);
    }
    for (stage, steps) in stages {
        parts.insert(stage.into(), fingerprint(&steps));
    }
    let rest = Plan {
        source: None,
        steps: Vec::new(),
        features: Vec::new(),
        ..plan.clone()
    };
    parts.insert("settings".into(), fingerprint(&rest));
    parts
}

/// The Dockerfile's text; none that lies behind a link, is no regular file or is too large.
fn read(project: &Path, file: &Path) -> Option<Vec<u8>> {
    let place = file.strip_prefix(project).ok()?;
    let mut from = Entry::inside(project, place, false).ok()?.open().ok()?;
    let mut text = Vec::new();
    let limit = MAX_DOCKERFILE + 1;
    from.by_ref().take(limit).read_to_end(&mut text).ok()?;
    ((text.len() as u64) < limit).then_some(text)
}

/// What the record of a request says about them: names of parts, no text of the project.
pub(super) fn told(changes: &[Change]) -> String {
    if changes.is_empty() {
        return "asked, the same as the last start".into();
    }
    let all = changes.iter().map(|c| format!("{} {}", c.what, c.change));
    let all: Vec<_> = all.collect();
    format!("asked, against the last start: {}", all.join(", "))
}
