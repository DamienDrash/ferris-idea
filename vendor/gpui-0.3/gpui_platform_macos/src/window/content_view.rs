// Ferris IDEA change 23 (see FERRIS_IDEA.md, SPEC-0319 v17 behaviour 45b): the window's content view,
// a class of its own that answers for accessibility from the start.
//
// `accesskit_macos::SubclassingAdapter` gives the content view another class when the window has its
// accessibility and the old one back when the window goes. Key-value observing finds an observer by
// the class the object had when the observer came. AppKit's Touch Bar finder observes every responder
// of the window in front, so on a Mac with a Touch Bar its `removeObserver:` threw, and the
// application ended. The class of this view never changes.
use accesskit_macos::{Adapter, QueuedEvents};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect};
use std::{cell::RefCell, ffi::c_void, rc::Rc};

struct Connected {
    adapter: Adapter,
    activation_handler: Box<dyn accesskit::ActivationHandler>,
}

/// The link of a window to assistive technology, shared by its state and its content view; empty
/// before the window has it and after the window is gone.
#[derive(Clone, Default)]
pub(super) struct Accessibility(Rc<RefCell<Option<Connected>>>);

impl Accessibility {
    /// # Safety
    ///
    /// `window` must be a live window whose content view shares this link.
    pub(super) unsafe fn connect(
        &self,
        window: *mut AnyObject,
        activation_handler: impl accesskit::ActivationHandler + 'static,
        action_handler: impl accesskit::ActionHandler + 'static,
    ) {
        // SAFETY: the caller guarantees the window; its content view is a live `NSView`, which the
        // adapter holds weakly.
        let adapter = unsafe {
            let content_view: *mut c_void = {
                let view: *mut AnyObject = msg_send![window, contentView];
                view.cast()
            };
            Adapter::new(content_view, false, action_handler)
        };
        *self.0.borrow_mut() = Some(Connected {
            adapter,
            activation_handler: Box::new(activation_handler),
        });
    }

    pub(super) fn disconnect(&self) {
        let connected = self.0.borrow_mut().take();
        drop(connected);
    }

    /// The events to raise once the window state is unlocked.
    pub(super) fn update(
        &self,
        update: impl FnOnce(&mut Adapter) -> Option<QueuedEvents>,
    ) -> Option<QueuedEvents> {
        self.0
            .borrow_mut()
            .as_mut()
            .and_then(|connected| update(&mut connected.adapter))
    }

    fn ask<R>(
        &self,
        question: impl FnOnce(&mut Adapter, &mut dyn accesskit::ActivationHandler) -> *mut R,
    ) -> Option<*mut AnyObject> {
        let mut connected = self.0.borrow_mut();
        let Connected {
            adapter,
            activation_handler,
        } = connected.as_mut()?;
        Some(question(adapter, &mut **activation_handler).cast())
    }
}

define_class!(
    // SAFETY: `NSView` may be subclassed, and `ContentView` does not implement `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "GPUIContentView"]
    #[ivars = Accessibility]
    pub(super) struct ContentView;

    impl ContentView {
        #[unsafe(method(accessibilityChildren))]
        fn accessibility_children(&self) -> *mut AnyObject {
            self.ivars()
                .ask(|adapter, handler| adapter.view_children(handler))
                // SAFETY: the superclass has the method, with this signature.
                .unwrap_or_else(|| unsafe { msg_send![super(self), accessibilityChildren] })
        }

        #[unsafe(method(accessibilityFocusedUIElement))]
        fn accessibility_focused_element(&self) -> *mut AnyObject {
            self.ivars()
                .ask(|adapter, handler| adapter.focus(handler))
                // SAFETY: as above.
                .unwrap_or_else(|| unsafe { msg_send![super(self), accessibilityFocusedUIElement] })
        }

        #[unsafe(method(accessibilityHitTest:))]
        fn accessibility_hit_test(&self, point: NSPoint) -> *mut AnyObject {
            // The adapter is built with an older objc2, whose point is another type.
            let at = accesskit_macos::NSPoint::new(point.x, point.y);
            self.ivars()
                .ask(|adapter, handler| adapter.hit_test(at, handler))
                // SAFETY: as above.
                .unwrap_or_else(|| unsafe { msg_send![super(self), accessibilityHitTest: point] })
        }
    }
);

impl ContentView {
    pub(super) fn new(
        marker: MainThreadMarker,
        frame: NSRect,
        accessibility: Accessibility,
    ) -> Retained<Self> {
        let this = Self::alloc(marker).set_ivars(accessibility);
        // SAFETY: the designated initializer of `NSView`.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}
