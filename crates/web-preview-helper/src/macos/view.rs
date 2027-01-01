//! One page in the engine: the window it lives in, what the engine is refused, and its picture.

use std::cell::{Cell, RefCell};
use std::ptr::{NonNull, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::{DynBlock, RcBlock};
use ferris_idea_web_preview::rules;
use ferris_idea_web_preview::wire::{FromHelper, MAX_BODY, ToHelper};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSEventType, NSImage, NSTrackingAreaOptions, NSView, NSWindow,
    NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage};
use objc2_foundation::{
    NSArray, NSError, NSNotFound, NSNumber, NSPoint, NSProcessInfo, NSRange, NSRect, NSSize,
    NSString, NSURL, NSURLRequest, ns_string,
};
use objc2_web_kit::{
    WKContentRuleList, WKContentRuleListStore, WKContentWorld, WKFrameInfo, WKMediaCaptureType,
    WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKNavigationResponse, WKNavigationResponsePolicy, WKNavigationType, WKOpenPanelParameters,
    WKPermissionDecision, WKSecurityOrigin, WKSnapshotConfiguration, WKUIDelegate, WKWebView,
    WKWebViewConfiguration, WKWebsiteDataStore, WKWindowFeatures,
};
use raw_window_handle::{
    AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
};
use wry::{
    BackgroundThrottlingPolicy, NewWindowResponse, PermissionResponse, Rect, WebView,
    WebViewBuilder, WebViewBuilderExtMacos, WebViewExtMacOS, dpi,
};

use super::input;
use super::{MAX_ADDRESS, MAX_FIELDS, MAX_OPEN, Open, refused, respond, say, turn};
use crate::changed::Pixels;

define_class!(
    // SAFETY: a plain subclass that overrides four questions with constant answers and has no state.
    /// A window that is never put on the screen and answers the engine's question whether it is shown with yes, so that the
    /// page goes on and can be drawn.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrisPreviewWindow"]
    struct NeverShown;

    impl NeverShown {
        #[unsafe(method(isVisible))]
        fn is_visible(&self) -> bool {
            true
        }

        #[unsafe(method(occlusionState))]
        fn occlusion_state(&self) -> NSWindowOcclusionState {
            NSWindowOcclusionState::Visible
        }

        #[unsafe(method(isKeyWindow))]
        fn is_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: a plain object without state; the methods have the signatures of `WKUIDelegate`.
    /// Refuses everything a page can ask a person for. It takes the place of the binding's own, which opens the system's file
    /// dialog (SPEC-0395 behaviours 19 and 20). What it does not answer, the engine refuses itself.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrisPreviewRefusals"]
    struct Refusals;

    unsafe impl NSObjectProtocol for Refusals {}

    unsafe impl WKUIDelegate for Refusals {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn new_window(
            &self,
            _view: &WKWebView,
            _configuration: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _features: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            // SAFETY: a plain property of the action the engine hands over.
            let request = unsafe { action.request() };
            refused("window", &address_of(&request));
            None
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(
            &self,
            _view: &WKWebView,
            message: &NSString,
            _frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn()>,
        ) {
            refused("message", &message.to_string());
            done.call(());
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(
            &self,
            _view: &WKWebView,
            message: &NSString,
            _frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(Bool)>,
        ) {
            refused("message", &message.to_string());
            done.call((Bool::NO,));
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(
            &self,
            _view: &WKWebView,
            message: &NSString,
            _text: Option<&NSString>,
            _frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(*mut NSString)>,
        ) {
            refused("message", &message.to_string());
            done.call((null_mut(),));
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn open_panel(
            &self,
            _view: &WKWebView,
            _parameters: &WKOpenPanelParameters,
            _frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            refused("file dialog", "");
            done.call((null_mut(),));
        }

        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn media(
            &self,
            _view: &WKWebView,
            _origin: &WKSecurityOrigin,
            _frame: &WKFrameInfo,
            _kind: WKMediaCaptureType,
            decide: &DynBlock<dyn Fn(WKPermissionDecision)>,
        ) {
            refused("camera or microphone", "");
            decide.call((WKPermissionDecision::Deny,));
        }
    }
);

define_class!(
    // SAFETY: a plain object without state; the methods have the signatures of `WKNavigationDelegate`.
    /// Decides where a page may go. It takes the place of the binding's own, which lets every link with `download` begin
    /// its request before any handler of ours is asked. A download is never begun (SPEC-0395 behaviours 11 and 19).
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrisPreviewWays"]
    struct Ways;

    unsafe impl NSObjectProtocol for Ways {}

    unsafe impl WKNavigationDelegate for Ways {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn action(
            &self,
            _view: &WKWebView,
            action: &WKNavigationAction,
            decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            // SAFETY: plain properties of the action the engine hands over.
            let (address, download, window) = unsafe {
                (
                    address_of(&action.request()),
                    action.shouldPerformDownload(),
                    // Without a frame to show it in, it wants a window of its own.
                    action.targetFrame().is_none(),
                )
            };
            let ok = !download && !window && rules::may_open(&address);
            // SAFETY: as above.
            let link = unsafe {
                action.navigationType() == WKNavigationType::LinkActivated
                    && action.targetFrame().is_some_and(|f| f.isMainFrame())
            };
            if !ok && link && !download {
                let address = address.chars().take(MAX_ADDRESS).collect();
                say(&FromHelper::Link { address }, &[]);
            } else if !ok {
                let kind = match (download, window) {
                    (true, _) => "download",
                    (_, true) => "window",
                    _ => "address",
                };
                refused(kind, &address);
            }
            decide.call((if ok {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn response(
            &self,
            _view: &WKWebView,
            response: &WKNavigationResponse,
            decide: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            // SAFETY: plain properties of the response the engine hands over.
            let (shown, address) =
                unsafe { (response.canShowMIMEType(), response.response().URL()) };
            if !shown {
                refused("download", &text_of(address.as_deref()));
            }
            decide.call((if shown {
                WKNavigationResponsePolicy::Allow
            } else {
                WKNavigationResponsePolicy::Cancel
            },));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, _view: &WKWebView, _navigation: Option<&WKNavigation>) {
            say(&FromHelper::Loaded, &[]);
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn died(&self, _view: &WKWebView) {
            say(&FromHelper::Died, &[]);
        }
    }
);

fn text_of(address: Option<&NSURL>) -> String {
    address
        .and_then(|u| u.absoluteString())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn address_of(request: &NSURLRequest) -> String {
    text_of(request.URL().as_deref())
}

impl Ways {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: `init` of NSObject.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

impl Refusals {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: `init` of NSObject.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// The window no one sees.
pub struct Hidden {
    window: Retained<NeverShown>,
    pub mtm: MainThreadMarker,
}

impl Hidden {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(900., 700.));
        // SAFETY: the designated initialiser of NSWindow on a class that adds no state.
        let window: Retained<NeverShown> = unsafe {
            msg_send![NeverShown::alloc(mtm), initWithContentRect: rect,
                styleMask: NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        // SAFETY: we hold the window ourselves.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setIgnoresMouseEvents(true);
        Self { window, mtm }
    }

    pub fn size(&self, width: u32, height: u32) {
        let size = NSSize::new(f64::from(width), f64::from(height));
        self.window.setContentSize(size);
    }

    /// Gives `view` the focus, or takes it from all.
    pub fn focus(&self, view: Option<&View>) {
        match view {
            Some(v) => self.window.makeFirstResponder(Some(&v.view.webview())),
            None => self.window.makeFirstResponder(None),
        };
    }
}

impl HasWindowHandle for Hidden {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let view = self.window.contentView().ok_or(HandleError::Unavailable)?;
        let handle = AppKitWindowHandle::new(NonNull::from(&*view).cast());
        // SAFETY: the content view lives as long as the window that `self` holds.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
    }
}

/// Compiles the rule list; an error means that no page may be shown (SPEC-0395 behaviour 12).
pub fn compile_rules(mtm: MainThreadMarker) -> Result<Retained<WKContentRuleList>, String> {
    let done = Rc::new(RefCell::new(None));
    let to = done.clone();
    let folder = std::env::temp_dir().join("rules");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let folder = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
    let block = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
        // SAFETY: the engine hands over a list or null and an error or null, valid during the call; the list is retained.
        let (list, error) = unsafe { (Retained::retain(list), error.as_ref()) };
        *to.borrow_mut() = Some(list.ok_or_else(|| error.map_or(String::new(), |e| e.to_string())));
    });
    // SAFETY: on the main thread, with a block of the declared type.
    unsafe {
        WKContentRuleListStore::storeWithURL(Some(&folder), mtm)
            .ok_or("no store")?
            .compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(ns_string!("ferris-preview")),
                Some(&NSString::from_str(&rules::rule_list())),
                Some(&block),
            );
    }
    let begun = Instant::now();
    while done.borrow().is_none() && begun.elapsed() < Duration::from_secs(20) {
        turn(Duration::from_millis(10));
    }
    done.take().unwrap_or_else(|| Err("no answer".into()))
}

/// Tells the view that the mouse moved. The system tells the owners of its tracking areas, which on newer systems is an
/// object beside the view; the view's own method then does nothing.
fn moved(view: &NSView, event: &NSEvent) {
    let mut told = false;
    for area in view.trackingAreas() {
        if !area.options().contains(NSTrackingAreaOptions::MouseMoved) {
            continue;
        }
        // SAFETY: the owner of a tracking area for moves answers this call; that it does is asked first.
        unsafe {
            if let Some(owner) = area.owner()
                && msg_send![&*owner, respondsToSelector: sel!(mouseMoved:)]
            {
                let _: () = msg_send![&*owner, mouseMoved: event];
                told = true;
            }
        }
    }
    if !told {
        view.mouseMoved(event);
    }
}

/// The place an input method means: where the caret is.
const NOWHERE: NSRange = NSRange {
    location: NSNotFound as usize,
    length: 0,
};

/// One page.
pub struct View {
    view: WebView,
    mtm: MainThreadMarker,
    /// The engine holds its delegates weakly.
    _refusals: Retained<Refusals>,
    _ways: Option<Retained<Ways>>,
}

impl View {
    /// A view with every limit when `list` is given; without one only for the start test.
    pub fn new(
        window: &Hidden,
        list: Option<&WKContentRuleList>,
        open: &Rc<Open>,
    ) -> Result<Self, String> {
        let mtm = window.mtm;
        // SAFETY: on the main thread. The binding ignores its own `with_incognito` once it is given a configuration, so the
        // store that writes nothing is set here (ADR-0048).
        let configuration = unsafe {
            let c = WKWebViewConfiguration::new(mtm);
            c.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
            if let Some(list) = list {
                c.userContentController().addContentRuleList(list);
            }
            c
        };
        let limited = list.is_some();
        let size = window.window.frame().size;
        let asked = Asked(open.clone(), mtm);
        let view = WebViewBuilder::new()
            .with_webview_configuration(configuration)
            .with_devtools(false)
            .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
            .with_bounds(bounds(size.width, size.height))
            .with_permission_handler(|kind| {
                refused("device", &format!("{kind:?}"));
                PermissionResponse::Deny
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            // Only for the start test, where nothing but the sandbox may stand in the way of a download; a page's view
            // gets `Ways` below, which begins none.
            .with_download_started_handler(move |_, to| {
                *to = std::env::temp_dir().join("start-test");
                !limited
            })
            .with_navigation_handler(move |_| !limited)
            .with_asynchronous_custom_protocol(rules::SCHEME.into(), move |_, request, to| {
                asked.ask(&request, to);
            })
            .build_as_child(window)
            .map_err(|e| e.to_string())?;
        let refusals = Refusals::new(mtm);
        let ways = limited.then(|| Ways::new(mtm));
        // SAFETY: the delegates live as long as the view, in the same struct.
        unsafe {
            view.webview()
                .setUIDelegate(Some(ProtocolObject::from_ref(&*refusals)));
            if let Some(ways) = &ways {
                view.webview()
                    .setNavigationDelegate(Some(ProtocolObject::from_ref(&**ways)));
            }
        }
        Ok(Self {
            view,
            mtm,
            _refusals: refusals,
            _ways: ways,
        })
    }

    pub fn load(&self, address: &str) -> bool {
        self.view.load_url(address).is_ok()
    }

    /// Shows `text` as if `from` had sent it.
    pub fn html(&self, text: &str, from: &str) {
        let from = NSURL::URLWithString(&NSString::from_str(from));
        // SAFETY: on the main thread.
        unsafe {
            self.view
                .webview()
                .loadHTMLString_baseURL(&NSString::from_str(text), from.as_deref());
        }
    }

    pub fn reload(&self) {
        // SAFETY: on the main thread.
        unsafe { self.view.webview().reload() };
    }

    pub fn title(&self) -> String {
        // SAFETY: on the main thread.
        unsafe { self.view.webview().title() }
            .map(|t| t.to_string())
            .unwrap_or_default()
    }

    pub fn size(&self, width: u32, height: u32) {
        // A size the engine does not take leaves the last one, which the next picture shows.
        let _ = self
            .view
            .set_bounds(bounds(f64::from(width), f64::from(height)));
    }

    /// Asks the page's own process for a sign of life, in the script world the page cannot reach.
    pub fn ask_for_life(&self, answered: Rc<Cell<bool>>) {
        // An error is an answer too.
        let done = RcBlock::new(move |_: *mut AnyObject, _: *mut NSError| answered.set(true));
        // SAFETY: on the main thread, with a block of the declared type.
        unsafe {
            self.view
                .webview()
                .evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                    ns_string!("0"),
                    None,
                    &WKContentWorld::defaultClientWorld(self.mtm),
                    Some(&done),
                );
        }
    }

    /// The page's process. The question is WebKit's own (`WKWebViewPrivate.h` of its open source), so it is asked only
    /// where the engine has it.
    pub fn pid(&self) -> Option<u32> {
        let page = self.view.webview();
        if !page.respondsToSelector(sel!(_webProcessIdentifier)) {
            return None;
        }
        // SAFETY: without arguments, it gives a `pid_t`; that it exists was asked before.
        let pid: i32 = unsafe { msg_send![&*page, _webProcessIdentifier] };
        u32::try_from(pid).ok().filter(|p| *p != 0)
    }

    /// Hands a person's input to the page.
    pub fn input(&self, window: &Hidden, input: &ToHelper) {
        let page = self.view.webview();
        let height = window.window.frame().size.height;
        let place = |at: &(f64, f64)| NSPoint::new(at.0, height - at.1);
        let (number, time) = (
            window.window.windowNumber(),
            NSProcessInfo::processInfo().systemUptime(),
        );
        match input {
            ToHelper::Mouse {
                motion,
                button,
                at,
                clicks,
                held,
            } => {
                let kind = input::kind(*motion, *button);
                let Some(event) = input::mouse(kind, place(at), *clicks, *held, time, number)
                else {
                    return;
                };
                match kind {
                    NSEventType::LeftMouseDown => page.mouseDown(&event),
                    NSEventType::LeftMouseUp => page.mouseUp(&event),
                    NSEventType::LeftMouseDragged => page.mouseDragged(&event),
                    // The engine would open the system's own menu here, on a real screen (`SPEC-0396` behaviour 12).
                    NSEventType::RightMouseDown
                    | NSEventType::RightMouseUp
                    | NSEventType::RightMouseDragged => {}
                    NSEventType::OtherMouseDown => page.otherMouseDown(&event),
                    NSEventType::OtherMouseUp => page.otherMouseUp(&event),
                    NSEventType::OtherMouseDragged => page.otherMouseDragged(&event),
                    _ => moved(&page, &event),
                }
            }
            ToHelper::Wheel { at, by, held } => {
                if let Some(event) = input::wheel(place(at), *by, *held) {
                    page.scrollWheel(&event);
                }
            }
            ToHelper::Key {
                down,
                text,
                bare,
                code,
                again,
                held,
            } => {
                let event = input::key(*down, (text, bare), *code, *again, *held, time, number);
                match event {
                    // A chord takes the way it has in a program with menus.
                    Some(event) if *down && held.command => {
                        page.performKeyEquivalent(&event);
                    }
                    Some(event) if *down => page.keyDown(&event),
                    Some(event) => page.keyUp(&event),
                    None => {}
                }
            }
            // SAFETY: the engine's view is the system's text input client; both are its public calls with their own types.
            ToHelper::Compose { text } => unsafe {
                let whole = NSRange::new(text.encode_utf16().count(), 0);
                let _: () = msg_send![&*page, setMarkedText: &*NSString::from_str(text),
                    selectedRange: whole, replacementRange: NOWHERE];
                if text.is_empty() {
                    let _: () = msg_send![&*page, unmarkText];
                }
            },
            // SAFETY: as above.
            ToHelper::Commit { text } => unsafe {
                let _: () = msg_send![&*page, insertText: &*NSString::from_str(text),
                    replacementRange: NOWHERE];
            },
            _ => {}
        }
    }

    /// Exchanges the named style sheets, in a script world the page cannot reach (behaviour 17); when the page itself has
    /// no link to every one of them, it is loaded again.
    pub fn exchange_styles(&self, addresses: &[String]) {
        let Ok(names) = serde_json::to_string(addresses) else {
            return self.reload();
        };
        let script = format!(
            "(()=>{{const bare=a=>a.split(/[?#]/)[0],all=[...document.querySelectorAll('link[rel~=stylesheet]')],\
found={names}.map(n=>all.filter(l=>bare(l.href)===bare(n)));if(found.some(f=>!f.length))return false;\
for(const l of found.flat()){{const n=l.cloneNode();n.href=bare(l.href)+'?ferris-renew='+Date.now();\
n.onload=n.onerror=()=>l.remove();l.after(n)}}return true}})()"
        );
        let view = self.view.webview();
        let again = view.clone();
        let done = RcBlock::new(move |answer: *mut AnyObject, _: *mut NSError| {
            // SAFETY: the engine hands over an object or null; `true` arrives as a number.
            let yes = !answer.is_null() && unsafe { msg_send![answer, boolValue] };
            if !yes {
                // SAFETY: the engine calls back on the main thread.
                unsafe { again.reload() };
            }
        });
        // SAFETY: on the main thread; the script holds nothing of the page but its addresses.
        unsafe {
            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &NSString::from_str(&script),
                None,
                &WKContentWorld::defaultClientWorld(self.mtm),
                Some(&done),
            );
        }
    }

    /// Asks for a picture; it stands in `fresh` when `busy` is false again.
    pub fn picture(&self, busy: Rc<Cell<bool>>, fresh: Rc<RefCell<Option<Pixels>>>) {
        let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            // SAFETY: the engine hands over an image or null, valid during the call.
            if let Some(pixels) = unsafe { image.as_ref() }.and_then(pixels) {
                *fresh.borrow_mut() = Some(pixels);
            }
            busy.set(false);
        });
        // SAFETY: on the main thread, with a block of the declared type.
        unsafe {
            let how = WKSnapshotConfiguration::new(self.mtm);
            how.setAfterScreenUpdates(false);
            // Two pixels a point are too much for one message at the largest sizes: then one.
            let size = self.view.webview().frame().size;
            if size.width * size.height * 16. > f64::from(MAX_BODY) {
                how.setSnapshotWidth(Some(&NSNumber::new_f64(size.width / 2.)));
            }
            self.view
                .webview()
                .takeSnapshotWithConfiguration_completionHandler(Some(&how), &done);
        }
    }
}

fn bounds(width: f64, height: f64) -> Rect {
    Rect {
        position: dpi::LogicalPosition::new(0., 0.).into(),
        size: dpi::LogicalSize::new(width, height).into(),
    }
}

/// The image as rows of blue, green, red, alpha without gaps.
fn pixels(image: &NSImage) -> Option<Pixels> {
    // SAFETY: no rectangle, context or hints: the image's own size.
    let image = unsafe { image.CGImageForProposedRect_context_hints(null_mut(), None, None) }?;
    let (width, height) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    let mut bytes = vec![0u8; width.checked_mul(height)?.checked_mul(4)?];
    let space = CGColorSpace::new_device_rgb()?;
    // Alpha first and premultiplied, 32 bits little endian.
    const LAYOUT: u32 = 2 | (2 << 12);
    // SAFETY: `bytes` holds `height` rows of `width * 4` bytes and outlives the context, which ends in this function.
    let context = unsafe {
        CGBitmapContextCreate(
            bytes.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            LAYOUT,
        )
    }?;
    let size = NSSize::new(width as f64, height as f64);
    CGContext::draw_image(
        Some(&context),
        NSRect::new(NSPoint::new(0., 0.), size),
        Some(&image),
    );
    drop(context);
    Some(Pixels {
        width,
        height,
        bytes,
    })
}

/// Hands the page's requests to the IDE. The binding wants a handler any thread may call, but the engine calls it on the
/// main thread; the marker proves it again at every call.
struct Asked(Rc<Open>, MainThreadMarker);

// SAFETY: `ask` refuses to touch the `Rc` on any thread but the main one, and the view that owns the handler is dropped there.
unsafe impl Send for Asked {}
// SAFETY: as above.
unsafe impl Sync for Asked {}

impl Asked {
    fn ask(&self, request: &http::Request<Vec<u8>>, to: wry::RequestAsyncResponder) {
        if MainThreadMarker::new() != Some(self.1) {
            return respond(to, 404, &[], Vec::new());
        }
        let address = request.uri().to_string();
        let mut waiting = self.0.waiting.borrow_mut();
        let fields: usize = request
            .headers()
            .iter()
            .map(|(n, v)| n.as_str().len() + v.len())
            .sum();
        if waiting.len() >= MAX_OPEN || address.len() > MAX_ADDRESS || fields > MAX_FIELDS {
            refused("too many requests", &address);
            return respond(to, 404, &[], Vec::new());
        }
        let id = self.0.next.get();
        self.0.next.set(id + 1);
        waiting.insert(id, to);
        let ask = FromHelper::Ask {
            id,
            method: request.method().to_string(),
            address,
            headers: request
                .headers()
                .iter()
                .filter_map(|(n, v)| Some((n.to_string(), v.to_str().ok()?.to_owned())))
                .collect(),
        };
        let body = request.body();
        let fits = body.len() <= MAX_BODY as usize;
        say(&ask, if fits { body } else { &[] });
    }
}
