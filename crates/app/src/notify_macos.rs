//! The macOS adapter of the system notifications of the AI Chat window (`SPEC-0363` behaviour 20,
//! the owner's decision Q2): UserNotifications' `UNUserNotificationCenter`, one notification per
//! session under the identifier [`ID_PREFIX`]`<session>` (a new need replaces it, an answer removes
//! it), no category and so no action buttons. Installed as the process-wide notifier at start-up
//! ([`install`]); the port and its rules are in `ferris_idea_core::ai_notify`, which also masks the
//! words before they reach here.
//!
//! macOS asks the person once whether Ferris IDEA may notify (alert and sound, no badge): when the
//! first notification is due, never at start-up, so headless runs (`mcp`, tests) never ask. Only
//! the person answers that dialog. Until then and after a refusal the setting shows the reason
//! (`availability`). After an answer Ferris IDEA never asks with the dialog again; instead the
//! permission is read again (no dialog) whenever a notification is due while it is not allowed,
//! so a person who turns notifications on in System Settings later gets the next one without a
//! restart. The notification waits for that answer (one per session) and is shown if allowed,
//! dropped if not. Nothing here blocks: every call returns at once and the system answers on its
//! own queue, so the window's thread may post.
//!
//! `UNUserNotificationCenter` raises an Objective-C exception (which aborts) in a process without
//! an app bundle, e.g. `cargo run` or a test binary; such a run reports itself unavailable and
//! never touches the centre.
//!
//! `unsafe` here was allowed by the Project Owner for this one file (ADR-0036 D3, decision of
//! 2026-12-02); every block states why it holds.

#![deny(clippy::undocumented_unsafe_blocks, unsafe_op_in_unsafe_fn)]

use std::ptr::NonNull;
use std::sync::{Arc, Mutex, MutexGuard};

use block2::RcBlock;
use ferris_idea_core::ai_notify::{Availability, Notification, Notifier, install_system};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::Bool;
use objc2::{ClassType, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNErrorCode, UNMutableNotificationContent,
    UNNotificationRequest, UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
};

/// The identifier of a session's notification is this followed by the session's id.
const ID_PREFIX: &str = "dev.ferrisidea.ai-session.";
/// All of them form one group in Notification Centre.
const THREAD: &str = "dev.ferrisidea.ai-sessions";
/// UserNotifications' error domain (read as text: the framework's constant is an extern static).
const UN_ERROR_DOMAIN: &str = "UNErrorDomain";

const NO_BUNDLE: &str = "System notifications need Ferris IDEA started as the app (Ferris \
                         IDEA.app); this run has no app bundle.";
const NOT_ASKED: &str = "macOS asks once whether Ferris IDEA may notify you, when the first \
                         notification is due.";
const DENIED: &str = "Notifications for Ferris IDEA are turned off in System Settings › \
                      Notifications.";

/// Installs the macOS notifier as the process-wide notifier (once, at start-up). Asks nothing.
pub fn install() {
    install_system(Arc::new(MacNotifier::new()));
}

/// What is known of the person's permission.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Permission {
    /// The system has not answered yet.
    Unknown,
    /// The person has not been asked.
    NotDetermined,
    /// Notifications are shown.
    Allowed,
    /// The person turned them off (in the dialog or in System Settings).
    Denied,
    /// The system could not tell; the reason in words.
    Failed(String),
}

/// The state the system's replies update, on its own queue.
#[derive(Debug)]
struct Shared {
    permission: Permission,
    /// Authorization was requested in this run (macOS shows its dialog once per app at most).
    asked: bool,
    /// A request is waiting for its answer.
    asking: bool,
    /// A re-read of the settings, for notifications due while not allowed, is waiting for its
    /// answer. Never at the same time as `asking`.
    checking: bool,
    /// Notifications due while the person is being asked or the settings are re-read, one per
    /// session.
    waiting: Vec<Notification>,
}

impl Shared {
    fn new() -> Self {
        Shared {
            permission: Permission::Unknown,
            asked: false,
            asking: false,
            checking: false,
            waiting: Vec::new(),
        }
    }

    /// Keeps `n` as the waiting notification of its session.
    fn keep(&mut self, n: &Notification) {
        self.forget(&n.session);
        self.waiting.push(n.clone());
    }

    /// Drops the waiting notification of `session`, if any.
    fn forget(&mut self, session: &str) {
        self.waiting.retain(|w| w.session != session);
    }
}

/// What `post` does with a due notification.
#[derive(Debug, PartialEq, Eq)]
enum PostStep {
    /// Show it now.
    Add,
    /// It waits for the answer already asked for.
    Wait,
    /// It waits; ask the person (the first time only).
    Ask,
    /// It waits; read the settings again (no dialog).
    Recheck,
}

/// Decides what happens to `n` and records it in `shared`.
fn post_step(shared: &mut Shared, n: &Notification) -> PostStep {
    if shared.permission == Permission::Allowed {
        return PostStep::Add;
    }
    shared.keep(n);
    if shared.asking || shared.checking {
        return PostStep::Wait;
    }
    // macOS answered (a refusal, or it could not tell) or was asked in this run already: the
    // person may have changed System Settings since, which only the settings tell. Never the
    // dialog again.
    let answered = matches!(
        shared.permission,
        Permission::Denied | Permission::Failed(_)
    );
    if answered || shared.asked {
        shared.checking = true;
        PostStep::Recheck
    } else {
        shared.asked = true;
        shared.asking = true;
        PostStep::Ask
    }
}

/// What the re-read settings mean for the notifications that wait.
#[derive(Debug, PartialEq, Eq)]
enum Settled {
    /// Allowed now: show these.
    Add(Vec<Notification>),
    /// macOS has never been asked: ask the person; they keep waiting for that answer.
    Ask,
    /// Still not allowed: they were dropped.
    Drop,
}

/// Records the permission a re-read found and decides on the notifications that wait.
fn settle_check(shared: &mut Shared, permission: Permission) -> Settled {
    shared.checking = false;
    shared.permission = permission;
    match shared.permission {
        Permission::Allowed => Settled::Add(std::mem::take(&mut shared.waiting)),
        Permission::NotDetermined if !shared.asked => {
            shared.asked = true;
            shared.asking = true;
            Settled::Ask
        }
        _ => {
            shared.waiting.clear();
            Settled::Drop
        }
    }
}

type State = Arc<Mutex<Shared>>;

fn lock(state: &State) -> MutexGuard<'_, Shared> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The system's replies run on its queue and capture only this state, which may move there.
const _: () = {
    const fn send_and_sync<T: Send + Sync>() {}
    send_and_sync::<State>();
};

/// Notifications through `UNUserNotificationCenter`.
struct MacNotifier {
    /// `Err` with the reason when the process has no app bundle.
    bundle: Result<(), String>,
    state: State,
}

impl MacNotifier {
    fn new() -> Self {
        let notifier = MacNotifier {
            bundle: app_bundle(),
            state: Arc::new(Mutex::new(Shared::new())),
        };
        notifier.refresh();
        notifier
    }

    /// Asks the system for the current permission (no dialog); the answer arrives later.
    fn refresh(&self) {
        if self.bundle.is_err() {
            return;
        }
        read_settings(&self.state, |state, permission| {
            let mut shared = lock(state);
            // The answer of a request in flight is newer than these settings.
            if !shared.asking {
                shared.permission = permission;
            }
        });
    }
}

/// Reads the current permission (no dialog) and hands it to `then` on the system's queue.
fn read_settings(state: &State, then: fn(&State, Permission)) {
    let state = Arc::clone(state);
    let reply = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: UserNotifications passes a valid settings object that lives at least for the
        // duration of the reply; it is only read here.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        then(&state, permission_for(status));
    });
    autoreleasepool(|_| {
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&reply);
    });
}

/// Reads the permission again for the notifications that wait: shows them if allowed now, drops
/// them if not.
fn recheck(state: &State) {
    read_settings(state, |state, permission| {
        let settled = settle_check(&mut lock(state), permission);
        match settled {
            Settled::Add(waiting) => {
                for n in &waiting {
                    add(state, n);
                }
            }
            Settled::Ask => request_authorization(state),
            Settled::Drop => {}
        }
    });
}

/// Asks the person once (alert and sound); the notifications that wait are shown if allowed.
fn request_authorization(state: &State) {
    let state = Arc::clone(state);
    let reply = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        let permission = if granted.as_bool() {
            Permission::Allowed
        } else if error.is_null() {
            Permission::Denied
        } else {
            // SAFETY: on failure UserNotifications passes a valid NSError that lives at least
            // for the duration of the reply; it is only read here.
            let error = unsafe { &*error };
            permission_for_error(
                &error.domain().to_string(),
                error.code(),
                &error.localizedDescription().to_string(),
            )
        };
        let waiting = {
            let mut shared = lock(&state);
            shared.asking = false;
            shared.permission = permission.clone();
            std::mem::take(&mut shared.waiting)
        };
        if permission == Permission::Allowed {
            for n in &waiting {
                add(&state, n);
            }
        }
    });
    autoreleasepool(|_| {
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &reply,
            );
    });
}

impl Notifier for MacNotifier {
    fn post(&self, n: &Notification) {
        if self.bundle.is_err() {
            return;
        }
        let step = post_step(&mut lock(&self.state), n);
        match step {
            PostStep::Add => add(&self.state, n),
            PostStep::Wait => {}
            PostStep::Ask => request_authorization(&self.state),
            PostStep::Recheck => recheck(&self.state),
        }
    }

    fn withdraw(&self, session: &str) {
        if self.bundle.is_err() {
            return;
        }
        lock(&self.state).forget(session);
        autoreleasepool(|_| {
            let ids = NSArray::from_retained_slice(&[NSString::from_str(&identifier(session))]);
            let center = UNUserNotificationCenter::currentNotificationCenter();
            center.removePendingNotificationRequestsWithIdentifiers(&ids);
            center.removeDeliveredNotificationsWithIdentifiers(&ids);
        });
    }

    fn availability(&self) -> Availability {
        if let Err(reason) = &self.bundle {
            return Availability::Unavailable(reason.clone());
        }
        // The fresh answer is for the next look: the person may change System Settings any time.
        self.refresh();
        availability_for(&lock(&self.state).permission)
    }
}

/// Shows `n`: replaces the notification of its session, if one is shown.
fn add(state: &State, n: &Notification) {
    let state = Arc::clone(state);
    let reply = RcBlock::new(move |error: *mut NSError| {
        if error.is_null() {
            return;
        }
        // SAFETY: as in `request_authorization`: a valid NSError for the duration of the reply,
        // only read.
        let error = unsafe { &*error };
        // The person turned notifications off since: the setting says so from now on. Other
        // failures concern this one notification only.
        let permission = permission_for_error(
            &error.domain().to_string(),
            error.code(),
            &error.localizedDescription().to_string(),
        );
        if permission == Permission::Denied {
            lock(&state).permission = Permission::Denied;
        }
    });
    autoreleasepool(|_| {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&n.title));
        content.setBody(&NSString::from_str(&n.body));
        content.setThreadIdentifier(&NSString::from_str(THREAD));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        // No category identifier: the notification has no action buttons (behaviour 20).
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&identifier(&n.session)),
            &content,
            None,
        );
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&reply));
    });
}

fn identifier(session: &str) -> String {
    format!("{ID_PREFIX}{session}")
}

/// `Ok` when the process runs from an app bundle with an identifier, as UserNotifications needs.
fn app_bundle() -> Result<(), String> {
    autoreleasepool(|_| {
        // `NSBundle::mainBundle()` panics on nil, and macOS answers nil in the agent's sandbox,
        // where the program may not read the folder it lies in (hand test 2026-12-23: every Claude
        // Agent ended with exit code 101 before its first message).
        // SAFETY: `+[NSBundle mainBundle]` takes nothing and returns an autoreleased object or nil,
        // which `Option<Retained<_>>` stands for.
        let bundle: Option<Retained<NSBundle>> =
            unsafe { msg_send![NSBundle::class(), mainBundle] };
        let Some(bundle) = bundle else {
            return Err(NO_BUNDLE.to_owned());
        };
        let identified = bundle
            .bundleIdentifier()
            .is_some_and(|id| !id.to_string().trim().is_empty());
        let app = bundle.bundlePath().to_string().ends_with(".app");
        if identified && app {
            Ok(())
        } else {
            Err(NO_BUNDLE.to_owned())
        }
    })
}

/// The permission for a status of the notification settings. Only the statuses that show
/// notifications allow; an unknown one never does.
fn permission_for(status: UNAuthorizationStatus) -> Permission {
    match status {
        UNAuthorizationStatus::Authorized
        | UNAuthorizationStatus::Provisional
        | UNAuthorizationStatus::Ephemeral => Permission::Allowed,
        UNAuthorizationStatus::Denied => Permission::Denied,
        UNAuthorizationStatus::NotDetermined => Permission::NotDetermined,
        UNAuthorizationStatus(other) => Permission::Failed(format!(
            "macOS reported an unknown notification permission ({other})."
        )),
    }
}

/// The permission after a failed request or post.
fn permission_for_error(domain: &str, code: isize, description: &str) -> Permission {
    if domain == UN_ERROR_DOMAIN && code == UNErrorCode::NotificationsNotAllowed.0 {
        return Permission::Denied;
    }
    let description = description.trim();
    Permission::Failed(if description.is_empty() {
        format!("macOS could not show notifications ({domain} {code}).")
    } else {
        format!("{description} ({domain} {code})")
    })
}

/// What the setting shows for `permission`.
fn availability_for(permission: &Permission) -> Availability {
    match permission {
        Permission::Allowed => Availability::Available,
        Permission::Unknown | Permission::NotDetermined => {
            Availability::NotAskedYet(NOT_ASKED.to_owned())
        }
        Permission::Denied => Availability::Unavailable(DENIED.to_owned()),
        Permission::Failed(reason) => Availability::Unavailable(reason.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_showing_statuses_allow() {
        for status in -3..=10 {
            let allowed = permission_for(UNAuthorizationStatus(status)) == Permission::Allowed;
            assert_eq!(allowed, (2..=4).contains(&status), "{status}");
        }
        assert_eq!(
            permission_for(UNAuthorizationStatus::Denied),
            Permission::Denied
        );
        assert_eq!(
            permission_for(UNAuthorizationStatus::NotDetermined),
            Permission::NotDetermined
        );
        assert_eq!(
            availability_for(&permission_for(UNAuthorizationStatus(9))),
            Availability::Unavailable(
                "macOS reported an unknown notification permission (9).".into()
            )
        );
    }

    #[test]
    fn errors_and_states_say_why() {
        assert_eq!(
            permission_for_error("UNErrorDomain", 1, "Notifications are not allowed"),
            Permission::Denied
        );
        assert_eq!(
            permission_for_error("UNErrorDomain", 1401, " "),
            Permission::Failed("macOS could not show notifications (UNErrorDomain 1401).".into())
        );
        assert_eq!(
            permission_for_error("NSCocoaErrorDomain", 1, "Busy."),
            Permission::Failed("Busy. (NSCocoaErrorDomain 1)".into())
        );
        assert_eq!(
            availability_for(&Permission::Allowed),
            Availability::Available
        );
        assert_eq!(
            availability_for(&Permission::Unknown),
            Availability::NotAskedYet(NOT_ASKED.into())
        );
        assert_eq!(
            availability_for(&Permission::NotDetermined),
            Availability::NotAskedYet(NOT_ASKED.into())
        );
        assert_eq!(
            availability_for(&Permission::Denied),
            Availability::Unavailable(DENIED.into())
        );
        assert_eq!(identifier("codex-1"), "dev.ferrisidea.ai-session.codex-1");
    }

    fn note(session: &str, body: &str) -> Notification {
        Notification {
            session: session.into(),
            title: format!("Codex · {session}"),
            body: body.into(),
        }
    }

    fn with(permission: Permission) -> Shared {
        Shared {
            permission,
            ..Shared::new()
        }
    }

    /// The first due notification asks once; while the answer is out, later ones wait (one per
    /// session); once allowed, they are shown at once.
    #[test]
    fn the_first_notification_asks_once() {
        let mut shared = Shared::new();
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Ask);
        assert!(shared.asked && shared.asking && !shared.checking);
        assert_eq!(post_step(&mut shared, &note("a", "2")), PostStep::Wait);
        assert_eq!(shared.waiting, vec![note("a", "2")]);
        shared.asking = false;
        shared.permission = Permission::Allowed;
        shared.waiting.clear();
        assert_eq!(post_step(&mut shared, &note("b", "3")), PostStep::Add);
        assert!(shared.waiting.is_empty());
    }

    /// Hand test 221: notifications turned off, then on in System Settings while the window
    /// runs. The next due notification reads the settings again (no dialog) and is shown.
    #[test]
    fn a_refusal_is_read_again_when_a_notification_is_due() {
        let mut shared = with(Permission::Denied);
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Recheck);
        assert!(shared.checking && !shared.asking && !shared.asked);
        // Due while the settings are read: they wait, one per session.
        assert_eq!(post_step(&mut shared, &note("a", "2")), PostStep::Wait);
        assert_eq!(post_step(&mut shared, &note("b", "3")), PostStep::Wait);
        assert_eq!(
            settle_check(&mut shared, Permission::Allowed),
            Settled::Add(vec![note("a", "2"), note("b", "3")])
        );
        assert!(!shared.checking && shared.waiting.is_empty());
        assert_eq!(post_step(&mut shared, &note("c", "4")), PostStep::Add);
    }

    /// Still turned off: the waiting ones are dropped, and the next due one reads again.
    #[test]
    fn a_kept_refusal_drops_and_reads_again_next_time() {
        let mut shared = with(Permission::Denied);
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Recheck);
        assert_eq!(settle_check(&mut shared, Permission::Denied), Settled::Drop);
        assert!(!shared.checking && shared.waiting.is_empty());
        assert_eq!(post_step(&mut shared, &note("a", "2")), PostStep::Recheck);
        // A failure to tell drops too and never asks.
        let failed = Permission::Failed("macOS could not show notifications.".into());
        assert_eq!(settle_check(&mut shared, failed.clone()), Settled::Drop);
        assert_eq!(shared.permission, failed);
        assert_eq!(post_step(&mut shared, &note("a", "3")), PostStep::Recheck);
        assert!(!shared.asked && !shared.asking);
    }

    /// macOS shows its dialog at most once: once asked in this run, a due notification only reads
    /// the settings, even when they still say "not asked".
    #[test]
    fn after_asking_the_dialog_never_comes_again() {
        let mut shared = Shared::new();
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Ask);
        // The answer could not tell; the settings still say not determined.
        shared.asking = false;
        shared.waiting.clear();
        shared.permission = Permission::NotDetermined;
        assert_eq!(post_step(&mut shared, &note("a", "2")), PostStep::Recheck);
        assert_eq!(
            settle_check(&mut shared, Permission::NotDetermined),
            Settled::Drop
        );
        assert!(!shared.asking && shared.waiting.is_empty());
    }

    /// A failure seen before anybody was asked reads the settings first; if they say never asked,
    /// the person is asked, and the notification waits for that answer.
    #[test]
    fn a_failure_before_asking_reads_then_asks() {
        let mut shared = with(Permission::Failed("Busy.".into()));
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Recheck);
        assert_eq!(
            settle_check(&mut shared, Permission::NotDetermined),
            Settled::Ask
        );
        assert!(shared.asked && shared.asking && !shared.checking);
        assert_eq!(shared.waiting, vec![note("a", "1")]);
    }

    /// An answered session's waiting notification goes, also while the settings are read.
    #[test]
    fn a_withdrawn_notification_no_longer_waits() {
        let mut shared = with(Permission::Denied);
        assert_eq!(post_step(&mut shared, &note("a", "1")), PostStep::Recheck);
        assert_eq!(post_step(&mut shared, &note("b", "2")), PostStep::Wait);
        shared.forget("a");
        assert_eq!(
            settle_check(&mut shared, Permission::Allowed),
            Settled::Add(vec![note("b", "2")])
        );
    }

    /// A test binary has no app bundle: the notifier says so and never touches the centre (which
    /// would abort the process), whatever it is asked.
    #[test]
    fn without_an_app_bundle_it_is_unavailable_and_quiet() {
        let notifier = MacNotifier::new();
        assert_eq!(
            notifier.availability(),
            Availability::Unavailable(NO_BUNDLE.into())
        );
        notifier.post(&Notification {
            session: "codex-1".into(),
            title: "Codex · fix the parser".into(),
            body: "Codex asks you a question".into(),
        });
        notifier.withdraw("codex-1");
        let shared = lock(&notifier.state);
        assert!(!shared.asked && shared.waiting.is_empty());
    }

    /// Hand check of the real notification (never in automated runs):
    /// `cargo test -p ferris-idea notify_macos -- --ignored --nocapture`. The test copies itself
    /// into `FerrisNotifyCheck.app` next to the test binary (bundle identifier
    /// `dev.ferrisidea.notify-check`, separate from the app's) and starts it with `open`. The
    /// first run shows macOS's permission dialog, which only the person answers: Allow shows
    /// "Codex · hand check" with "Codex asks you a question" and no buttons for 15 s, then it is
    /// withdrawn; Don't Allow prints the reason. The entry stays in System Settings ›
    /// Notifications until removed there.
    #[test]
    #[ignore = "asks macOS for permission and shows a notification"]
    fn hand_check_posts_and_withdraws() {
        use std::time::{Duration, Instant};
        if app_bundle().is_err() {
            let exe = std::env::current_exe().expect("the test binary");
            let dir = exe.parent().expect("its folder");
            let app = dir.join("FerrisNotifyCheck.app");
            let _ = std::fs::remove_dir_all(&app);
            let macos = app.join("Contents/MacOS");
            std::fs::create_dir_all(&macos).expect("the bundle");
            std::fs::copy(&exe, macos.join("check")).expect("the executable");
            std::fs::write(
                app.join("Contents/Info.plist"),
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>dev.ferrisidea.notify-check</string>\
                 <key>CFBundleName</key><string>Ferris Notify Check</string>\
                 <key>CFBundleExecutable</key><string>check</string>\
                 <key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n",
            )
            .expect("Info.plist");
            let out = dir.join("FerrisNotifyCheck.log");
            let status = std::process::Command::new("open")
                .args(["-W", "-n", "--stdout"])
                .arg(&out)
                .arg("--stderr")
                .arg(&out)
                .arg(&app)
                .args([
                    "--args",
                    "notify_macos::tests::hand_check_posts_and_withdraws",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                ])
                .status()
                .expect("open");
            println!("{}", std::fs::read_to_string(&out).unwrap_or_default());
            let _ = std::fs::remove_dir_all(&app);
            let _ = std::fs::remove_file(&out);
            assert!(status.success());
            return;
        }
        let notifier = MacNotifier::new();
        std::thread::sleep(Duration::from_secs(1));
        println!("before: {:?}", notifier.availability());
        notifier.post(&Notification {
            session: "hand-check".into(),
            title: "Codex · hand check".into(),
            body: "Codex asks you a question".into(),
        });
        let start = Instant::now();
        while lock(&notifier.state).asking && start.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("after asking: {:?}", notifier.availability());
        std::thread::sleep(Duration::from_secs(15));
        notifier.withdraw("hand-check");
        std::thread::sleep(Duration::from_secs(1));
        println!("withdrawn");
    }
}
