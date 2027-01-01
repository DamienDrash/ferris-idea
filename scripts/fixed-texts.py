#!/usr/bin/env python3
"""Counts the English texts still fixed in the views and lets the number only fall (SPEC-0369
behaviour 19, AK-32). `scripts/check-locales.py` runs it; `scripts/fixed-texts.txt` holds the ceilings.

  scripts/fixed-texts.py              check: every file has exactly as many fixed texts as its ceiling
  scripts/fixed-texts.py lower        write the ceilings after texts moved to messages; refuses when the
                                      sum would rise (texts may move from one file to another)
  scripts/fixed-texts.py list FILE…   the texts counted in these files, with their lines
  scripts/fixed-texts.py selftest     the script's own tests
  --root DIR                          the repository (default: this script's parent folder)

A text that is no interface text (an id, a log line, a text for agents) is left out by a comment on its
line or the line above: `// not-shown: <reason>`; a whole table by `// not-shown-from: <reason>` above it and
`// not-shown-to-here` below it.

A table whose texts a person sees as messages (the menus, the tooltips) keeps its English names for agents,
scripts and searches. The comment `// shown-as-messages: <file>::<test>` on a line of its own leaves out the one
item below it (a constant, a function, a match). The named test proves the table: it fails when a text of it has
no message in one of the languages. A comment that names no such test is an error.

The count reads the code by its calls, not its types: it
takes a string for a text when it reads like one and does not stand in a call known to take none.
"""
import collections
import pathlib
import re
import subprocess
import sys

VIEWS = ('crates/workbench/src', 'crates/ui/src')
CEILINGS = pathlib.Path('scripts/fixed-texts.txt')
# Icons are drawings, the keymap file holds ids and keys.
SKIP = {'crates/ui/src/icons.rs', 'crates/ui/src/keymap.rs'}
TEST_FILE = re.compile(r'(^|/)tests?(/|\.rs$|_)|_tests?\.rs$|(^|/)bin/')
HEAD = '''# English texts still fixed in the views, per file (SPEC-0369 behaviour 19). The numbers only fall:
# new texts are messages in crates/i18n/locales/en/. After moving some: scripts/fixed-texts.py lower
# The empty lines keep the changes of two branches apart.
'''

TOKEN = re.compile(r'''
    (?P<skip>//[^\n]*)
  | (?P<block>/\*)
  | (?P<raw>(?:br|cr|r)(?P<hash>\#*)"(?P<rawtext>.*?)"(?P=hash))
  | (?P<bytes>b"(?:[^"\\]|\\.)*")
  | c?"(?P<text>(?:[^"\\]|\\.)*)"
  | '(?:\\u\{[0-9a-fA-F]+\}|\\x..|\\.|[^\\'])'
  | (?P<word>[A-Za-z_]\w*)
  | [0-9][0-9a-zA-Z_.]*
  | (?P<punct>=>|==|!=|::|->|\.\.|&&|\|\||[^\s'])
''', re.X | re.S)
COMMENT_EDGE = re.compile(r'/\*|\*/')
TEST_ITEM = re.compile(
    r'#\[cfg\((?:all\()?(?:test|any\(test)[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?'
    r'(?:mod|fn|impl|const|static|use|struct)\b|#\[(?:gpui::|tokio::)?test\b')
EXCEPTION = re.compile(r'//\s*not-shown:\s*\S+')
MESSAGES = re.compile(r'^[ \t]*//[ \t]*shown-as-messages:[ \t]*(.*)$', re.M)
PROOF = re.compile(r'(crates/\S+\.rs)::(\w+)')
TABLE = re.compile(r'^\s*// not-shown-from: *\S.*?^\s*// not-shown-to-here$', re.M | re.S)

# Calls whose strings no person reads in the window.
CODE_CALLS = set('''id test_id expect debug! trace! info! warn! error! log eprintln! println! env var var_os
 join push_str_path starts_with ends_with strip_prefix strip_suffix contains split split_once rsplit_once rsplit
 splitn find rfind replace trim_start_matches trim_end_matches trim_matches group group_hover include_str!
 include_bytes! panic! assert! assert_eq! assert_ne! debug_assert! debug_assert_eq! unreachable! todo! arg args
 Command new_command program icon svg path key_context font_family on_action matches! env_remove json! pointer cfg
 derive serde allow doc insert remove spawn_named concat! env! option_env! actions! register named span Regex
 execute query prepare eq_ignore_ascii_case bench thread trace note_time measure t! message_with write_file
 with_extension extension run_git git invoke dispatch by_id has_handler'''.split())
CODE_AROUND = set('''json! tool schema schemars assert! assert_eq! panic! expect cfg doc debug! warn! info!
 error! trace!'''.split())
CODE_LAST = {'language', 'trace', 'from_parts', 'tip_of', 'var_os'}
WRAPPERS = set('format! Some Err Ok vec! from SharedString write! writeln! anyhow! bail!'.split())
TEXT_CALLS = set('''child name label title tooltip placeholder button hint note status text description say
 announce notify menu_item item row header heading prompt message toast set_status value children
 set_placeholder section detail'''.split())

PLACEHOLDER = re.compile(r'\{[^{}]*\}')
ESCAPE = re.compile(r'\\[nrt"\\]')
CONTINUED = re.compile(r'\\\n\s*')
LETTERS = re.compile(r'[A-Za-z]{2,}')
WORDS = re.compile(r"[A-Za-z][A-Za-z'’]+")
SQL = re.compile(r'\b(SELECT|INSERT INTO|CREATE TABLE|UPDATE \w+ SET|DELETE FROM|PRAGMA|FROM \w+)\b')
KEYS = re.compile(r'(?:^|\s)(?:cmd|ctrl|alt|shift|meta|control)\s+[a-z0-9]')
FRAGMENT = re.compile(r'[a-z\s(),:·….—+-]+')
LOWER_CODE = re.compile(r'\s*[a-z0-9_.:/#@*%+<>=\-\\$\[\](){}|,;&?!~^]+\s*')
LOWER_WORD = re.compile(r'\s*[a-z]+\s*')
CODE = re.compile(r'https?://|^\s*[-/~.][\w./-]*$|::|=>|\w=\w|</|^[A-Z0-9_]+$|^\$|^--')
ONE_WORD = re.compile(r'^[^A-Za-z]*[A-Z][a-z]+[^A-Za-z]*$')


def tokens(src):
    """(kind, value, position): s a string, b a byte string, w a word, p punctuation, x anything else."""
    out, i = [], 0
    while True:
        for m in TOKEN.finditer(src, i):
            kind = m.lastgroup
            if kind == 'skip':
                continue
            if kind == 'word' or kind == 'punct':
                out.append((kind[0], m.group(), m.start()))
            elif kind == 'block':
                break
            elif kind == 'text':
                out.append(('s', CONTINUED.sub('', m.group('text')), m.start()))
            elif kind == 'raw':
                out.append(('b' if src[m.start()] == 'b' else 's', m.group('rawtext'), m.start()))
            elif kind == 'bytes':
                out.append(('b', '', m.start()))
        else:
            return out
        depth, i = 1, m.end()
        while depth:
            edge = COMMENT_EDGE.search(src, i)
            if not edge:
                return out
            depth += 1 if edge.group() == '/*' else -1
            i = edge.end()


def is_text(value, calls, inside, before, after):
    """Whether a string reads like a text of the window. `calls`: the calls it stands in, outer first."""
    if after == '=>' or before in ('==', '!=') or after in ('==', '!=') or '|' in (before, after):
        return False
    text = ESCAPE.sub(' ', PLACEHOLDER.sub('', value))
    if not LETTERS.search(text):
        return False
    last = calls[-1] if calls else ''
    outer = calls[-2] if len(calls) > 1 and last in WRAPPERS else last
    if last in CODE_CALLS or outer in CODE_CALLS or last in CODE_LAST or inside == 'keywords':
        return False
    if not CODE_AROUND.isdisjoint(calls) or SQL.search(value) or KEYS.search(value):
        return False
    if last == 'format!' and ' ' in text and FRAGMENT.fullmatch(text):
        return True
    if LOWER_CODE.fullmatch(text):
        return (last in TEXT_CALLS or outer in TEXT_CALLS) and bool(LOWER_WORD.fullmatch(text))
    if CODE.search(text.strip()):
        return False
    return len(WORDS.findall(text)) >= 2 and ' ' in text.strip() or bool(ONE_WORD.match(text.strip()))


def message_tables(src, toks):
    """[(start, end)] of the items below a `shown-as-messages` comment: up to the `;` or the closing `}` that
    ends the item, or to the end of the block the comment stands in."""
    out = []
    for m in MESSAGES.finditer(src):
        depth, end = 0, m.end()
        for kind, value, pos in toks:
            if pos < m.end():
                continue
            if kind == 'p' and value in '([{':
                depth += 1
            elif kind == 'p' and value in ')]}':
                depth -= 1
            if depth < 0:
                break
            end = pos + 1
            if depth == 0 and kind == 'p' and value in ';}':
                break
        out.append((m.end(), end))
    return out


def unproven(root, file, src):
    """An error for every table of `src` without a test that proves it."""
    errors = []
    for m in MESSAGES.finditer(src):
        named = PROOF.fullmatch(m.group(1).strip())
        path = root / named.group(1) if named else None
        if path and path.is_file() and re.search(
                r'#\[(?:gpui::)?test\]\s*(?:async\s+)?fn\s+' + named.group(2) + r'\b', path.read_text(encoding='utf-8')):
            continue
        errors.append(f'{file}:{src.count(chr(10), 0, m.start()) + 1}: `shown-as-messages` names no test: '
                      f'write <file>::<test>, the file from the root of the repository')
    return errors


def fixed_texts(src):
    """[(line, text)] of the fixed texts of one source file, tests and exceptions left out."""
    toks = tokens(src)
    tests = {m.start() for m in TEST_ITEM.finditer(src)}
    lines = src.split('\n')
    tables = [m.span() for m in TABLE.finditer(src)] + message_tables(src, toks)
    stack, out = [], []  # stack: (call, function, in a test)
    test_next, function_next = False, ''
    line, seen = 1, 0
    for t, (kind, value, pos) in enumerate(toks):
        if kind == 'p':
            if value in '([{':
                call = ''
                if t and toks[t - 1][0] == 'w':
                    call = toks[t - 1][1]
                elif t > 1 and toks[t - 1][1] == '!' and toks[t - 2][0] == 'w':
                    call = toks[t - 2][1] + '!'
                _, function, test = stack[-1] if stack else ('', '', False)
                if value == '{':
                    if test_next:
                        test, test_next = True, False
                    if function_next:
                        call, function, function_next = '', function_next, ''
                stack.append((call, function, test))
            elif value in ')]}':
                if stack:
                    stack.pop()
            elif value == '#':
                test_next = test_next or pos in tests
            elif value == ';' and test_next:
                test_next = False
        elif kind == 'w':
            if value == 'fn' and t + 1 < len(toks):
                function_next = toks[t + 1][1]
        elif kind == 's' and not test_next and not (stack and stack[-1][2]):
            before = toks[t - 1][1] if t else ''
            after = toks[t + 1][1] if t + 1 < len(toks) else ''
            calls = [s[0] for s in stack if s[0]]
            if any(start < pos < end for start, end in tables):
                continue
            if is_text(value, calls, stack[-1][1] if stack else '', before, after):
                line, seen = line + src.count('\n', seen, pos), pos
                above = lines[line - 2].strip() if line > 1 else ''
                if not (EXCEPTION.search(lines[line - 1]) or EXCEPTION.match(above)):
                    out.append((line, value))
    return out


def count(root, errors=None):
    """{file: [(line, text)]} of every view that has any; tables without a proof go to `errors`."""
    out = {}
    for base in VIEWS:
        for f in sorted((root / base).rglob('*.rs')):
            rel = f.relative_to(root).as_posix()
            if rel in SKIP or TEST_FILE.search(f.relative_to(root / base).as_posix()):
                continue
            src = f.read_text(encoding='utf-8', errors='replace')
            texts = fixed_texts(src)
            if errors is not None:
                errors += unproven(root, rel, src)
            if texts:
                out[rel] = texts
    return out


def ceilings(root):
    path = root / CEILINGS
    out = {}
    if path.is_file():
        for row in path.read_text(encoding='utf-8').splitlines():
            if row.strip() and not row.startswith('#'):
                number, file = row.split(maxsplit=1)
                out[file] = int(number)
    return out


def write(root, numbers):
    rows = '\n'.join(f'{n} {file}\n' for file, n in sorted(numbers.items()))
    (root / CEILINGS).write_text(f'{HEAD}\n{rows}', encoding='utf-8')


def added(root, file, texts):
    """The texts the file has more than on main; all of them when Git cannot tell."""
    old = subprocess.run(['git', '-C', str(root), 'show', f'origin/main:{file}'], capture_output=True)
    if old.returncode:
        return texts
    before = collections.Counter(v for _, v in fixed_texts(old.stdout.decode('utf-8', 'replace')))
    new = []
    for line, value in texts:
        if before[value]:
            before[value] -= 1
        else:
            new.append((line, value))
    return new or texts


def check(root):
    allowed, errors = ceilings(root), []
    found = count(root, errors)
    for file in sorted(allowed.keys() | found.keys()):
        texts, limit = found.get(file, []), allowed.get(file, 0)
        if len(texts) > limit:
            errors.append(f'{file}: {len(texts)} fixed English texts, {limit} allowed. Make a new text a message '
                          f'(crates/i18n/locales/en/, t!), or say `// not-shown: <reason>` beside it:')
            new = added(root, file, texts)
            errors += [f'  {file}:{line}: "{value[:80]}"' for line, value in new[:10]]
            if len(new) > 10:
                errors.append(f'  and {len(new) - 10} more (scripts/fixed-texts.py list {file})')
        elif len(texts) < limit:
            errors.append(f'{file}: {len(texts)} fixed English texts, the ceiling is still {limit}. '
                          f'Run scripts/fixed-texts.py lower')
    return errors


def lower(root):
    allowed, errors = ceilings(root), []
    numbers = {file: len(texts) for file, texts in count(root, errors).items()}
    if errors:
        return errors
    before, after = sum(allowed.values()), sum(numbers.values())
    if allowed and after > before:
        return check(root) + [f'{after} fixed texts, {before} allowed: the sum only falls']
    write(root, numbers)
    print(f'fixed texts: {before} -> {after}')
    return []


def selftest():
    import tempfile
    root = pathlib.Path(tempfile.mkdtemp(prefix='fixed-texts-'))
    view = root / VIEWS[0] / 'a.rs'
    view.parent.mkdir(parents=True)
    (root / 'scripts').mkdir()
    source = r'''
// "Not a text" /* "Nor this" */
/* "Out" /* "Nested out" */ "Still out" */
fn draw() {
    let c = '"';
    row.child("Open the file").child(t!("welcome-open")).id("open-file");
    note(format!("{n} files \"{name}\" \
                  changed"));
    log("Wrote a file"); if kind == "Some Kind" {} match x { "Two Words" => 1 };
    label("Cancel"); label(r#"Raw "text" here"#); run(b"Byte text here");
    // not-shown: agents read it
    status("Agents read this");
    status("Agents read that"); // not-shown: agents read it
    status("Everybody reads this"); // not-shown:
}
#[cfg(test)]
mod tests { #[test] fn a() { label("A test text"); } }
fn after() { label("After the tests"); }
// not-shown-from: agents read the table
const T: &[C] = &[c("In the table")];
// not-shown-to-here
fn behind() { label("Behind the table"); }
// not-shown-from: a table without its end hides nothing
fn open() { label("Without an end"); }
'''
    view.write_text(source, encoding='utf-8')
    got = fixed_texts(source)
    assert got == [(6, 'Open the file'), (7, r'{n} files \"{name}\" changed'), (10, 'Cancel'),
                   (10, 'Raw "text" here'), (14, 'Everybody reads this'), (18, 'After the tests'),
                   (22, 'Behind the table'), (24, 'Without an end')], got
    assert any('8 fixed English texts, 0 allowed' in e for e in check(root))
    assert lower(root) == [] and check(root) == []
    # One more fails and is named, also for the command that lowers.
    view.write_text(source + 'fn b() { label("One text more"); }', encoding='utf-8')
    for errors in (check(root), lower(root)):
        assert any('a.rs:25: "One text more"' in e for e in errors), errors
    assert ceilings(root) == {f'{VIEWS[0]}/a.rs': 8}
    # One fewer fails until the ceiling is lowered.
    view.write_text(source.replace('label("Cancel");', ''), encoding='utf-8')
    assert any('the ceiling is still 8' in e for e in check(root))
    assert lower(root) == [] and check(root) == []
    # A text may move to another file, a file without any leaves the list.
    (view.parent / 'b.rs').write_text(view.read_text(encoding='utf-8'), encoding='utf-8')
    view.write_text('', encoding='utf-8')
    assert len(check(root)) > 1
    assert lower(root) == [] and ceilings(root) == {f'{VIEWS[0]}/b.rs': 7}
    # A table goes out as a whole, what stands below it counts; its proof has to be there.
    table = '''
// shown-as-messages: crates/workbench/src/shown.rs::every_name_has_a_message
#[rustfmt::skip]
const MENU: &[(&str, [u8; 2]); 1] = &[("Open the file", [1; 2]), ("Cancel", [0, 1])];
const OTHER: &str = "Close the file";
fn name(k: Kind) -> &'static str {
    // shown-as-messages: crates/workbench/src/shown.rs::every_name_has_a_message
    match k { Kind::A => "Kind one", Kind::B => { "Kind two" } }
}
fn after() { label("After the table"); }
'''
    assert [t for _, t in fixed_texts(table)] == ['Close the file', 'After the table'], fixed_texts(table)
    (view.parent / 'b.rs').unlink()
    view.write_text(table, encoding='utf-8')
    write(root, {f'{VIEWS[0]}/a.rs': 2})
    assert sum('names no test' in e for e in check(root)) == 2
    assert sum('names no test' in e for e in lower(root)) == 2
    proof = view.parent / 'shown.rs'
    proof.write_text('fn every_name_has_a_message() {}', encoding='utf-8')
    assert len(check(root)) == 2
    proof.write_text('#[test]\nfn every_name_has_a_message() {}', encoding='utf-8')
    assert check(root) == [] and lower(root) == []
    print('fixed-texts selftest: ok')


def main(argv):
    root = pathlib.Path(__file__).resolve().parent.parent
    if '--root' in argv:
        i = argv.index('--root')
        root = pathlib.Path(argv[i + 1]).resolve()
        argv = argv[:i] + argv[i + 2:]
    cmd = argv[0] if argv else 'check'
    if cmd == 'selftest':
        selftest()
        return 0
    if cmd == 'list' and argv[1:]:
        for file in argv[1:]:
            for line, value in fixed_texts((root / file).read_text(encoding='utf-8')):
                print(f'{file}:{line}: "{value}"')
        return 0
    if cmd not in ('check', 'lower'):
        print(__doc__, file=sys.stderr)
        return 2
    errors = lower(root) if cmd == 'lower' else check(root)
    for e in errors:
        print(e if e.startswith('  ') else f'ERROR: {e}')
    if cmd == 'check':
        print(f'fixed texts: {sum(ceilings(root).values())} allowed in the views, {len(errors)} error line(s)')
    return 1 if errors else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
