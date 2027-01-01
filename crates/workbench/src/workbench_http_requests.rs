//! HTTP requests from `.http` files in the workbench: send, scripts and cookies. Moved out of
//! `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Sends the request at the caret of a `.http` file and shows the response in the Services
    /// window (SPEC-0096 behaviours 1–3).
    pub(super) fn send_http(
        &mut self,
        editor: Entity<EditorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.send_http_at(editor, None, window, cx)
    }

    /// Sends the request at 1-based `line`, or at the caret when `None` (`SPEC-0096` behaviours 1
    /// and 6).
    pub(super) fn send_http_at(
        &mut self,
        editor: Entity<EditorView>,
        line: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.send_http_requests(editor, Some(line), window, cx)
    }

    /// Sends every request of the active `.http` file one after another (`FerrisIDEA.HttpRunAllRequests`,
    /// `SPEC-0096` v5 behaviour 8); false outside a request file.
    pub fn run_all_http_requests(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.active_editor() else {
            return false;
        };
        if !self
            .active_path()
            .as_deref()
            .is_some_and(crate::http_model::is_request_file)
        {
            self.status = Some(t!("d2-welcome-request-file-only"));
            cx.notify();
            return true;
        }
        self.send_http_requests(editor, None, window, cx)
    }

    /// Sends the request at `at` (a 1-based line, or the caret for `Some(None)`), or with `None`
    /// every request of the file in file order (`SPEC-0096` behaviours 1, 3, 6 and v5 behaviour 8).
    pub(super) fn send_http_requests(
        &mut self,
        editor: Entity<EditorView>,
        at: Option<Option<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.services.as_ref().is_some_and(|s| s.read(cx).running()) {
            return true;
        }
        let (text, line) = {
            let e = editor.read(cx);
            (
                e.state.buffer.text(),
                at.flatten().unwrap_or_else(|| e.status().line),
            )
        };
        let file = ferris_idea_http::parse(&text);
        let indices: Vec<usize> = match at {
            Some(_) => crate::http_model::request_at(&file, line)
                .into_iter()
                .collect(),
            None => (0..file.requests.len()).collect(),
        };
        if indices.is_empty() {
            self.status = Some(t!("d2-http-no-request"));
            cx.notify();
            return true;
        }
        let all = at.is_none();
        // The environment files next to the request file or above it (SPEC-0102 behaviour 2).
        let request_file = self.active_path();
        let dir = request_file
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.root.clone());
        let envs = ferris_idea_http::load_environments(&dir, &self.root);
        // The chosen environment of this file, the only one, or none; with several and none
        // chosen, nothing that uses one of their variables goes (SPEC-0102 v5 behaviour 2).
        let bare = ferris_idea_http::resolve(&file, &self.http_session.variables(&BTreeMap::new()));
        let needed: Vec<String> = indices
            .iter()
            .flat_map(|&i| bare[i].unresolved.iter().cloned())
            .collect();
        let choice = envs.choose(
            request_file
                .as_ref()
                .and_then(|p| self.http_env.get(p))
                .map(String::as_str),
            &needed,
        );
        self.http_env_file = request_file;
        let refusal = choice.refusal();
        let chosen = match choice {
            ferris_idea_http::EnvironmentChoice::Use(name) => Some(name),
            ferris_idea_http::EnvironmentChoice::Without => None,
            ferris_idea_http::EnvironmentChoice::Choose(names) => {
                let why = refusal.unwrap_or_default();
                let view = self.ensure_services(window, cx);
                view.update(cx, |v, cx| v.ask_environment(names, why.clone(), cx));
                self.show_services = true;
                self.status = Some(why);
                cx.notify();
                return true;
            }
        };
        let variables = chosen
            .as_deref()
            .and_then(|n| envs.get(n))
            .unwrap_or_default();
        // A single request that cannot go leaves its reason in the status bar and Output and
        // nothing is sent; in Run All each request is resolved just before it goes, with the
        // globals the handlers before it set, and one that cannot go is named in Output while the
        // others still go (SPEC-0096 v7 behaviour 9, v8 behaviour 10).
        let title = if all {
            t!("d2-http-all-requests", n = indices.len())
        } else {
            let with_globals = self.http_session.variables(&variables);
            match crate::http_model::prepare(&file, indices[0], &with_globals, &dir, &self.root) {
                Ok((r, _)) => format!("{} {}", r.method, r.url),
                Err((what, why)) => {
                    // Named in Output too, like a missing environment (SPEC-0096 v7 behaviour 9).
                    let view = self.ensure_services(window, cx);
                    let line = format!("{what} → {why}");
                    view.update(cx, |v, cx| v.not_sent(line, cx));
                    self.show_services = true;
                    self.status = Some(why);
                    cx.notify();
                    return true;
                }
            }
        };
        let view = self.ensure_services(window, cx);
        let names = envs.names.clone();
        view.update(cx, |v, cx| {
            v.start(&title, cx);
            v.set_environments(names, chosen.clone(), cx);
        });
        self.show_services = true;
        cx.notify();
        let job = crate::http_model::HttpJob {
            file,
            indices,
            variables,
            session: self.http_session.clone(),
            dir,
            root: self.root.clone(),
            approvals: self.script_approvals.clone(),
            runner: self.script_runner.clone(),
        };
        let task = cx.background_executor().spawn(async move {
            // In file order; the Response tab shows the last response that came back.
            let done = crate::http_model::run_requests(job);
            ConsoleRun {
                output: done.output,
                response: done.response,
                failed: !done.answered,
                pending_script: done.pending,
                ..ConsoleRun::default()
            }
        });
        cx.spawn(async move |this, cx| {
            let run = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.services {
                    v.update(cx, |v, cx| v.finish(run, cx));
                }
                cx.notify();
            });
        })
        .detach();
        true
    }

    /// A person pressed Approve and Run above the response (`SPEC-0096` v8 behaviour 10): the
    /// script's text is approved for this project, then it runs on the response shown, its results
    /// go to Output and its globals to the requests after it. Only this button approves; no MCP
    /// tool and no UI automation can press it.
    pub fn approve_http_script(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.services.clone() else {
            return;
        };
        let Some(pending) = view.update(cx, |v, cx| {
            let p = v.take_pending_script();
            cx.notify();
            p
        }) else {
            return;
        };
        let Some(store) = self.script_approvals.clone() else {
            self.status = Some(protected!("d2-http-no-approvals").to_string());
            cx.notify();
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if let Err(e) =
            ferris_idea_http_script::approval::approve(&store, &self.root, &pending.script, now)
        {
            self.status =
                Some(protected!("d2-http-approval-not-saved", why = e.to_string()).to_string());
            cx.notify();
            return;
        }
        let Some(runner) = self.script_runner.clone() else {
            return;
        };
        let session = self.http_session.clone();
        self.status =
            Some(protected!("d2-http-approved", name = pending.name.as_str()).to_string());
        let task = cx.background_executor().spawn(async move {
            let outcome = runner.run(&ferris_idea_http_script::ScriptInput {
                script: pending.script,
                response: pending.response,
                globals: session.globals(),
            });
            session.set_globals(outcome.globals.clone());
            crate::http_model::script_lines(&pending.name, &outcome)
        });
        cx.spawn(async move |this, cx| {
            let lines = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.services {
                    v.update(cx, |v, cx| v.script_ran(lines, cx));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Tools › HTTP Client › Clear HTTP Cookies (`FerrisIDEA.HttpClearCookies`, `SPEC-0096` v8
    /// behaviour 11): forgets the window's cookies and the globals of response handler scripts.
    pub fn clear_http_cookies(&mut self, cx: &mut Context<Self>) -> bool {
        let cookies = self.http_session.cookies.clear();
        let globals = self.http_session.clear_globals();
        self.status = Some(
            protected!(
                "d2-http-cleared",
                cookies = protected!("d2-http-cleared-cookies", n = cookies).to_string(),
                globals = protected!("d2-http-cleared-globals", n = globals).to_string()
            )
            .to_string(),
        );
        cx.notify();
        true
    }

    /// The window's HTTP cookies and script globals (tests).
    pub fn http_session(&self) -> &ferris_idea_http::HttpSession {
        &self.http_session
    }

    /// Runs approved scripts with `runner` and reads approvals from `store` (tests).
    pub fn set_http_scripts(
        &mut self,
        runner: ferris_idea_http_script::Runner,
        store: std::path::PathBuf,
    ) {
        self.script_runner = Some(runner);
        self.script_approvals = Some(store);
    }

    /// The Database tool window, if it is shown.
    pub fn database_view(&self) -> Option<Entity<DatabaseView>> {
        self.database.clone().filter(|_| self.show_database)
    }
}
