#!/usr/bin/env python3
"""SPEC-0319 AK-13: the accessibility tree macOS shows against the UI driver's tree.

usage: ax-conformance.py [--background] <ferris-idea program> <empty output folder>

Starts the program twice with a settings folder and a project of its own and compares the two trees
in three states: a project nobody trusted (safe-mode banner, Project tree; the question whether to
trust it is macOS' own sheet and stays unanswered), then in a trusted one Settings and the context
menu of a file. (The Delete question is macOS' own alert here; the drawn one of the self-test is
compared in crates/workbench/tests/screen_reader.rs.) macOS' tree is read from outside
(scripts/ax-tree.swift), the driver's with `ferris-idea drive snapshot`. Every shown element with a test id has to have the same name, role and
press action on both sides; what only the person may answer must offer no press (behaviour 45a), and
macOS may show no test id the driver does not know. Bare marks (a generic container with a test id
and no name, role or action) are counted, not compared: they tell a reader nothing, and the
toolkit's library leaves them out. The only input goes through the driver, into the window of the
test. `--background` starts the window minimized and not activated (behaviour 55).
Exit code 0: they agree; 1: they differ (differences.txt); 2: not compared.
"""
import collections, json, os, pathlib, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
GROUP, FIELD = 'AXGroup', 'AXTextField'
# What accesskit_macos makes of a role (`ns_role` in its node.rs). A role without a line here is a
# difference, so a new one is added on purpose.
ROLES = {'alertdialog': 'AXWindow', 'button': 'AXButton', 'cell': 'AXCell', 'checkbox': 'AXCheckBox',
         'columnheader': 'AXCell', 'combobox': 'AXPopUpButton', 'dialog': 'AXWindow', 'group': GROUP,
         'heading': GROUP, 'image': 'AXImage', 'label': 'AXStaticText', 'link': 'AXLink', 'list': 'AXList',
         'listbox': 'AXList', 'listitem': GROUP, 'menu': 'AXMenu', 'menuitem': 'AXMenuItem',
         'multilinetextinput': 'AXTextArea', 'passwordinput': FIELD, 'radiobutton': 'AXRadioButton',
         'region': GROUP, 'row': 'AXRow', 'scrollbar': 'AXScrollBar', 'searchinput': FIELD,
         'splitter': 'AXSplitter', 'status': GROUP,
         'tab': 'AXRadioButton', 'table': 'AXTable', 'textinput': FIELD, 'treeitem': 'AXRow'}
# Elements each state has to show, so that an empty window compares nothing by mistake.
PLACES = {'untrusted project': ['safe-mode-banner', 'trust-project', 'project-row-a.txt'],
          'Settings': ['settings-close', 'settings-search'],
          'context menu': ['project-row-b.txt']}


def flat(nodes):
    for n in nodes:
        yield n
        yield from flat(n.get('children') or [])


def ours(macos):
    """The elements of the window without macOS' own sheets."""
    sheet = None
    for m in macos:
        if sheet is not None and m['depth'] > sheet:
            continue
        sheet = m['depth'] if m.get('role') == 'AXSheet' else None
        if sheet is None:
            yield m


def bare(e):
    return e['role'] == 'genericcontainer' and not e.get('name') and not e.get('actions')


def held(e):
    return bool(e.get('reserved')) or 'trust' in (e.get('effects') or [])


def role_of(e):
    toggled = {'checked', 'unchecked'} & set(e.get('states', []))
    return 'AXCheckBox' if e['role'] == 'button' and toggled else ROLES.get(e['role'])


def compare(driver, macos):
    """The differences, and how many elements were compared."""
    there, compared, differ = collections.defaultdict(list), 0, []
    for m in ours(macos):
        if 'id' in m:
            there[m['id']].append(m)
    known = {e['test_id'] for e in driver if e.get('test_id')}
    for e in driver:
        if not e.get('test_id') or 'hidden' in e.get('states', []) or bare(e):
            continue
        compared += 1
        wanted = role_of(e)
        press = 'click' in e.get('actions', []) and not held(e) and 'disabled' not in e.get('states', [])
        said = [(m.get('role'), 'AXPress' in m.get('actions', [])) for m in there[e['test_id']]
                if e.get('name') in (None, m.get('title'), m.get('description'), m.get('value'))]
        if wanted is None or (wanted, press) not in said:
            differ.append(f'{e["test_id"]}: driver {e["role"]} {e.get("name")!r} press {press}, wanted {wanted}; '
                          f'macOS {there[e["test_id"]] or "does not show it"}')
    differ += [f'{i}: only macOS has it' for i in there if i not in known]
    return differ, compared


def window(program, out, background, trusted, looks):
    """Starts the program on a new project and returns the differences `looks` finds."""
    out.mkdir(parents=True)
    project, config = out / 'project', out / 'settings'
    project.mkdir()
    config.mkdir()
    (project / 'a.txt').write_text('one\ntwo\n')
    (project / 'b.txt').write_text('three\n')
    (config / 'settings.toml').write_text('[mcp]\nhttp = true\n\n[ui.driver]\nexternal = true\n')
    (config / 'agent-permissions.toml').write_text(
        f'[[workspace]]\npath = {json.dumps(str(project.resolve()))}\nallow = ["ui"]\n')
    env = dict(os.environ, FERRIS_IDEA_CONFIG_DIR=str(config), FERRIS_IDEA_NO_TAKEOVER='1')
    env.pop('FERRIS_IDEA_TRUST_PROJECTS', None)
    if trusted:
        env['FERRIS_IDEA_TRUST_PROJECTS'] = str(project.resolve())
    if background:
        env['FERRIS_IDEA_UI_BACKGROUND'] = '1'
    with open(out / 'app.log', 'wb') as log:
        app = subprocess.Popen([program, 'ui', str(project)], stdin=subprocess.DEVNULL, stdout=log,
                               stderr=log, env=env, start_new_session=True)

    def drive(*args):
        done = subprocess.run([program, 'drive', '--project', str(project), '--json', *args],
                              capture_output=True, text=True, env=env, timeout=60)
        if done.returncode:
            raise RuntimeError(f'drive {args}: {done.stdout}{done.stderr}')
        return json.loads(done.stdout)

    def nodes():
        found = drive('snapshot')
        if found['truncated']:
            raise RuntimeError(f'{found["truncated"]} nodes were left out')
        return list(flat(found['nodes']))

    def look(place):
        """Both trees of one state; the driver's before and after, so that nothing changed between."""
        name = place.replace(' ', '-').lower()
        for _ in range(5):
            before = nodes()
            seen = subprocess.run(['swift', str(HERE / 'ax-tree.swift'), str(app.pid)],
                                  capture_output=True, text=True, timeout=300)
            if seen.returncode:
                raise RuntimeError(seen.stderr)
            # The first question switches the tree on; it comes with the window's next frame, which an
            # idle minimized window draws only when something asks for it.
            macos = [json.loads(line) for line in seen.stdout.splitlines()]
            if nodes() == before and any('id' in m for m in ours(macos)):
                break
        else:
            raise RuntimeError(f'{place}: the window does not come to rest, or macOS gets no tree')
        (out / f'{name}.macos.jsonl').write_text(seen.stdout)
        (out / f'{name}.driver.json').write_text(json.dumps(
            [{k: v for k, v in e.items() if k != 'children'} for e in before], indent=1))
        ids = {e.get('test_id') for e in before}
        missing = [i for i in PLACES[place] if i not in ids]
        if missing:
            raise RuntimeError(f'{place}: the driver does not see {missing}')
        differ, compared = compare(before, macos)
        marks = sum(bare(e) for e in before)
        print(f'{place}: compared {compared} elements ({marks} bare marks left out), {len(differ)} differences')
        return [f'{place}: {d}' for d in differ]

    try:
        for _ in range(60):
            time.sleep(1)
            if app.poll() is not None:
                raise RuntimeError('the program ended')
            try:
                drive('status')
                break
            except RuntimeError:
                pass
        drive('find', 'id=project-row-b.txt', '--wait')
        differ = looks(drive, look)
        return differ
    finally:
        app.terminate()
        app.wait(20)


def main(program, out, background):
    def dialogs(drive, look):
        drive('settings', 'keymap')
        drive('find', 'id=settings-search', '--wait')
        differ = look('Settings')
        drive('settings', 'close')
        drive('context-click', 'id=project-row-b.txt')
        drive('expect', 'role=menuitem[name="Delete…"]', 'visible')
        return differ + look('context menu')

    differ = window(program, out / 'untrusted', background, False, lambda _, look: look('untrusted project'))
    differ += window(program, out / 'trusted', background, True, dialogs)
    (out / 'differences.txt').write_text('\n'.join(differ) + '\n')
    print('\n'.join(differ[:20]))
    return 1 if differ else 0


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if a != '--background']
    if len(args) != 2 or args[0].startswith('-'):
        sys.exit(__doc__)
    try:
        sys.exit(main(args[0], pathlib.Path(args[1]), len(args) < len(sys.argv) - 1))
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.SubprocessError) as e:
        print(f'not compared: {e}')
        sys.exit(2)
