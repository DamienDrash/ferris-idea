//! Where the bars, rails, code and controls of the mobile IDE stand (`SPEC-0382` behaviours 16 to 21,
//! 50 and 51). The app hands over its window and what is open; `SwiftUI` and Compose draw the answer, so
//! both apps look and turn alike. Pure functions; every length is in points (iOS) or dp (Android).

/// Width of the icon a control draws; it must lie on the glass, clear of the round corners.
const MARK: f64 = 20.0;
/// Clearance between the cut-out and a control.
const CUT_GAP: f64 = 4.0;
/// What the edge without a cut-out keeps for the corners while typing on a turned phone.
const CORNER_EDGE: f64 = 24.0;
/// The room time and battery need in the middle of a rail.
const CLOCK: f64 = 64.0;
/// The least width of the row of tabs beside the texts of the top row.
const TABS_MIN: f64 = 96.0;
/// A tool window beside the code on a turned phone: least and largest width it opens with.
const TOOL_WIDTH: (f64, f64) = (264.0, 340.0);
/// What a dragged tool window leaves the code.
const CODE_MIN: f64 = 240.0;
/// What a tool window leaves the editor of a foldable or tablet.
const EDITOR_MIN: f64 = 320.0;
/// The connection's width where there is room: the host's name and the latency.
const CONNECTION: f64 = 240.0;
/// The width of line and column.
const POSITION: f64 = 84.0;

/// The platform: it decides the finger size and who hides the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FramePlatform {
    /// 44 points.
    Ios,
    /// 48 dp.
    Android,
}

/// A rectangle, from the upper left corner of the window.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
#[allow(missing_docs)]
pub struct FrameRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl FrameRect {
    fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    fn right(self) -> f64 {
        self.x + self.width
    }

    fn bottom(self) -> f64 {
        self.y + self.height
    }
}

/// The safe-area insets, without the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Default, uniffi::Record)]
#[allow(missing_docs)]
pub struct FrameInsets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What the platform knows of the app's window (behaviour 50).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FrameWindow {
    /// iOS or Android.
    pub platform: FramePlatform,
    /// Width of the window.
    pub width: f64,
    /// Height of the window, the keyboard included.
    pub height: f64,
    /// The safe-area insets.
    pub safe: FrameInsets,
    /// The island, notch or camera hole; its place tells the side.
    pub cutout: Option<FrameRect>,
    /// Radius of the glass at the window's corners, 0 where the window does not reach them.
    pub corner_radius: f64,
    /// The home indicator or gesture handle, also while it hides itself.
    pub indicator: Option<FrameRect>,
    /// What the soft keyboard covers from the lower edge; 0 without one.
    pub keyboard_height: f64,
    /// Touch; `false` with trackpad and hardware keyboard.
    pub finger: bool,
    /// Text size, 1 at the default.
    pub text_scale: f64,
}

/// The size classes of behaviour 17.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SizeClass {
    /// The turned phone.
    Short,
    /// A phone, a closed foldable, a narrow split.
    Compact,
    /// An open foldable, a tablet upright.
    Medium,
    /// A tablet across.
    Expanded,
}

/// What has the focus: the target of the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FrameFocus {
    /// The editor, or a field that belongs to it (find, rename).
    Code,
    /// A field in the open tool window.
    ToolField,
    /// The terminal in the open tool window.
    Terminal,
}

/// How much room the open tool window has in the classes with one tool window.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum ToolSize {
    /// Folded to its title row (`Compact`; elsewhere as `Beside`).
    Line,
    /// Half the height (`Compact`) or beside the code (`Short`).
    Beside {
        /// The width the person dragged it to, for `Short`.
        width: Option<f64>,
    },
    /// The whole place of the code.
    Whole,
}

/// What is open, and what the app can do.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FrameWork {
    /// The keyboard's target.
    pub focus: FrameFocus,
    /// The open tool window. The docks of `Medium` and `Expanded` are not placed here (slice 17).
    pub tool: Option<ToolSize>,
    /// The strip has something to offer beyond its state at rest (behaviour 23).
    pub strip_offers: bool,
    /// A debug session stands.
    pub debugging: bool,
    /// The project lies on this device (Lite).
    pub lite: bool,
    /// The controls whose action the app has; any other is not offered.
    pub wired: Vec<FrameControl>,
}

/// A control with a place of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
#[allow(missing_docs)]
pub enum FrameControl {
    /// The project's name; on a narrow row its icon.
    ProjectName,
    Branch,
    /// The open files.
    Tabs,
    Connection,
    /// Line and column of the caret.
    Position,
    /// Problems and what runs (behaviour 20).
    StateCell,
    /// The menu with everything that has no place of its own.
    More,
    Keyboard,
    Undo,
    Redo,
    /// The key that opens the field; in the command bar the field itself.
    Search,
    Run,
    Configuration,
    Debug,
    Stop,
    HideKeyboard,
    Escape,
    Tab,
    CaretLeft,
    CaretRight,
    ToolProject,
    ToolCommit,
    ToolAgents,
    ToolTerminal,
    ToolRun,
    ToolDebug,
    ToolDatabase,
    ToolFind,
    ToolProblems,
    /// The list of all other tool windows.
    MoreTools,
}

/// The bars and rails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum FrameBar {
    /// Project and branch above the tabs.
    Header,
    /// The row of tabs.
    TabRow,
    /// The one row of a turned phone.
    TopRow,
    /// Tool windows, or while typing on a turned phone Hide and its neighbours.
    LeftRail,
    /// The commands of a turned phone.
    RightRail,
    /// What can be done at the caret.
    Strip,
    /// Code keys: over the keyboard, on a turned phone two rows under the strip.
    KeyRow,
    /// Run, Stop, the field, Undo.
    CommandBar,
    /// The tool windows at the lower edge.
    ToolBar,
    /// Connection and place under the strip of an open foldable, with the state cell where a pointer is used.
    StatusBar,
}

/// A control and where it is.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct ControlPlace {
    /// Which one.
    pub control: FrameControl,
    /// Where it takes a touch.
    pub touch: FrameRect,
    /// Where its icon is drawn: the middle of `touch`, moved inward beside a round corner. A
    /// control with text starts it there.
    pub mark: FrameRect,
}

/// A bar, its background and its controls in reading order.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BarPlace {
    /// Which one.
    pub bar: FrameBar,
    /// Its background.
    pub area: FrameRect,
    /// Its controls, from the left or from above. The strip's chips and the code keys are not among
    /// them: they fill what the controls leave of `area`.
    pub controls: Vec<ControlPlace>,
}

/// What the strip says while it has nothing to offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StripRest {
    /// The strip is not there.
    Absent,
    /// The connection with its latency, then line and column.
    ConnectionAndPosition,
    /// Path and scope: the strip's own controls or a status bar show the rest.
    PathAndScope,
}

/// The layout of a project's screen.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ShellFrame {
    /// The size class.
    pub class: SizeClass,
    /// One finger size.
    pub row: f64,
    /// The bars that show, from above and from the left.
    pub bars: Vec<BarPlace>,
    /// The editor below its tabs; `None` while a tool window has its place. In `Medium` and
    /// `Expanded` the docks take their part of it (slice 17).
    pub code: Option<FrameRect>,
    /// The part of `code` the caret may be moved into: clear of the indicator.
    pub caret_area: Option<FrameRect>,
    /// The open tool window with its title row, in `Short` and `Compact`. Where it is as wide as the
    /// middle of a turned phone, its title row ends where `TopRow` begins (the state cell).
    pub tool: Option<FrameRect>,
    /// The tool window shows its title row.
    pub tool_title: bool,
    /// The place for sheets.
    pub sheet: FrameRect,
    /// How many rows of chips the strip has.
    pub chip_rows: u32,
    /// The strip at rest.
    pub strip_rest: StripRest,
    /// Time and battery, which the app draws where the system does not.
    pub clock: Option<FrameRect>,
    /// The app hides the system's status bar.
    pub hides_status_bar: bool,
}

/// The size class of a window (behaviour 17). The keyboard does not change it.
#[uniffi::export]
#[must_use]
pub fn size_class(window: &FrameWindow) -> SizeClass {
    let width = window.width - window.safe.left - window.safe.right;
    let height = window.height - window.safe.top - window.safe.bottom;
    if width < 560.0 {
        SizeClass::Compact
    } else if height < 480.0 {
        SizeClass::Short
    } else if width < 900.0 {
        SizeClass::Medium
    } else {
        SizeClass::Expanded
    }
}

/// The layout for a window and what is open in it.
#[uniffi::export]
#[must_use]
pub fn shell_frame(window: &FrameWindow, work: &FrameWork) -> ShellFrame {
    let plan = Plan {
        window,
        work,
        row: match window.platform {
            FramePlatform::Ios => 44.0,
            FramePlatform::Android => 48.0,
        },
        typing: window.keyboard_height > 0.0,
    };
    match size_class(window) {
        SizeClass::Short => plan.short(),
        class => plan.upright(class),
    }
}

/// How `Medium` and `Expanded` share the place of tabs and code with an open tool window.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct ToolDock {
    /// The tool window with its title row, at the left.
    pub tool: FrameRect,
    /// The row of tabs; `None` under a whole tool window.
    pub tabs: Option<FrameRect>,
    /// The editor below its tabs; `None` under a whole tool window.
    pub code: Option<FrameRect>,
}

/// The dock of a foldable or tablet for its one open tool window, until each side has a dock of its
/// own (slice 17). The editor keeps at least half of the width and never less than 320 (behaviour 17).
/// `None` in `Short` and `Compact`: there `ShellFrame::tool` has the place.
#[uniffi::export]
#[must_use]
pub fn tool_dock(frame: &ShellFrame, size: ToolSize) -> Option<ToolDock> {
    if matches!(frame.class, SizeClass::Short | SizeClass::Compact) {
        return None;
    }
    let tabs = frame.bars.iter().find(|b| b.bar == FrameBar::TabRow)?.area;
    let code = frame.code?;
    let height = code.bottom() - tabs.y;
    if size == ToolSize::Whole {
        return Some(ToolDock {
            tool: FrameRect::new(tabs.x, tabs.y, tabs.width, height),
            tabs: None,
            code: None,
        });
    }
    let most = (tabs.width - (tabs.width / 2.0).max(EDITOR_MIN))
        .max(0.0)
        .floor();
    let width = match size {
        ToolSize::Beside { width: Some(width) } => width.max(TOOL_WIDTH.0),
        _ => (tabs.width * 0.38)
            .round()
            .clamp(TOOL_WIDTH.0, TOOL_WIDTH.1),
    }
    .min(most);
    let beside = |r: FrameRect| Some(FrameRect::new(r.x + width, r.y, r.width - width, r.height));
    Some(ToolDock {
        tool: FrameRect::new(tabs.x, tabs.y, width, height),
        tabs: beside(tabs),
        code: beside(code),
    })
}

struct Plan<'a> {
    window: &'a FrameWindow,
    work: &'a FrameWork,
    row: f64,
    typing: bool,
}

/// The cut-out of a turned phone, seen from its side.
#[derive(Clone, Copy)]
struct Cut {
    left: bool,
    /// How far it reaches from its edge, with the clearance.
    clear: f64,
    top: f64,
    bottom: f64,
}

impl Plan<'_> {
    fn wired(&self, controls: &[FrameControl]) -> Vec<FrameControl> {
        controls
            .iter()
            .copied()
            .filter(|c| self.work.wired.contains(c))
            .collect()
    }

    /// The icon's place in `touch`: its middle, moved inward until the glass holds it whole.
    fn mark(&self, touch: FrameRect) -> FrameRect {
        let y = touch.y + (touch.height - MARK) / 2.0;
        let need = self.corner_inset(y).max(self.corner_inset(y + MARK));
        // A wide control is text: its icon stands at its beginning.
        let width = if touch.width >= 1.5 * self.row {
            self.row
        } else {
            touch.width
        };
        let x = touch.x + (width - MARK) / 2.0;
        let x = x.max(need).min(self.window.width - need - MARK);
        FrameRect::new(x, y, MARK, MARK)
    }

    /// How far the round corners reach into the window at the height `y`.
    fn corner_inset(&self, y: f64) -> f64 {
        let radius = self.window.corner_radius;
        let rise = radius - y.min(self.window.height - y);
        if rise <= 0.0 {
            return 0.0;
        }
        radius - (radius * radius - rise * rise).max(0.0).sqrt()
    }

    fn place(&self, control: FrameControl, touch: FrameRect) -> ControlPlace {
        ControlPlace {
            control,
            touch,
            mark: self.mark(touch),
        }
    }

    /// Controls side by side from `x`, each with its width.
    fn across(&self, area: FrameRect, items: &[(FrameControl, f64)]) -> Vec<ControlPlace> {
        let mut x = area.x;
        items
            .iter()
            .map(|&(control, width)| {
                let touch = FrameRect::new(x, area.y, width, area.height);
                x += width;
                self.place(control, touch)
            })
            .collect()
    }

    /// One finger size each, one below the other.
    fn down(&self, x: f64, y: f64, width: f64, controls: &[FrameControl]) -> Vec<ControlPlace> {
        let mut y = y;
        controls
            .iter()
            .map(|&control| {
                let touch = FrameRect::new(x, y, width, self.row);
                y += self.row;
                self.place(control, touch)
            })
            .collect()
    }

    fn state_cell(&self, right: f64, y: f64, width: f64) -> Vec<ControlPlace> {
        self.wired(&[FrameControl::StateCell])
            .into_iter()
            .map(|c| self.place(c, FrameRect::new(right - width, y, width, self.row)))
            .collect()
    }

    /// The right half of a tablet's one lower row: connection, state cell, line and column, reading and
    /// typing alike. The left half is the path's or the chips'; chips take the connection's place too.
    fn strip_end(&self, area: FrameRect) -> Vec<ControlPlace> {
        use FrameControl as C;
        // Large text widens the cell only as far as the connection keeps its finger size.
        let half = (area.width / 2.0).floor() - POSITION;
        let cell = self.cell_width().min(half - self.row);
        let mut items = vec![(C::StateCell, cell), (C::Position, POSITION)];
        if !self.work.strip_offers {
            items.insert(0, (C::Connection, (half - cell).min(CONNECTION)));
        }
        items.retain(|i| self.work.wired.contains(&i.0));
        let used: f64 = items.iter().map(|i| i.1).sum();
        let end = FrameRect::new(area.right() - used, area.y, used, area.height);
        self.across(end, &items)
    }

    fn cell_width(&self) -> f64 {
        2.0 * self.row * self.window.text_scale.max(1.0)
    }

    // ---- the turned phone -------------------------------------------------------------------

    /// The cut-out if it is at a side, and where the layout begins if it is not.
    fn cut(&self) -> (Option<Cut>, f64) {
        let Some(c) = self.window.cutout else {
            return (None, 0.0);
        };
        let quarter = self.window.width / 4.0;
        let left = c.right() <= quarter;
        if !left && c.x < self.window.width - quarter {
            return (None, c.bottom() + CUT_GAP);
        }
        let clear = CUT_GAP
            + if left {
                c.right()
            } else {
                self.window.width - c.x
            };
        let cut = Cut {
            left,
            clear,
            top: c.y,
            bottom: c.bottom(),
        };
        (Some(cut), 0.0)
    }

    /// Where a column of controls stands beside the cut-out: its width, how far its controls are
    /// moved inward, and whether they stand above and below the cut-out.
    fn column(&self, cut: Option<Cut>, above: f64, below: f64) -> (f64, f64) {
        match cut {
            None => (self.row, 0.0),
            Some(c) if c.top >= above && self.window.height - c.bottom >= below => {
                (self.row.max(c.clear), 0.0)
            }
            Some(c) => (c.clear + self.row, c.clear),
        }
    }

    fn short(&self) -> ShellFrame {
        let (cut, top) = self.cut();
        if self.typing {
            self.short_typing(cut, top)
        } else {
            self.short_reading(cut, top)
        }
    }

    /// A rail with up to three controls above and three below its middle.
    fn rail(
        &self,
        bar: FrameBar,
        cut: Option<Cut>,
        top: f64,
        (mut above, mut below): (Vec<FrameControl>, Vec<FrameControl>),
    ) -> (BarPlace, FrameRect) {
        let (row, height) = (self.row, self.window.height - top);
        // A window lower than its rail: the least needed go; the menus hold them.
        for control in [
            FrameControl::Keyboard,
            FrameControl::ToolTerminal,
            FrameControl::ToolDatabase,
            FrameControl::ToolAgents,
            FrameControl::Undo,
            FrameControl::ToolCommit,
            FrameControl::ToolRun,
            FrameControl::ToolDebug,
            FrameControl::Search,
        ] {
            if count(above.len() + below.len()) * row > height {
                above.retain(|c| *c != control);
                below.retain(|c| *c != control);
            }
        }
        let (up, down) = (count(above.len()) * row, count(below.len()) * row);
        let (width, inward) = self.column(cut, up, down);
        let free = match cut {
            Some(c) if inward == 0.0 => (c.top - up).min(self.window.height - c.bottom - down),
            _ => (height - up - down - CLOCK) / 2.0,
        };
        let pad = free
            .min(8.0 + (self.window.corner_radius - 47.0).max(0.0))
            .max(0.0)
            .floor();
        let left = bar == FrameBar::LeftRail;
        let x = if left { 0.0 } else { self.window.width - width };
        let at = if left { x + inward } else { x };
        let first = top + pad;
        let last = self.window.height - pad - down;
        let mut controls = self.down(at, first, width - inward, &above);
        controls.extend(self.down(at, last, width - inward, &below));
        let place = BarPlace {
            bar,
            area: FrameRect::new(x, top, width, height),
            controls,
        };
        let middle = FrameRect::new(at, first + up, width - inward, last - first - up);
        (place, middle)
    }

    fn short_reading(&self, cut: Option<Cut>, top: f64) -> ShellFrame {
        use FrameControl as C;
        let (row, height) = (self.row, self.window.height);
        let tools = if self.work.lite {
            (
                [C::ToolProject, C::ToolCommit, C::ToolRun],
                [C::ToolDatabase, C::ToolFind, C::MoreTools],
            )
        } else {
            (
                [C::ToolProject, C::ToolCommit, C::ToolAgents],
                [C::ToolTerminal, self.run_window(), C::MoreTools],
            )
        };
        let (left, left_middle) = self.rail(
            FrameBar::LeftRail,
            cut.filter(|c| c.left),
            top,
            (self.wired(&tools.0), self.wired(&tools.1)),
        );
        let (right, right_middle) = self.rail(
            FrameBar::RightRail,
            cut.filter(|c| !c.left),
            top,
            (
                self.wired(&[C::More, C::Keyboard, C::Undo]),
                self.wired(&[C::Search, C::Run, C::Stop]),
            ),
        );
        let clock = if cut.is_some_and(|c| c.left) {
            right_middle
        } else {
            left_middle
        };
        let x = left.area.right();
        let middle = right.area.x - x;
        let strip = self.work.strip_offers;
        let lower = if strip {
            height - self.window.safe.bottom - row
        } else {
            height
        };
        let tool = self.work.tool.map(|size| {
            let width = tool_width(size, middle);
            FrameRect::new(x, top, width, lower - top)
        });
        let whole = tool.is_some_and(|t| t.width >= middle);
        let from = tool.map_or(x, FrameRect::right);
        let top_row = FrameRect::new(from, top, right.area.x - from, row);
        // Under a whole tool window only the state cell stays, at the end of the title row.
        let top_row = if whole {
            let width = self.cell_width().min(middle);
            BarPlace {
                bar: FrameBar::TopRow,
                area: FrameRect::new(right.area.x - width, top, width, row),
                controls: self.state_cell(right.area.x, top, width),
            }
        } else {
            BarPlace {
                bar: FrameBar::TopRow,
                area: top_row,
                controls: self.top_row(top_row, tool.is_some()),
            }
        };
        let code = (!whole)
            .then(|| FrameRect::new(from, top + row, right.area.x - from, lower - top - row));
        let mut bars = vec![top_row, left, right];
        if strip {
            bars.push(BarPlace {
                bar: FrameBar::Strip,
                area: FrameRect::new(x, lower, middle, row),
                controls: Vec::new(),
            });
        }
        let clear = self.side_clearance(cut);
        ShellFrame {
            sheet: FrameRect::new(clear, top, self.window.width - 2.0 * clear, height - top),
            tool,
            tool_title: tool.is_some(),
            chip_rows: u32::from(strip),
            strip_rest: StripRest::Absent,
            clock: (clock.height >= CLOCK).then_some(clock),
            ..self.answer(SizeClass::Short, bars, code)
        }
    }

    fn side_clearance(&self, cut: Option<Cut>) -> f64 {
        cut.map_or(40.0, |c| c.clear.max(40.0))
    }

    /// Project, branch, tabs, connection, place of the caret, state. What does not fit goes, the
    /// names first; the state cell always stays at the right end.
    fn top_row(&self, area: FrameRect, tight: bool) -> Vec<ControlPlace> {
        use FrameControl as C;
        let scale = self.window.text_scale.max(1.0);
        let small = [(C::ProjectName, self.row), (C::Branch, self.row)];
        let named = [(C::ProjectName, 132.0 * scale), (C::Branch, 112.0 * scale)];
        let state = (C::StateCell, self.cell_width());
        let (connection, position) = ((C::Connection, 84.0 * scale), (C::Position, 64.0 * scale));
        let options = [
            (named, vec![connection, position, state]),
            (small, vec![connection, position, state]),
            (small, vec![connection, state]),
            (small, vec![state]),
        ];
        let from = usize::from(tight || scale > 1.0);
        let mut chosen = Vec::new();
        for (names, texts) in &options[from..] {
            let keep = |item: &&(C, f64)| self.work.wired.contains(&item.0);
            let names: Vec<_> = names.iter().filter(keep).copied().collect();
            let texts: Vec<_> = texts.iter().filter(keep).copied().collect();
            let rest = area.width - names.iter().chain(&texts).map(|i| i.1).sum::<f64>();
            chosen = names;
            // The tabs' place is kept without tabs too: nothing moves when a file opens.
            chosen.push((C::Tabs, rest));
            chosen.extend(texts);
            if rest >= TABS_MIN {
                break;
            }
        }
        let mut places = self.across(area, &chosen);
        places.retain(|p| self.work.wired.contains(&p.control));
        places
    }

    fn short_typing(&self, cut: Option<Cut>, top: f64) -> ShellFrame {
        use FrameControl as C;
        let (row, width) = (self.row, self.window.width);
        let lower = self.window.height - self.window.keyboard_height;
        let height = lower - top;
        let mut keys = self.wired(match self.work.focus {
            FrameFocus::Code => &[C::HideKeyboard, C::Undo, C::Redo],
            FrameFocus::Terminal => &[C::HideKeyboard, C::Escape, C::Tab],
            FrameFocus::ToolField => &[C::HideKeyboard, C::CaretLeft, C::CaretRight],
        });
        while keys.len() > 1 && count(keys.len()) * row > height {
            keys.pop();
        }
        let tall = count(keys.len()) * row;
        // Only what stands beside the keys counts: the keyboard covers the rest of the edge.
        let left_cut = cut.filter(|c| c.left && c.top < lower);
        let (left, inward) = self.column(left_cut, tall, 0.0);
        let room = left_cut.map_or(height - tall, |c| c.top - tall);
        let pad = if inward == 0.0 {
            room.clamp(0.0, 8.0).floor()
        } else {
            0.0
        };
        let right = cut
            .filter(|c| !c.left && c.top < lower)
            .map_or(0.0, |c| c.clear)
            .max(CORNER_EDGE)
            .max(self.corner_inset((row - MARK) / 2.0));
        let strip_width = 4.0 * row;
        let strip_x = width - right - strip_width;
        // Two rows are the code keys'.
        let chip_rows = match height / row {
            n if n >= 5.0 => 3,
            n if n >= 4.0 => 2,
            _ => 1,
        };
        let chips = FrameRect::new(strip_x, top, strip_width, f64::from(chip_rows) * row);
        let bars = vec![
            BarPlace {
                bar: FrameBar::LeftRail,
                area: FrameRect::new(0.0, top, left, height),
                controls: self.down(inward, top + pad, left - inward, &keys),
            },
            BarPlace {
                bar: FrameBar::Strip,
                area: chips,
                controls: self.state_cell(chips.right(), chips.bottom() - row, row),
            },
            BarPlace {
                bar: FrameBar::KeyRow,
                area: FrameRect::new(strip_x, chips.bottom(), strip_width, lower - chips.bottom()),
                controls: Vec::new(),
            },
        ];
        let middle = FrameRect::new(left, top, strip_x - left, height);
        let in_tool = self.types_in_tool();
        ShellFrame {
            sheet: FrameRect::new(left, top, width - right - left, height),
            tool: in_tool.then_some(middle),
            tool_title: in_tool && self.work.focus != FrameFocus::Terminal,
            chip_rows,
            strip_rest: StripRest::ConnectionAndPosition,
            ..self.answer(SizeClass::Short, bars, (!in_tool).then_some(middle))
        }
    }

    /// While one types in a tool window it has the place of the code; typing in the code hides it.
    fn types_in_tool(&self) -> bool {
        self.typing && self.work.tool.is_some() && self.work.focus != FrameFocus::Code
    }

    /// While a debug session stands its window has the place of Run.
    fn run_window(&self) -> FrameControl {
        if self.work.debugging {
            FrameControl::ToolDebug
        } else {
            FrameControl::ToolRun
        }
    }

    // ---- phone upright, foldable, tablet ----------------------------------------------------

    fn upright(&self, class: SizeClass) -> ShellFrame {
        use FrameControl as C;
        let (row, window, compact) = (self.row, self.window, class == SizeClass::Compact);
        let x = window.safe.left;
        let width = window.width - x - window.safe.right;
        let hand_held = compact || width < 700.0;
        let line = |y: f64, height: f64| FrameRect::new(x, y, width, height);
        let mut lower = window.height - window.keyboard_height.max(window.safe.bottom);
        let mut bars = Vec::new();

        // From below: what acts.
        let strip = compact || window.finger;
        if self.typing {
            lower -= row;
            bars.push(BarPlace {
                bar: FrameBar::KeyRow,
                area: line(lower, row),
                controls: self.across(line(lower, row), &self.squares(&[C::HideKeyboard])),
            });
        } else if compact {
            let height = row.max(52.0);
            lower -= height;
            bars.push(self.tool_bar(line(lower, height)));
            lower -= row + 6.0;
            bars.push(self.command_bar(line(lower, row + 6.0)));
        } else if hand_held || !strip {
            // From 700 wide the strip holds everything: one row, not two.
            let height = if window.finger { row } else { 26.0 };
            lower -= height;
            bars.push(self.status_bar(line(lower, height), !strip));
        }
        if strip {
            let mut area = line(lower - row, row);
            if hand_held && !compact && !self.typing {
                area = line(lower - row - 6.0, row + 6.0);
                let commands = FrameRect::new(x, area.y, 360.0, area.height);
                bars.push(self.command_bar(commands));
                area = FrameRect::new(x + 360.0, area.y, width - 360.0, area.height);
            }
            lower = area.y;
            bars.push(BarPlace {
                bar: FrameBar::Strip,
                area,
                controls: if hand_held {
                    let cell = self.cell_width().min(area.width / 2.0);
                    self.state_cell(area.right(), area.y, cell)
                } else {
                    self.strip_end(area)
                },
            });
        }

        // From above: what is read.
        let mut top = window.safe.top;
        bars.push(self.header(line(top, row), hand_held));
        top += row;
        let mut middle = FrameRect::new(x, top, width, lower - top);
        if !compact {
            let rail = FrameRect::new(x, top, row + 12.0, middle.height);
            bars.push(self.tool_rail(rail));
            middle = FrameRect::new(rail.right(), top, width - rail.width, middle.height);
        }
        let tool = self.work.tool.filter(|_| compact).and_then(|size| {
            let height = match size {
                _ if self.types_in_tool() => middle.height,
                _ if self.typing => return None,
                ToolSize::Line => row,
                ToolSize::Beside { .. } => (middle.height * 0.47).round(),
                ToolSize::Whole => middle.height,
            };
            Some(FrameRect::new(x, lower - height, width, height))
        });
        let code_height = middle.height - row - tool.map_or(0.0, |t| t.height);
        let code = tool.is_none_or(|t| t.height < middle.height).then(|| {
            let tabs = FrameRect::new(middle.x, middle.y, middle.width, row);
            bars.push(BarPlace {
                bar: FrameBar::TabRow,
                area: tabs,
                controls: self
                    .wired(&[C::Tabs])
                    .into_iter()
                    .map(|c| self.place(c, tabs))
                    .collect(),
            });
            FrameRect::new(middle.x, tabs.bottom(), middle.width, code_height)
        });
        bars.sort_by(|a, b| {
            (a.area.y, a.area.x)
                .partial_cmp(&(b.area.y, b.area.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ShellFrame {
            sheet: line(
                window.safe.top,
                window.height - window.safe.top - window.keyboard_height,
            ),
            tool,
            tool_title: tool.is_some(),
            chip_rows: u32::from(strip),
            strip_rest: match (compact, strip) {
                (true, _) => StripRest::ConnectionAndPosition,
                (_, true) => StripRest::PathAndScope,
                _ => StripRest::Absent,
            },
            ..self.answer(class, bars, code)
        }
    }

    fn squares(&self, controls: &[FrameControl]) -> Vec<(FrameControl, f64)> {
        self.wired(controls)
            .into_iter()
            .map(|c| (c, self.row))
            .collect()
    }

    /// Project and branch share what the keys at the right leave.
    fn header(&self, area: FrameRect, hand_held: bool) -> BarPlace {
        use FrameControl as C;
        let keys: &[C] = if hand_held {
            &[C::More]
        } else {
            &[
                C::Configuration,
                C::Run,
                C::Debug,
                C::Stop,
                C::Search,
                C::More,
            ]
        };
        let mut keys = self.squares(keys);
        if let Some(first) = keys.first_mut().filter(|k| k.0 == C::Configuration) {
            first.1 = 160.0;
        }
        let names = self.wired(&[C::ProjectName, C::Branch]);
        let used: f64 = keys.iter().map(|k| k.1).sum();
        let share = (area.width - used) / count(names.len().max(1));
        let mut controls =
            self.across(area, &names.iter().map(|&c| (c, share)).collect::<Vec<_>>());
        let rest = FrameRect::new(area.right() - used, area.y, used, area.height);
        controls.extend(self.across(rest, &keys));
        BarPlace {
            bar: FrameBar::Header,
            area,
            controls,
        }
    }

    /// Run, configuration, Stop, the field, Undo: the field takes what the keys leave.
    fn command_bar(&self, area: FrameRect) -> BarPlace {
        use FrameControl as C;
        let order = [C::Run, C::Configuration, C::Stop, C::Search, C::Undo];
        let field = area.width - count(self.wired(&order).len().saturating_sub(1)) * self.row;
        let items: Vec<_> = order
            .iter()
            .map(|&c| (c, if c == C::Search { field } else { self.row }))
            .filter(|(c, _)| self.work.wired.contains(c))
            .collect();
        BarPlace {
            bar: FrameBar::CommandBar,
            area,
            controls: self.across(area, &items),
        }
    }

    fn tool_bar(&self, area: FrameRect) -> BarPlace {
        use FrameControl as C;
        let run = self.run_window();
        let order = if self.work.lite {
            vec![C::ToolProject, C::ToolCommit, C::ToolRun, C::ToolDatabase]
        } else {
            vec![
                C::ToolProject,
                C::ToolCommit,
                C::ToolAgents,
                run,
                C::ToolTerminal,
            ]
        };
        let mut shown = self.wired(&order);
        let ends = self.wired(&[C::MoreTools, C::Keyboard]);
        while !shown.is_empty() && count(shown.len() + ends.len()) * self.row > area.width {
            shown.pop();
        }
        shown.extend(ends);
        let each = area.width / count(shown.len().max(1));
        let items: Vec<_> = shown.into_iter().map(|c| (c, each)).collect();
        BarPlace {
            bar: FrameBar::ToolBar,
            area,
            controls: self.across(area, &items),
        }
    }

    /// The tool windows beside a tablet's or an open foldable's code. All stand at the left until the
    /// docks bring the right side (slice 17).
    fn tool_rail(&self, area: FrameRect) -> BarPlace {
        use FrameControl as C;
        let mut shown = self.wired(&[
            C::ToolProject,
            C::ToolCommit,
            C::ToolAgents,
            C::ToolTerminal,
            C::ToolRun,
            C::ToolDebug,
            C::ToolProblems,
            C::ToolFind,
            C::ToolDatabase,
        ]);
        let end = self.wired(&[C::MoreTools]);
        while !shown.is_empty() && count(shown.len() + end.len()) * self.row > area.height {
            shown.pop();
        }
        shown.extend(end);
        BarPlace {
            bar: FrameBar::LeftRail,
            area,
            controls: self.down(area.x + 6.0, area.y, self.row, &shown),
        }
    }

    fn status_bar(&self, area: FrameRect, cell: bool) -> BarPlace {
        use FrameControl as C;
        let mut items = vec![(C::Connection, CONNECTION), (C::Position, POSITION)];
        if cell {
            items.push((C::StateCell, self.cell_width()));
        }
        items.retain(|i| self.work.wired.contains(&i.0));
        let used: f64 = items.iter().skip(1).map(|i| i.1).sum();
        let (first, rest) = items.split_at(items.len().min(1));
        let mut controls = self.across(area, first);
        let end = FrameRect::new(area.right() - used, area.y, used, area.height);
        controls.extend(self.across(end, rest));
        BarPlace {
            bar: FrameBar::StatusBar,
            area,
            controls,
        }
    }

    fn answer(&self, class: SizeClass, bars: Vec<BarPlace>, code: Option<FrameRect>) -> ShellFrame {
        let caret_area = code.map(|c| {
            let limit = match self.window.indicator {
                Some(i) if !self.typing => i.y.min(c.bottom()),
                _ => c.bottom(),
            };
            FrameRect::new(c.x, c.y, c.width, limit - c.y)
        });
        ShellFrame {
            class,
            row: self.row,
            bars,
            code,
            caret_area,
            tool: None,
            tool_title: false,
            sheet: FrameRect::new(0.0, 0.0, 0.0, 0.0),
            chip_rows: 0,
            strip_rest: StripRest::Absent,
            clock: None,
            hides_status_bar: class == SizeClass::Short
                && self.window.platform == FramePlatform::Android,
        }
    }
}

/// The width of a tool window beside the code, `middle` lying between the rails.
fn tool_width(size: ToolSize, middle: f64) -> f64 {
    let most = middle - CODE_MIN;
    match size {
        ToolSize::Whole => middle,
        _ if most < TOOL_WIDTH.0 => middle,
        ToolSize::Beside { width: Some(width) } => width.clamp(TOOL_WIDTH.0, most),
        _ => (middle * 0.42)
            .round()
            .clamp(TOOL_WIDTH.0, TOOL_WIDTH.1)
            .min(most),
    }
}

/// A small count as a length factor.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}
