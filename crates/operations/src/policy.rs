//! The organisation's AI switch, its caps and providers, public URLs and the audited changes of
//! these settings (SPEC-0386 behaviours 12–18).

use std::{collections::BTreeMap, fmt};

use crate::{
    month::Month,
    org::{AiMode, Organisation, PublicUrls},
};

/// One AI request before it leaves the server (behaviour 15).
#[derive(Clone, Copy, Debug)]
pub struct AiRequest<'a> {
    /// The person it is for.
    pub person: &'a str,
    /// The provider it goes to.
    pub provider: &'a str,
    /// Estimated units.
    pub estimate: u64,
    /// The time in Unix seconds.
    pub at: u64,
}

/// Why an AI request was refused; the text starts with its code (behaviours 13, 15, 16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiRefusal {
    /// AI is off for the organisation.
    Off {
        /// The organisation.
        org: String,
    },
    /// The provider is not on the organisation's list.
    Provider {
        /// The provider asked for.
        provider: String,
    },
    /// The estimate exceeds what is left of a cap.
    Cap {
        /// `true` for the person's cap, `false` for the organisation's.
        person: bool,
        /// Units left this month.
        left: u64,
        /// The month in which the caps start again.
        resets: Month,
    },
}

impl fmt::Display for AiRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off { org } => write!(f, "ai_off: AI is switched off for organisation {org}"),
            Self::Provider { provider } => {
                write!(
                    f,
                    "ai_provider: {provider} is not an allowed AI provider of this organisation"
                )
            }
            Self::Cap {
                person,
                left,
                resets,
            } => write!(
                f,
                "ai_cap: the {} cap has {left} units left this month; it starts again on {resets}-01 (UTC)",
                if *person {
                    "person's"
                } else {
                    "organisation's"
                }
            ),
        }
    }
}

/// AI use of the current month under a `capped` mode (behaviour 15).
#[derive(Clone, Debug, Default)]
pub struct AiLedger {
    month: Option<Month>,
    organisation: u64,
    people: BTreeMap<String, u64>,
}

impl AiLedger {
    fn roll(&mut self, at: u64) {
        let now = Month::of(at);
        if self.month != Some(now) {
            *self = Self {
                month: Some(now),
                ..Self::default()
            };
        }
    }

    /// Whether `req` may leave, before anything is sent (behaviours 13, 15, 16).
    pub fn check(&mut self, org: &Organisation, req: &AiRequest<'_>) -> Result<(), AiRefusal> {
        if org.ai == AiMode::Off {
            return Err(AiRefusal::Off {
                org: org.id.to_string(),
            });
        }
        if !org.ai_providers.iter().any(|p| p == req.provider) {
            return Err(AiRefusal::Provider {
                provider: req.provider.to_owned(),
            });
        }
        let AiMode::Capped {
            per_month,
            per_person,
            ..
        } = org.ai
        else {
            return Ok(());
        };
        self.roll(req.at);
        let resets = Month::of(req.at).next();
        let org_left = per_month.saturating_sub(self.organisation);
        let person_left =
            per_person.saturating_sub(self.people.get(req.person).copied().unwrap_or(0));
        if req.estimate > org_left {
            return Err(AiRefusal::Cap {
                person: false,
                left: org_left,
                resets,
            });
        }
        if req.estimate > person_left {
            return Err(AiRefusal::Cap {
                person: true,
                left: person_left,
                resets,
            });
        }
        Ok(())
    }

    /// Records the actual use of a request in full, even above its estimate (behaviour 15).
    pub fn record(&mut self, person: &str, actual: u64, at: u64) {
        self.roll(at);
        self.organisation = self.organisation.saturating_add(actual);
        let used = self.people.entry(person.to_owned()).or_default();
        *used = used.saturating_add(actual);
    }
}

/// Why making a URL public was refused (behaviour 18).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicUrlRefusal {
    /// The organisation allows no public URLs.
    Off,
    /// The account that asked is not verified.
    Unverified,
}

impl fmt::Display for PublicUrlRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Off => "public_url: this organisation allows no public URLs",
            Self::Unverified => {
                "public_url: only accounts the operator verified may make a URL public"
            }
        })
    }
}

/// Whether an account may make a preview or port public (behaviour 18).
pub fn may_publish(org: &Organisation, account_verified: bool) -> Result<(), PublicUrlRefusal> {
    match org.public_urls {
        PublicUrls::Off => Err(PublicUrlRefusal::Off),
        PublicUrls::Verified if !account_verified => Err(PublicUrlRefusal::Unverified),
        PublicUrls::Verified => Ok(()),
    }
}

/// An administrator of the organisation, as the identity layer (M18.6) established it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admin(pub String);

/// The audit event of a policy change (behaviour 17): no secret, only references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyEvent {
    /// Unix seconds.
    pub at: u64,
    /// Who changed it.
    pub admin: String,
    /// The setting's key.
    pub setting: &'static str,
    /// The value before.
    pub old: String,
    /// The value after.
    pub new: String,
}

/// A change an administrator makes (behaviour 17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolicyChange {
    /// The AI mode.
    Ai(AiMode),
    /// The allowed providers.
    Providers(Vec<String>),
    /// Public URLs.
    PublicUrls(PublicUrls),
}

fn describe(mode: &AiMode) -> String {
    match mode {
        AiMode::Capped {
            key,
            per_month,
            per_person,
        } => {
            format!("capped ({key}, {per_month} a month, {per_person} per person)")
        }
        other => other.name().into(),
    }
}

/// Applies a change and returns its audit event; it holds from the next request on.
pub fn change(org: &mut Organisation, by: &Admin, change: PolicyChange, at: u64) -> PolicyEvent {
    let (setting, old, new) = match change {
        PolicyChange::Ai(mode) => (
            "ai",
            describe(&std::mem::replace(&mut org.ai, mode)),
            describe(&org.ai),
        ),
        PolicyChange::Providers(p) => (
            "ai_providers",
            format!("{:?}", std::mem::replace(&mut org.ai_providers, p)),
            format!("{:?}", org.ai_providers),
        ),
        PolicyChange::PublicUrls(p) => (
            "public_urls",
            format!("{:?}", std::mem::replace(&mut org.public_urls, p)),
            format!("{:?}", org.public_urls),
        ),
    };
    PolicyEvent {
        at,
        admin: by.0.clone(),
        setting,
        old,
        new,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::org::{Budgets, OrgId, SecretRef};

    const DEC: u64 = 1_798_000_000;

    fn org(ai: AiMode) -> Organisation {
        Organisation {
            id: OrgId::parse("acme").expect("id"),
            ai,
            ai_providers: vec!["anthropic".into()],
            public_urls: PublicUrls::Off,
            budgets: Budgets::default(),
        }
    }

    fn req(person: &str, estimate: u64) -> AiRequest<'_> {
        AiRequest {
            person,
            provider: "anthropic",
            estimate,
            at: DEC,
        }
    }

    /// SPEC-0386 AK-4.
    #[test]
    fn ai_off_providers_and_caps_hold_before_anything_leaves() {
        let mut ledger = AiLedger::default();
        let off = org(AiMode::Off);
        let e = ledger.check(&off, &req("ann", 1)).expect_err("off");
        assert!(
            e.to_string()
                .starts_with("ai_off: AI is switched off for organisation acme"),
            "{e}"
        );

        let own = org(AiMode::OwnKey);
        ledger
            .check(&own, &req("ann", 1_000_000))
            .expect("own key has no cap");
        let other = AiRequest {
            provider: "elsewhere",
            ..req("ann", 1)
        };
        assert!(
            ledger
                .check(&own, &other)
                .expect_err("provider")
                .to_string()
                .starts_with("ai_provider:")
        );

        let key = SecretRef::Vault("ai/key".into());
        let capped = org(AiMode::Capped {
            key,
            per_month: 100,
            per_person: 40,
        });
        ledger
            .check(&capped, &req("ann", 40))
            .expect("within both caps");
        let e = ledger
            .check(&capped, &req("ann", 41))
            .expect_err("person's cap");
        assert!(
            e.to_string()
                .starts_with("ai_cap: the person's cap has 40 units left"),
            "{e}"
        );
        assert!(e.to_string().contains("2027-01-01"), "{e}");
        ledger.record("ann", 55, DEC); // above the estimate: recorded in full
        assert_eq!(
            ledger.check(&capped, &req("ann", 1)),
            Err(AiRefusal::Cap {
                person: true,
                left: 0,
                resets: Month::of(DEC).next()
            })
        );
        ledger.record("bob", 40, DEC);
        let e = ledger
            .check(&capped, &req("cid", 10))
            .expect_err("organisation's cap");
        assert!(
            e.to_string()
                .starts_with("ai_cap: the organisation's cap has 5 units left"),
            "{e}"
        );
        let january = AiRequest {
            at: DEC + 31 * 86_400,
            ..req("ann", 40)
        };
        ledger
            .check(&capped, &january)
            .expect("a new month starts at zero");
    }

    /// SPEC-0386 AK-4: a change is an audit event that names references, never secrets.
    #[test]
    fn a_policy_change_is_an_audit_event() {
        let mut o = org(AiMode::OwnKey);
        let mode = AiMode::Capped {
            key: SecretRef::Vault("ai/key".into()),
            per_month: 10,
            per_person: 5,
        };
        let ev = change(
            &mut o,
            &Admin("ann".into()),
            PolicyChange::Ai(mode.clone()),
            DEC,
        );
        assert_eq!(o.ai, mode);
        assert_eq!(
            (ev.setting, ev.old.as_str(), ev.admin.as_str()),
            ("ai", "own_key", "ann")
        );
        assert_eq!(ev.new, "capped (vault:ai/key, 10 a month, 5 per person)");
        let ev = change(
            &mut o,
            &Admin("ann".into()),
            PolicyChange::Ai(AiMode::Off),
            DEC,
        );
        assert_eq!(ev.new, "off");
        assert!(
            AiLedger::default().check(&o, &req("ann", 1)).is_err(),
            "off holds from the next request"
        );
    }

    /// SPEC-0386 AK-5.
    #[test]
    fn public_urls_only_for_verified_accounts() {
        let mut o = org(AiMode::Off);
        assert_eq!(may_publish(&o, true), Err(PublicUrlRefusal::Off));
        o.public_urls = PublicUrls::Verified;
        assert_eq!(may_publish(&o, false), Err(PublicUrlRefusal::Unverified));
        assert_eq!(may_publish(&o, true), Ok(()));
        assert!(
            PublicUrlRefusal::Unverified
                .to_string()
                .starts_with("public_url:")
        );
    }
}
