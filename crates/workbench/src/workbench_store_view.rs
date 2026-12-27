//! Collections and keys that are opened from the tree of the Database window (`SPEC-0310`
//! behaviour 15): their tab, the session it reads with, and reading them.

use ferris_idea_nosql::{BrowseItem, ConsoleReply, StoreProfile};

use super::store_console::{PAGE, StoreConsole};
use super::*;
use crate::services_view::{StorePage, StoreView};

/// The key of the session that the tabs opened from the tree of store `id` share. No file has this
/// path, since those of consoles begin at the root.
fn session_of(id: &str) -> PathBuf {
    Path::new("store").join(id)
}

impl WorkbenchView {
    /// Opens the tab of `item`, a collection, a view or a key of `store`, and reads it.
    pub(super) fn open_store_item(
        &mut self,
        store: &StoreProfile,
        item: &BrowseItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let [database, name] = item.path.as_slice() else {
            return;
        };
        let key = (item.kind == "key").then(|| name.clone().into_bytes());
        // Written for bytes that are no text: the name would stand for another key.
        if key.is_some() && name.contains('\u{fffd}') {
            self.status = Some("The name of this key is not text; read it in a console".into());
            cx.notify();
            return;
        }
        let page = StorePage {
            store: store.id.clone(),
            console: session_of(&store.id),
            command: match key {
                Some(_) => String::new(),
                None => ferris_idea_nosql::list_command(name),
            },
            database: database.clone(),
            pages: key.is_none(),
            collection: (item.kind == "collection").then(|| name.clone()),
            view: Some(StoreView {
                profile: store.clone(),
                key,
                value: None,
            }),
            ..StorePage::default()
        };
        let view = self.ensure_services(window, cx);
        self.show_services = true;
        let id = view.update(cx, |v, cx| v.open_store_view(name.clone(), page, cx));
        window.focus(&view.read(cx).focus(), cx);
        self.close_unused_store_sessions(cx);
        if view.update(cx, |v, cx| v.store_reading(id, cx)) {
            let page = view.read(cx).store_page(id).map_or(0, |s| s.page);
            self.read_store_page(id, page, cx);
        }
        cx.notify();
    }

    /// The session of the tabs of `profile`, while the store is still the one they were opened from.
    pub(super) fn store_view_session(
        &mut self,
        profile: &StoreProfile,
    ) -> Result<&mut StoreConsole, String> {
        let stores = ferris_idea_nosql::load_stores(&self.root).map_err(|e| e.to_string())?;
        if !stores.contains(profile) {
            return Err(format!(
                "The connection \"{}\" was changed or removed; open it from the tree again",
                profile.name
            ));
        }
        let at = session_of(&profile.id);
        let session = self
            .store_consoles
            .entry(at)
            .or_insert_with(|| StoreConsole::of(profile.clone()));
        if session.worker.profile() != profile {
            *session = StoreConsole::of(profile.clone());
        }
        Ok(session)
    }

    /// Writes `change`, which a person saw in tab `id`, and reads the tab again (behaviour 16).
    pub(super) fn write_store_change(
        &mut self,
        id: u64,
        change: Box<ferris_idea_nosql::StoreChange>,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.services.clone() else {
            return;
        };
        let Some(shown) = view.read(cx).store_page(id).cloned() else {
            return;
        };
        let Some(opened) = shown.view else {
            return;
        };
        let session = match self.store_view_session(&opened.profile) {
            Ok(session) => session,
            Err(why) => {
                view.update(cx, |v, cx| v.store_change_done(id, Err(why), cx));
                return;
            }
        };
        let command = format!("{}> {}", opened.profile.name, change.command());
        let running = session
            .worker
            .run(move |s| Box::pin(async move { s.write(&change).await }));
        cx.spawn(async move |this, cx| {
            let done = match running.reply.await {
                Ok(Ok(())) => Ok(command),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err(
                    "the session of the tab ended; whether the change was written shows \
                               when the tab is read again"
                        .to_owned(),
                ),
            };
            let _ = this.update(cx, |this, cx| {
                view.update(cx, |v, cx| {
                    v.store_change_done(id, done, cx);
                    v.store_reading(id, cx);
                });
                this.read_store_page(id, shown.page, cx);
            });
        })
        .detach();
    }

    /// Reads page `page` of a collection, or the value of a key, into the tab `shown`.
    pub(super) fn read_store_view(
        &mut self,
        shown: StorePage,
        opened: StoreView,
        page: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.services.clone() else {
            return;
        };
        let id = shown.id;
        let session = match self.store_view_session(&opened.profile) {
            Ok(session) => session,
            Err(why) => {
                view.update(cx, |v, cx| match opened.key {
                    Some(_) => v.store_value_read(id, Err(why), cx),
                    None => v.store_page_read(id, Err(why), cx),
                });
                return;
            }
        };
        let ended = || "the session of the tab ended".to_owned();
        if let Some(key) = opened.key {
            let running = session
                .worker
                .run(move |s| Box::pin(async move { s.value(&shown.database, &key).await }));
            cx.spawn(async move |_, cx| {
                let value = running.reply.await.map_err(|_| ended());
                let value = value.and_then(|v| v.map_err(|e| e.to_string()));
                view.update(cx, |v, cx| v.store_value_read(id, value, cx))
            })
            .detach();
            return;
        }
        let running = session.worker.run(move |s| {
            Box::pin(async move { s.page(&shown.command, &shown.database, page, PAGE).await })
        });
        cx.spawn(async move |_, cx| {
            let reply = match running.reply.await {
                Ok(Ok(ConsoleReply::Documents {
                    documents, more, ..
                })) => Ok((documents, page, more)),
                Ok(Ok(_)) => Err("the command gave no documents".to_owned()),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err(ended()),
            };
            view.update(cx, |v, cx| v.store_page_read(id, reply, cx))
        })
        .detach();
    }
}
