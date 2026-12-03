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
//! (`availability`). Nothing here blocks: every call returns at once and the system answers on
//! its own queue, so the window's thread may post.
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
use objc2::rc::autoreleasepool;
use objc2::runtime::Bool;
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
    /// Notifications due while the person is being asked, one per session.
    waiting: Vec<Notification>,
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
            state: Arc::new(Mutex::new(Shared {
                permission: Permission::Unknown,
                asked: false,
                asking: false,
                waiting: Vec::new(),
            })),
        };
        notifier.refresh();
        notifier
    }

    /// Asks the system for the current permission (no dialog); the answer arrives later.
    fn refresh(&self) {
        if self.bundle.is_err() {
            return;
        }
        let state = Arc::clone(&self.state);
        let reply = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: UserNotifications passes a valid settings object that lives at least for
            // the duration of the reply; it is only read here.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let mut shared = lock(&state);
            // The answer of a request in flight is newer than these settings.
            if !shared.asking {
                shared.permission = permission_for(status);
            }
        });
        autoreleasepool(|_| {
            UNUserNotificationCenter::currentNotificationCenter()
                .getNotificationSettingsWithCompletionHandler(&reply);
        });
    }

    /// Asks the person once (alert and sound); the notifications that wait are shown if allowed.
    fn request_authorization(&self) {
        let state = Arc::clone(&self.state);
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
}

impl Notifier for MacNotifier {
    fn post(&self, n: &Notification) {
        if self.bundle.is_err() {
            return;
        }
        {
            let mut shared = lock(&self.state);
            match shared.permission {
                Permission::Denied => return,
                Permission::Allowed => {}
                _ if shared.asking => {
                    shared.waiting.retain(|w| w.session != n.session);
                    shared.waiting.push(n.clone());
                    return;
                }
                // Asked in this run and the system could not tell: nothing reaches the person.
                _ if shared.asked => return,
                _ => {
                    shared.asked = true;
                    shared.asking = true;
                    shared.waiting.push(n.clone());
                    drop(shared);
                    self.request_authorization();
                    return;
                }
            }
        }
        add(&self.state, n);
    }

    fn withdraw(&self, session: &str) {
        if self.bundle.is_err() {
            return;
        }
        lock(&self.state).waiting.retain(|w| w.session != session);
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
        let bundle = NSBundle::mainBundle();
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
