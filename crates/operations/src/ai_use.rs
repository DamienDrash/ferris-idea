//! The ledger of the `capped` AI mode (SPEC-0386 behaviours 15, 68e): a request's estimate is
//! charged and written before it leaves, and settled with the actual use afterwards. So requests at
//! the same time see each other, and a server that died in between keeps the estimate as used.
//! `usage/ai/<year>-<month>.json` holds one month, by person.

use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    month::Month,
    org::{AiMode, Organisation},
    policy::{AiLedger, AiRefusal, AiRequest},
    running::{read, replace},
};

const MAX_BYTES: u64 = 16 << 20;
const VERSION: u32 = 1;

type People = BTreeMap<String, u64>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    month: String,
    /// Units by person.
    people: People,
}

/// Why a request does not leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoCall {
    /// The organisation's rules refuse it.
    Refused(AiRefusal),
    /// The use cannot be recorded; the reason is for the operator and names no person.
    Unwritten(String),
}

impl fmt::Display for NoCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why) => why.fmt(f),
            Self::Unwritten(_) => {
                f.write_str("ai_cap: this server cannot record the use of AI, so no request leaves")
            }
        }
    }
}

/// What was charged for one request until [`AiUse::settle`]; lost, the estimate stays charged.
#[derive(Debug)]
#[must_use = "the estimate stays charged until it is settled"]
pub struct Charge {
    person: String,
    month: Month,
    estimate: u64,
}

impl Charge {
    /// The units charged ahead.
    pub fn estimate(&self) -> u64 {
        self.estimate
    }
}

/// The AI use of an organisation, kept in a folder of its own.
#[derive(Debug)]
pub struct AiUse {
    dir: PathBuf,
    month: Option<Month>,
    people: People,
}

fn file_of(dir: &Path, month: Month) -> PathBuf {
    dir.join(format!("{month}.json"))
}

fn load(dir: &Path, month: Month) -> Result<People, String> {
    let wrong = |why: String| format!("usage/ai/{month}.json {why}");
    let Some(bytes) = read(&file_of(dir, month), MAX_BYTES).map_err(wrong)? else {
        return Ok(People::new());
    };
    // The parser's own message could repeat what the file holds; the place is enough.
    let file: File = serde_json::from_slice(&bytes).map_err(|e| {
        wrong(format!(
            "is damaged at line {}, column {}",
            e.line(),
            e.column()
        ))
    })?;
    if file.version != VERSION || file.month != month.to_string() {
        return Err(wrong("is of another version or month".into()));
    }
    Ok(file.people)
}

fn save(dir: &Path, month: Month, people: &People) -> Result<(), String> {
    let file = File {
        version: VERSION,
        month: month.to_string(),
        people: people.clone(),
    };
    let text = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
    replace(&file_of(dir, month), &text).map_err(|e| format!("usage/ai/{month}.json {e}"))
}

impl AiUse {
    /// The use as `dir` holds it, of the newest month written. A file that cannot be read is an
    /// error, never no use.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let failed = |e: std::io::Error| format!("the use of AI cannot be read: {}", e.kind());
        let mut month = None;
        for entry in fs::read_dir(dir).map_err(failed)? {
            let name = entry.map_err(failed)?.file_name();
            let named = name.to_str().and_then(|n| n.strip_suffix(".json"));
            month = month.max(named.and_then(Month::parse));
        }
        Ok(Self {
            dir: dir.to_owned(),
            people: month.map_or(Ok(People::new()), |m| load(dir, m))?,
            month,
        })
    }

    /// Charges the estimate of `req` when `org` allows the request, and answers only once that is
    /// on the disk. Outside `capped` nothing is charged.
    pub fn reserve(
        &mut self,
        org: &Organisation,
        req: &AiRequest<'_>,
    ) -> Result<Option<Charge>, NoCall> {
        let now = Month::of(req.at);
        // Only forwards: a clock set back never gives a used-up cap again.
        if self.month < Some(now) {
            (self.month, self.people) = (Some(now), People::new());
        }
        let mut used = AiLedger::default();
        for (person, units) in &self.people {
            used.record(person, *units, req.at);
        }
        used.check(org, req).map_err(NoCall::Refused)?;
        if !matches!(org.ai, AiMode::Capped { .. }) {
            return Ok(None);
        }
        let month = self.month.unwrap_or(now);
        let mut people = self.people.clone();
        add(&mut people, req.person, 0, req.estimate);
        save(&self.dir, month, &people).map_err(NoCall::Unwritten)?;
        self.people = people;
        Ok(Some(Charge {
            person: req.person.to_owned(),
            month,
            estimate: req.estimate,
        }))
    }

    /// Replaces the estimate of `charge` by the `actual` use, in the month it was charged. After an
    /// error the file still holds the estimate, and the next request is refused as long as the
    /// disk takes nothing.
    pub fn settle(&mut self, charge: Charge, actual: u64) -> Result<(), String> {
        if self.month == Some(charge.month) {
            add(&mut self.people, &charge.person, charge.estimate, actual);
            return save(&self.dir, charge.month, &self.people);
        }
        let mut people = load(&self.dir, charge.month)?;
        add(&mut people, &charge.person, charge.estimate, actual);
        save(&self.dir, charge.month, &people)
    }

    /// What `person` used in the newest month, the estimates of open requests included.
    pub fn used(&self, person: &str) -> u64 {
        self.people.get(person).copied().unwrap_or(0)
    }
}

fn add(people: &mut People, person: &str, less: u64, more: u64) {
    let units = people.entry(person.to_owned()).or_default();
    *units = units.saturating_sub(less).saturating_add(more);
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::{Barrier, Mutex};

    use super::*;
    use crate::org::{Budgets, OrgId, PublicUrls, SecretRef};

    /// 2026-12-23.
    const DEC: u64 = 1_798_000_000;
    const JAN: u64 = DEC + 12 * 86_400;

    fn org(ai: AiMode) -> Organisation {
        Organisation {
            id: OrgId::parse("acme").unwrap(),
            ai,
            ai_providers: vec!["anthropic".into()],
            public_urls: PublicUrls::Off,
            budgets: Budgets::default(),
        }
    }

    fn capped(per_month: u64, per_person: u64) -> Organisation {
        org(AiMode::Capped {
            key: SecretRef::parse("vault:acme").unwrap(),
            per_month,
            per_person,
        })
    }

    fn ask(person: &str, estimate: u64, at: u64) -> AiRequest<'_> {
        AiRequest {
            person,
            provider: "anthropic",
            estimate,
            at,
        }
    }

    /// SPEC-0386 AK-30 (behaviour 15): of requests at the same time only as many leave as the cap
    /// holds, by every estimate together.
    #[test]
    fn requests_at_the_same_time_do_not_pass_the_cap() {
        let dir = tempfile::tempdir().unwrap();
        let book = Mutex::new(AiUse::open(dir.path()).unwrap());
        let (org, all) = (capped(100, 100), Barrier::new(16));
        let left: Vec<Charge> = std::thread::scope(|s| {
            let one = || {
                all.wait();
                book.lock().unwrap().reserve(&org, &ask("ann", 30, DEC))
            };
            let threads: Vec<_> = (0..16).map(|_| s.spawn(one)).collect();
            let answers = threads.into_iter().map(|t| t.join().unwrap());
            answers.filter_map(|a| a.ok().flatten()).collect()
        });
        assert_eq!(left.len(), 3);
        // The organisation's cap holds across people too.
        let mut book = book.into_inner().unwrap();
        let why = book.reserve(&org, &ask("bob", 11, DEC)).unwrap_err();
        assert!(
            why.to_string()
                .starts_with("ai_cap: the organisation's cap has 10 units left")
        );
        // What was not used is free again, what was used beyond the estimate counts.
        let mut left = left.into_iter();
        book.settle(left.next().unwrap(), 5).unwrap();
        assert_eq!(book.used("ann"), 65);
        book.settle(left.next().unwrap(), 200).unwrap();
        assert_eq!(book.used("ann"), 235);
        assert!(book.reserve(&org, &ask("bob", 1, DEC)).is_err());
    }

    /// Behaviours 15, 68e: a server that dies in the middle of a request does not forget it.
    #[test]
    fn an_open_request_stays_charged_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let org = capped(100, 40);
        let open = AiUse::open(dir.path())
            .unwrap()
            .reserve(&org, &ask("ann", 30, DEC))
            .unwrap();
        assert_eq!(open.unwrap().estimate(), 30);
        let mut again = AiUse::open(dir.path()).unwrap();
        for at in [DEC, DEC - 40 * 86_400] {
            let why = again.reserve(&org, &ask("ann", 11, at)).unwrap_err();
            assert!(
                why.to_string()
                    .starts_with("ai_cap: the person's cap has 10")
            );
        }
        // A new month, and a charge of the old one settled in the old one.
        let old = again.reserve(&org, &ask("ann", 10, DEC)).unwrap().unwrap();
        assert!(again.reserve(&org, &ask("ann", 40, JAN)).unwrap().is_some());
        again.settle(old, 3).unwrap();
        assert_eq!(again.used("ann"), 40);
        let december = load(dir.path(), Month::of(DEC)).unwrap();
        assert_eq!(december["ann"], 33);
    }

    /// Behaviour 68e: without a record nothing leaves; the text to the person names no file.
    #[test]
    fn what_cannot_be_recorded_does_not_leave() {
        let dir = tempfile::tempdir().unwrap();
        let mut book = AiUse::open(dir.path()).unwrap();
        let gone = dir.path().join("gone");
        book.dir = gone.clone();
        let why = book.reserve(&capped(100, 100), &ask("ann", 1, DEC));
        let why = why.unwrap_err();
        assert!(matches!(why, NoCall::Unwritten(_)));
        assert!(!why.to_string().contains("json"), "{why}");
        assert_eq!(book.used("ann"), 0);
        assert!(AiUse::open(&gone).is_err());
        let file = file_of(dir.path(), Month::of(DEC));
        crate::running::replace(&file, b"{\"version\": 1").unwrap();
        assert!(AiUse::open(dir.path()).unwrap_err().contains("damaged"));
    }

    /// Behaviours 13, 16: the other modes write nothing, and `off` and foreign providers refuse.
    #[test]
    fn only_capped_keeps_a_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let mut book = AiUse::open(dir.path()).unwrap();
        let own = org(AiMode::OwnKey);
        assert!(
            book.reserve(&own, &ask("ann", u64::MAX, DEC))
                .unwrap()
                .is_none()
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        let off = book.reserve(&org(AiMode::Off), &ask("ann", 1, DEC));
        assert!(off.unwrap_err().to_string().starts_with("ai_off: "));
        let other = AiRequest {
            provider: "other",
            ..ask("ann", 1, DEC)
        };
        let other = book.reserve(&capped(100, 100), &other).unwrap_err();
        assert!(other.to_string().starts_with("ai_provider: "));
    }
}
