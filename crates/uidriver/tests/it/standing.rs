//! What the person's next key acts on, which keys choose, and what a client could press itself
//! (`SPEC-0319` v24 behaviour 56i, AK-35), on trees without a window.

use ferris_idea_uidriver::engine::Keys;
use ferris_idea_uidriver::standing::{
    PersonKey, Standing, click_reaches, could_press, marked_since, marks, person_key,
    place_of_keys, place_under, stands_for_itself,
};
use ferris_idea_uidriver::tree::{KeyDoes, KeysAt, Semantics, Tree, TreeBuilder};
use ferris_idea_uidriver::{AxAction, Effect, Grants, KeyPress, Rect, Role, parse_keys};

struct NoActions;

impl Keys for NoActions {
    fn actions_for(&self, _: &KeyPress) -> Vec<String> {
        Vec::new()
    }
}

/// `nodes` in paint order; the focus is in the one at `focus`.
fn tree(nodes: &[(Semantics, Rect)], focus: usize, at: KeysAt) -> Tree {
    let mut b = TreeBuilder::new();
    b.focus_in(focus);
    b.keys_at(at);
    for (node, bounds) in nodes {
        b.push(node.clone(), *bounds, Some(*bounds));
    }
    b.finish(1)
}

fn key(text: &str) -> KeyPress {
    parse_keys(text).unwrap().remove(0)
}

fn list(enter: KeyDoes) -> (Semantics, Rect) {
    let none = KeyDoes::Effects(vec![Effect::None]);
    let list = Semantics::new(Role::Dialog)
        .test_id("keys-list")
        .takes(&["up", "down", "escape", "space"], none)
        .takes(&["enter"], enter);
    (list, Rect::new(0., 0., 200., 200.))
}

fn row(name: &str, y: f32, on: bool) -> (Semantics, Rect) {
    let row = Semantics::new(Role::ListItem).name(name).selected(on);
    (row, Rect::new(0., y, 200., 20.))
}

fn field(value: &str) -> (Semantics, Rect) {
    let field = Semantics::new(Role::TextInput)
        .test_id("field")
        .value(value)
        .effects(&[Effect::None]);
    (field, Rect::new(0., 0., 200., 20.))
}

#[test]
fn another_row_or_value_is_another_choice() {
    let writes = || KeyDoes::Effects(vec![Effect::Write]);
    let on = |first: bool| {
        let rows = [list(writes()), row("a", 20., first), row("b", 40., !first)];
        tree(&rows, 0, KeysAt::Elsewhere)
    };
    assert!(Standing::of(&on(true)).is_some());
    assert_eq!(Standing::of(&on(true)), Standing::of(&on(true)));
    assert_ne!(Standing::of(&on(true)), Standing::of(&on(false)));
    // The line stands below a whole list, in a panel below the marked row.
    assert_eq!(Standing::at(&on(false)), Some(list(writes()).1));
    let panel = Semantics::new(Role::List)
        .test_id("panel")
        .effects(&[Effect::Run]);
    let rows = [
        (panel, Rect::new(0., 0., 200., 200.)),
        row("a", 20., false),
        row("b", 40., true),
    ];
    let panel = tree(&rows, 0, KeysAt::Elsewhere);
    assert_eq!(Standing::at(&panel), Some(row("b", 40., true).1));
    let typed = |v: &str| tree(&[field(v)], 0, KeysAt::Elsewhere);
    assert_ne!(Standing::of(&typed("")), Standing::of(&typed("x")));
    // Nothing described has the focus: nobody can tell.
    assert_eq!(Standing::of(&Tree::empty(1)), None);
    // A list may mark a row that it does not describe; a field says everything.
    assert!(!stands_for_itself(&on(true)));
    assert!(stands_for_itself(&typed("")));
    assert!(click_reaches(&on(true), 10., 190.) && !click_reaches(&on(true), 10., 210.));
    assert!(click_reaches(&Tree::empty(1), 900., 900.), "not known");
}

/// A mark that moves, a tick that is set and a place that opens marked are seen where the keys are not.
#[test]
fn a_mark_that_changed_elsewhere_has_the_name_of_its_place() {
    let writes = || KeyDoes::Effects(vec![Effect::Write]);
    let on = |first: bool| {
        let other = (field("").0.test_id("other"), Rect::new(300., 0., 99., 20.));
        let rows = [list(writes()), row("a", 20., first), row("b", 40., !first)];
        tree(&[rows.as_slice(), &[other]].concat(), 3, KeysAt::Elsewhere)
    };
    let before = marks(&on(true));
    assert_eq!(marked_since(&before, &on(true)), Vec::<String>::new());
    assert_eq!(marked_since(&before, &on(false)), ["keys-list"]);
    let empty = Tree::empty(1);
    assert_eq!(marked_since(&marks(&empty), &on(true)), ["keys-list"]);
    assert_eq!(place_of_keys(&on(true)).as_deref(), Some("other"));
    assert_eq!(
        place_under(&on(true), 9., 25.).as_deref(),
        Some("keys-list")
    );
    assert_eq!(place_under(&on(true), 900., 900.), None);
}

#[test]
fn which_keys_choose_type_and_act() {
    use PersonKey::{Acts, Chooses, Other, Types};
    let popup = tree(&[list(KeyDoes::Unknown)], 0, KeysAt::Elsewhere);
    let panel = Semantics::new(Role::List)
        .test_id("panel")
        .effects(&[Effect::Run])
        .handles_keys(&["enter", "s", "up"]);
    let panel = tree(&[(panel, Rect::new(0., 0., 9., 9.))], 0, KeysAt::Elsewhere);
    let editor = tree(&[], 0, KeysAt::Editor);
    let input = tree(&[field("")], 0, KeysAt::Elsewhere);
    let completion = Semantics::new(Role::MenuItem).test_id("completion-row-0");
    let completion = (completion, Rect::new(0., 0., 9., 9.));
    let completing = tree(&[completion], 7, KeysAt::Editor);
    for (tree, text, types, in_text, does) in [
        (&popup, "enter", false, false, Acts),
        (&popup, "shift-enter", false, false, Acts),
        (&popup, "space", true, false, Acts),
        (&popup, "backspace", false, false, Acts),
        // A field in the dialog that describes nothing.
        (&popup, "backspace", false, true, Types),
        (&popup, "enter", false, true, Acts),
        (&popup, "a", true, false, Types),
        (&popup, "escape", false, false, Other),
        (&popup, "cmd-s", false, false, Other),
        (&panel, "s", true, false, Acts),
        (&panel, "s", true, true, Types),
        (&panel, "up", false, false, Chooses),
        (&input, "enter", false, true, Acts),
        (&input, "space", true, true, Types),
        (&input, "tab", false, true, Chooses),
        (&editor, "enter", false, true, Types),
        (&editor, "cmd-enter", false, true, Acts),
        (&completing, "enter", false, true, Acts),
    ] {
        let is = person_key(Some(tree), &key(text), types, in_text);
        assert_eq!(is, does, "{text}, types {types}, in a field {in_text}");
    }
    assert_eq!(person_key(None, &key("enter"), false, false), Acts);
}

#[test]
fn what_a_client_could_press_itself_is_its_own_rule() {
    let enter = key("enter");
    let could = |does: KeyDoes, rights: &[&str]| {
        let tree = tree(&[list(does)], 0, KeysAt::Elsewhere);
        could_press(&tree, &enter, &Grants::of(rights), &NoActions)
    };
    let writes = || KeyDoes::Effects(vec![Effect::Write]);
    assert!(!could(writes(), &["ui"]));
    assert!(could(writes(), &["ui", "write"]));
    assert!(could(KeyDoes::Effects(vec![Effect::None]), &["ui"]));
    for never in [
        KeyDoes::Unknown,
        KeyDoes::Reserved(ferris_idea_uidriver::tree::Reserved::Decision),
        KeyDoes::Effects(vec![Effect::Trust]),
    ] {
        assert!(!could(never, &["ui", "write", "trust"]));
    }
    // Nobody says what the key does there.
    let bare = tree(&[], 0, KeysAt::Elsewhere);
    assert!(!could_press(
        &bare,
        &enter,
        &Grants::of(&["ui", "write"]),
        &NoActions
    ));
    // A question for the person has its own rules.
    let question = Semantics::new(Role::AlertDialog)
        .test_id("question")
        .modal()
        .reserved(ferris_idea_uidriver::tree::Reserved::Decision)
        .action(AxAction::Click);
    let question = tree(
        &[(question, Rect::new(0., 0., 9., 9.))],
        0,
        KeysAt::Elsewhere,
    );
    assert!(could_press(
        &question,
        &enter,
        &Grants::of(&["ui"]),
        &NoActions
    ));
}
