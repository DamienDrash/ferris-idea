//! `SPEC-0368` v2.10 AK-35 to AK-37 as a person meets them: the window, the agent host, the real
//! `ferris-idea claude-acp` in its sandbox and an agent worktree, and a stand-in Claude Code that
//! follows Claude Code's rules (it edits only with an edit tool, asks in Asks before changes unless
//! a configuration is loaded, and never asks in Edits without asking). No network, no credentials;
//! the home folder is a temporary one, so nothing of the person's is read or written.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_core::agent_host::{AgentHost, AgentState, claude_adapter::TOKEN_REQUIRED};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::claude_token::{self, ClaudeTokenSource, Secret, TokenEntry};
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{
    Entity, KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext, point, px,
};

const CLAUDE: &str = r#"#!/bin/sh
case "$1" in
  --version) echo '2.1.334 (Claude Code)'; exit 0;;
  auth) echo '{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","planTier":"pro"}'; exit 0;;
esac
mode=manual; tools=; config=; restricted=no; n=0
while [ $# -gt 0 ]; do
  case "$1" in
    --permission-mode) mode=$2; shift;;
    --tools) tools=$2; shift;;
    --mcp-config) config=$2; shift;;
    --restricted) restricted=yes;;
  esac
  shift
done
part() { sed "s/.*$1\([^\"]*\)\".*/\1/" "$config"; }
bridge() {
  FERRIS_IDEA_BRIDGE_TOKEN=$(part '"FERRIS_IDEA_BRIDGE_TOKEN":"') \
    "$(part '"command":"')" claude-acp --pipe "$(part '"--pipe","')"
}
say() { printf '{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"%s"}}}\n' "$1"; }
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
  case "$line" in
    *'"subtype":"set_permission_mode"'*) mode=$(printf '%s' "$line" | sed 's/.*"mode":"\([^"]*\)".*/\1/');;
  esac
  case "$line" in
    *'"type":"control_request"'*)
      echo '{"type":"control_response","response":{"subtype":"success","request_id":"'"$id"'","response":{}}}'; continue;;
  esac
  listed=$(printf '%s' "$tools" | sed 's/,/","/g')
  shown=$(printf '%s' "$mode" | sed 's/manual/default/')
  echo '{"type":"system","subtype":"init","session_id":"s","tools":["'"$listed"'"],"mcp_servers":[{"name":"ferris-idea","status":"connected"}],"permissionMode":"'"$shown"'","apiKeySource":"none","claude_code_version":"2.1.334"}'
  case "$line,$tools," in
    *'use the bridge'*)
      said=$({ echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"claude-code","version":"0"}}}'
        echo '{"jsonrpc":"2.0","method":"notifications/initialized"}'
        echo '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"rename_file","arguments":{"path":"util.cpp","new_name":"other.cpp"}}}'
        echo '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"agent_permissions","arguments":{}}}'
        sleep 15; } | bridge | grep -e '"id":2' -e '"id":3' | tr -d '"\\' | tr '\n' ' ')
      say "bridge: $said";;
    *,Edit,*)
      n=$((n + 1)); file="$PWD/util.cpp"
      input='{"file_path":"'"$file"'","old_string":"// end","new_string":"int added_'$n'();\n// end"}'
      printf '%s\n' '{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[{"type":"tool_use","id":"e'$n'","name":"Edit","input":'"$input"'}]}}'
      allowed=yes
      if [ "$mode" != acceptEdits ] && [ "$restricted" = yes ]; then
        printf '%s\n' '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"approve","arguments":{"tool_name":"Edit","tool_use_id":"e'$n'","input":'"$input"'}}}' |
          bridge | grep -q 'behavior[\"]*:[\"]*allow[\"]' || allowed=no
      fi
      if [ $allowed = yes ]; then
        new=$(sed 's|^// end$|int added_'$n'();~// end|' "$file" | tr '~' '\n')
        printf '%s\n' "$new" > "$file"
        echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"e'$n'","content":"done","is_error":false}]}}'
        say "edit $n made"
      else
        echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"e'$n'","content":"no","is_error":true}]}}'
        say "edit $n not made"
      fi;;
    *) say 'I have no tool to change files';;
  esac
  echo '{"type":"result","subtype":"success","is_error":false,"terminal_reason":"completed","total_cost_usd":0.01}'
done
"#;

const BEFORE: &str = "int a();\n// end\n";

/// The vault's stand-in: one entry with a test value, never a real token.
struct Vault;
impl ClaudeTokenSource for Vault {
    fn entries(&self, _: &Path) -> Result<Vec<TokenEntry>, String> {
        Ok(Vec::new())
    }
    fn value(&self, _: &Path, _: &str) -> Result<Secret, String> {
        Ok(Secret::new("dummy-value-for-tests".into()))
    }
    fn store(&self, _: &Path, _: &str, _: Secret) -> Result<TokenEntry, String> {
        Err("not in this test".into())
    }
}

/// The parts run in a process of their own: the home folder and the settings are the process's,
/// and the program run for `claude-acp` is chosen one time per process.
#[test]
fn a_claude_agent_without_the_edit_right_asks_about_every_change() {
    let home = std::env::temp_dir().join(format!("fi-asks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("settings")).unwrap();
    // The rights file the sandboxed server looks for (it gets no FERRIS_IDEA_CONFIG_DIR): it
    // exists, so reading it is what the sandbox refuses.
    let config = home.join(".config/ferris-idea");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("agent-permissions.toml"), "").unwrap();
    for part in ["with_the_mouse", "with_the_keyboard"] {
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                &format!("claude_agent_asks::{part}"),
                "--ignored",
                "--nocapture",
            ])
            .env("HOME", &home)
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("FERRIS_IDEA_CONFIG_DIR", home.join("settings"))
            .env("FERRIS_IDEA_NO_TAKEOVER", "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success() && said.contains("1 passed"),
            "{part}: {said}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&home);
}

struct Ide<'a> {
    bench: Entity<WorkbenchView>,
    cx: &'a mut VisualTestContext,
    root: PathBuf,
    host: Arc<AgentHost>,
}

fn ide<'a>(name: &str, cx: &'a mut TestAppContext) -> Ide<'a> {
    use std::os::unix::fs::PermissionsExt;
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    assert!(home.starts_with(std::env::temp_dir()), "never the person's");
    let base = home.join(name);
    let (root, bin, settings) = (base.join("ws"), base.join("bin"), base.join("settings"));
    for d in [&root, &bin, &settings] {
        std::fs::create_dir_all(d).unwrap();
    }
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("util.cpp"), BEFORE).unwrap();
    // A configuration of the project's, so the question is asked.
    std::fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{"db":{"command":"false"}}}"#,
    )
    .unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-qm",
            "one",
        ],
    ] {
        let done = Command::new("git").arg("-C").arg(&root).args(args).status();
        assert!(done.unwrap().success(), "{args:?}");
    }
    let claude = bin.join("claude");
    std::fs::write(&claude, CLAUDE).unwrap();
    std::fs::set_permissions(&claude, PermissionsExt::from_mode(0o755)).unwrap();
    std::fs::write(
        settings.join(claude_token::ASSIGNMENT_FILE),
        "handle = \"vlt_aaaaaaaa\"\n",
    )
    .unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    ferris_idea_workbench::agents_view::use_claude_acp_program(
        PathBuf::from(env!("CARGO_BIN_EXE_ferris-idea")),
        Vec::new(),
    );
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        let mut s = ferris_idea_core::IdeSettings::default();
        s.ai.enabled = true;
        s.ai.subscription = "claude".into();
        s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
        s.ai.claude_program = claude.display().to_string();
        cx.set_global(CurrentIdeSettings(s));
        if TOKEN_REQUIRED {
            claude_token::set_source(Arc::new(Vault), cx);
        }
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    let host = ferris_idea_core::agent_host::shared(&root);
    let mut ide = Ide {
        bench,
        cx,
        root,
        host,
    };
    ide.bench.update_in(ide.cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    ide.draw();
    ide
}

impl Ide<'_> {
    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// The names of the drawn nodes with a test id, and the middle of each.
    fn nodes(&mut self) -> Vec<(String, String, gpui::Point<gpui::Pixels>)> {
        self.draw();
        self.cx.update(|window, _| {
            semantics::tree(semantics::window_id(window))
                .unwrap()
                .iter()
                .filter_map(|n| {
                    let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
                    let middle = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
                    let id = n.test_id().unwrap_or("").to_owned();
                    Some((id, n.name().unwrap_or("").to_owned(), middle))
                })
                .collect()
        })
    }

    fn name(&mut self, id: &str) -> Option<String> {
        self.nodes()
            .into_iter()
            .find(|n| n.0 == id)
            .map(|(_, name, _)| name)
    }

    fn sees(&mut self, text: &str) -> bool {
        self.nodes().iter().any(|n| n.1.contains(text))
    }

    #[track_caller]
    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while Instant::now() < end {
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
            self.cx.executor().advance_clock(Duration::from_millis(300));
        }
        let all: Vec<String> = self.nodes().into_iter().map(|n| n.1).collect();
        panic!("timed out: {what}\n{}", all.join("\n"));
    }

    #[track_caller]
    fn click(&mut self, id: &str) {
        let at = self.nodes().into_iter().find(|n| n.0 == id);
        let at = at.unwrap_or_else(|| panic!("{id} is drawn")).2;
        self.cx.simulate_click(at, Modifiers::none());
        self.draw();
    }

    /// Lets `ms` pass, for the system's clock and for the window's.
    fn wait(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.draw();
    }

    /// A key as the keyboard sends it: down and up again.
    fn key(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
        self.draw();
    }

    /// Starts a Claude Agent from the + menu and waits for the configuration question.
    fn start(&mut self) {
        self.click("ai-new");
        self.click("ai-new-claude-plan");
        self.until("the question is asked", |i| {
            i.name("agents-claude-config-0").is_some()
        });
        let words = self.name("agents-claude-config-edits").unwrap_or_default();
        assert!(words.starts_with("Choose Run without it"), "{words}");
    }

    /// The running session and its copy of the file, once it takes a message.
    fn ready(&mut self) -> (String, PathBuf) {
        self.until("the session is ready", |i| {
            i.sees("is ready for your first message")
        });
        let s = self.host.list().into_iter().find(|a| !a.state.ended());
        let s = s.unwrap();
        assert_ne!(s.cwd, self.root, "it works in a worktree of its own");
        (s.id, s.cwd.join("util.cpp"))
    }

    fn asked(&mut self, id: &str) -> u64 {
        let mut request = 0;
        self.until("the edit is asked", |i| {
            let s = i.host.snapshot(id).unwrap();
            request = s.pending_approvals.first().map_or(0, |p| p.request);
            request > 0 && i.name(&format!("ai-allow-{request}")).is_some()
        });
        request
    }

    fn idle(&mut self, id: &str, text: &str) {
        self.until(text, |i| {
            i.host.snapshot(id).unwrap().state == AgentState::Idle && i.sees(text)
        });
    }

    fn stop(&mut self, id: &str) {
        self.host.stop(id).unwrap();
        self.until("the session ended", |i| {
            i.host.list().iter().all(|a| a.state.ended())
        });
    }
}

#[gpui::test]
#[ignore = "run by a_claude_agent_without_the_edit_right_asks_about_every_change"]
fn with_the_mouse(cx: &mut TestAppContext) {
    let mut ide = ide("mouse", cx);
    let read = |f: &Path| std::fs::read_to_string(f).unwrap();
    let send = |ide: &mut Ide, text: &str| {
        ide.click("ai-question");
        ide.cx.simulate_input(text);
        ide.click("ai-send");
    };

    // With the project's configuration nothing can be asked for certain: no edit tool, and why.
    ide.start();
    ide.click("agents-claude-config-2");
    let (id, file) = ide.ready();
    let note = ide.name("agents-note").unwrap_or_default();
    assert!(
        note.contains("can't change files in this session") && note.contains("Run without it"),
        "{note}"
    );
    send(&mut ide, "add a function");
    ide.idle(&id, "I have no tool to change files");
    assert_eq!(read(&file), BEFORE);
    // No tool changes files here, so the refusal does not say that Claude asks before each change.
    ide.click("agents-mode");
    ide.click("agents-mode-1");
    let why = ide.name("agents-mode-refused").unwrap_or_default();
    assert!(
        why.ends_with("It can't change files in this session at all."),
        "{why}"
    );
    ide.stop(&id);

    // The remembered answer is asked again; Run without it asks about each edit.
    ide.start();
    ide.click("agents-claude-config-0");
    let (id, file) = ide.ready();
    assert_eq!(ide.name("agents-note"), None);
    send(&mut ide, "add a function");
    let n = ide.asked(&id);
    assert!(ide.sees("util.cpp +1 −0"));
    assert!(ide.sees("line 2, added: int added_1();"));
    assert_eq!(read(&file), BEFORE, "nothing before the answer");
    ide.wait(800);
    ide.click(&format!("ai-allow-{n}"));
    ide.idle(&id, "edit 1 made");
    let one = "int a();\nint added_1();\n// end\n";
    assert_eq!(read(&file), one);
    // The adapter's own report (SPEC-0368 AK-38): this Claude Code names a price and no tokens.
    assert_eq!(
        ide.name("ai-usage-0").as_deref(),
        Some("Turn 1 · claude-haiku-5-5 · tokens not reported · about $0.0100 at API prices")
    );
    assert_eq!(
        ide.name("ai-usage-2").as_deref(),
        Some("Claude Agent-2 has not reported your plan's limits.")
    );

    send(&mut ide, "and another");
    let n = ide.asked(&id);
    ide.click(&format!("ai-dont-allow-{n}"));
    ide.idle(&id, "edit 2 not made");
    assert_eq!(read(&file), one);

    // Edits without asking says at once that it is not possible, with no question about it before.
    ide.click("agents-mode");
    ide.click("agents-mode-1");
    assert_eq!(
        ide.name("agents-mode-refused").as_deref(),
        Some(ferris_idea_ai::claude_session::NO_UNASKED_EDITS)
    );
    assert_eq!(ide.name("agents-mode-confirm"), None);
    assert_eq!(ide.name("agents-mode-switch"), None);
    ide.click("agents-mode-cancel");
    assert_eq!(ide.name("agents-mode-refused"), None);
    ide.click("agents-mode");
    assert_eq!(ide.name("agents-mode-0"), None, "the list closes");
    // Asked for past the window, the adapter refuses it too, and the next edit is asked still.
    ide.host.set_mode(&id, "acceptEdits").unwrap();
    ide.until("the refusal is said", |i| {
        i.sees("The mode was not changed to “Edits without asking”: Claude can't edit without asking here")
    });
    send(&mut ide, "once more");
    let n = ide.asked(&id);
    assert_eq!(read(&file), one);
    ide.click(&format!("ai-dont-allow-{n}"));
    ide.idle(&id, "edit 3 not made");
    assert_eq!(read(&file), one);

    // Ferris IDEA's own tools change nothing and name no file to edit or to repair, although the
    // sandbox keeps the person's file of rights from them.
    send(&mut ide, "use the bridge");
    ide.idle(&id, "Use your Edit or Write tool");
    let said: Vec<String> = ide.nodes().into_iter().map(|n| n.1).collect();
    let said = said.join("\n");
    assert!(
        said.contains("nothing is broken and there is nothing to repair"),
        "{said}"
    );
    assert!(
        !said.contains("agent-permissions.toml") && !said.contains("not permitted"),
        "{said}"
    );
    assert!(!file.with_file_name("other.cpp").exists());
    ide.stop(&id);
}

#[gpui::test]
#[ignore = "run by a_claude_agent_without_the_edit_right_asks_about_every_change"]
fn with_the_keyboard(cx: &mut TestAppContext) {
    let mut ide = ide("keys", cx);
    let read = |f: &Path| std::fs::read_to_string(f).unwrap();
    let send = |ide: &mut Ide, text: &str| {
        ide.cx.simulate_input(text);
        ide.key("enter");
    };

    // Escape cancels; the question again: Tab goes round its answers and Return gives the first.
    ide.start();
    ide.key("escape");
    assert_eq!(ide.name("agents-claude-config-0"), None);
    assert!(ide.host.list().is_empty(), "nothing started");
    ide.start();
    for k in ["tab", "right", "tab", "left", "shift-tab", "shift-tab"] {
        ide.key(k);
    }
    ide.key("enter");
    let (id, file) = ide.ready();
    assert_eq!(ide.name("agents-note"), None, "Run without it was chosen");

    // Don't allow by Tab and Space, the default setting: Tab goes over Mode, Model, the session
    // switcher, + and ⋯ to the first answer (SPEC-0363 v1.14 behaviour 69).
    send(&mut ide, "add a function");
    ide.asked(&id);
    for _ in ["Mode", "Model", "switcher", "+", "⋯", "Don't allow"] {
        ide.key("tab");
    }
    ide.key("space");
    ide.idle(&id, "edit 1 not made");
    assert_eq!(read(&file), BEFORE);

    // Edits without asking by keys: the reason at once; Return closes it, Escape the list, and ⇧Tab
    // leads back to the composer (Tab goes on to Model, SPEC-0363 v1.11).
    for k in ["tab", "enter", "down"] {
        ide.key(k);
    }
    ide.key("enter");
    assert_eq!(
        ide.name("agents-mode-refused").as_deref(),
        Some(ferris_idea_ai::claude_session::NO_UNASKED_EDITS)
    );
    assert_eq!(ide.name("agents-mode-confirm"), None);
    ide.key("enter");
    assert_eq!(ide.name("agents-mode-refused"), None);
    assert!(ide.name("agents-mode-0").is_some());
    ide.key("escape");
    assert_eq!(ide.name("agents-mode-0"), None);
    let mode = ide.host.snapshot(&id).unwrap().current_mode;
    assert_eq!(mode.as_deref(), Some("manual"));
    ide.key("shift-tab");

    // Pointer only: no key allows, not when it goes down and not when it is released.
    send(&mut ide, "add a function");
    let n = ide.asked(&id);
    ide.wait(1100);
    ide.key("shift-tab");
    for k in ["space", "enter", "space"] {
        ide.key(k);
    }
    assert_eq!(
        ide.host.snapshot(&id).unwrap().pending_approvals[0].request,
        n
    );
    // Space twice, once Allow once had the focus for a second: before that, and by the first press
    // alone, nothing is allowed.
    ide.cx.update(|_, cx| {
        cx.global_mut::<CurrentIdeSettings>()
            .0
            .ai
            .sessions
            .keyboard_approval = ferris_idea_core::KeyboardApproval::SpaceTwice;
    });
    ide.draw();
    ide.wait(1100);
    ide.key("space");
    assert!(ide.sees("Press Space again within 2 seconds to allow."));
    assert_eq!(read(&file), BEFORE);
    assert_eq!(ide.host.snapshot(&id).unwrap().pending_approvals.len(), 1);
    ide.key("space");
    ide.idle(&id, "edit 2 made");
    assert_eq!(read(&file), "int a();\nint added_2();\n// end\n");
    ide.stop(&id);
}
