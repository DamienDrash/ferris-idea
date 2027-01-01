#!/usr/bin/env python3
"""Checks the message files of the window (SPEC-0369 behaviour 19) without a build.

  scripts/check-locales.py            check: ids the code asks for exist in English, every English
                                      id is asked for, translations name no id English lacks and
                                      use no variable their English message does not pass; the
                                      texts still fixed in the views only fall (fixed-texts.py);
                                      the texts of questions about security stay protected
  scripts/check-locales.py status     the share of English each language translates (Markdown)
  scripts/check-locales.py selftest   the script's own tests in a temporary folder
  --root DIR                          the repository (default: this script's parent folder)

The code asks for a message with `t!("id"…)`, `i18n::message("id")` or `i18n::message_with("id", …)`. An id
built at run time is named in a comment `// i18n-id: <id> <id> …` beside the code that builds it; `<start>*`
as the last one stands for every id with that start, where a test of the code compares them.

A file of English with the line `### protected: bundled texts only` holds the texts of questions about
security (behaviour 34): they are asked for with `protected!("id"…)` or named in `// i18n-protected-id:`,
and with nothing else. crates/workbench/tests/protected_questions.txt names every source file that marks
a control as the person's own decision. What draws a question (an alert, its buttons, a `DrawnQuestion`) and
what describes such a control hold no `t!(…)` at all; a notice that asks nothing says so beside it with
`// i18n-no-question: <why>`.
Syntax errors and terms are the crate's tests' (`cargo test -p ferris-idea-i18n`).
"""
import importlib.util
import pathlib
import re
import sys
import tempfile

LOCALES = pathlib.Path('crates/i18n/locales')
SOURCE = 'en'
META_IDS = {'language-name'}
ID = r'[a-zA-Z][a-zA-Z0-9_-]*'
MESSAGE = re.compile(rf'^({ID})\s*=')
TERM = re.compile(rf'^-({ID})\s*=')
ATTRIBUTE = re.compile(rf'^\s+\.({ID})\s*=')
VARIABLE = re.compile(rf'\$({ID})')
USE = re.compile(r'(?:\bt!|i18n::message(?:_with)?)\(\s*"([a-z0-9][a-z0-9-]*(?:\.[a-z0-9-]+)?)"')
DECLARED = re.compile(r'//\s*i18n-id:\s*([a-z0-9 .\-]+\*?)')
PROTECTED_MARK = '### protected: bundled texts only'
PROTECTED_USE = re.compile(USE.pattern.replace(r'\bt!|i18n::message(?:_with)?', r'\bprotected!'))
PROTECTED_DECLARED = re.compile(DECLARED.pattern.replace('i18n-id', 'i18n-protected-id'))
ORDINARY_AS_PROTECTED = re.compile(r'Protected::english\(\s*(?:&?\s*)?(?:\w+::)*(?:t!|message(?:_with)?)\(')
VIEWS = pathlib.Path('crates/workbench/src')
QUESTIONS = pathlib.Path('crates/workbench/tests/protected_questions.txt')
DECISION = re.compile(r'Effect::Trust\b|Reserved::(?:Decision|Trust|Settings|Keychain|Secret)\b')
# What draws a question, and what describes a control: their brackets hold no ordinary text of a question.
QUESTION = re.compile(r'\.prompt\(|PromptButton::\w+\(|\bDrawnQuestion \{|\bDrawnQuestion::notice\(|\bfor_the_person\(')
CONTROL = re.compile(r'\.semantics\(')
ORDINARY = re.compile(r'(?:\bt!|i18n::message(?:_with)?)\(\s*"([a-z0-9][a-z0-9.-]*)"')
NO_QUESTION = re.compile(r'//\s*i18n-no-question:\s*\S')
UNIT_TESTS = re.compile(r'^#\[cfg\(test\)\]\s*mod \w+ \{.*?^\}', re.M | re.S)


def fixed_texts():
    """The counter of the texts still fixed in the views, scripts/fixed-texts.py."""
    spec = importlib.util.spec_from_file_location('fixed_texts', pathlib.Path(__file__).with_name('fixed-texts.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def parse(text):
    """{id or id.attribute: set of variables} of one file (messages only, not terms)."""
    out, current, attr = {}, None, None
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        m = MESSAGE.match(line)
        if m:
            current, attr = m.group(1), None
            out[current] = set(VARIABLE.findall(line[m.end():]))
            continue
        if TERM.match(line) or not line[:1].isspace():
            current = attr = None
            continue
        if current is None:
            continue
        a = ATTRIBUTE.match(line)
        if a:
            attr = f'{current}.{a.group(1)}'
            out[attr] = set(VARIABLE.findall(line[a.end():]))
            continue
        out[attr or current] |= set(VARIABLE.findall(line))
    return out


def catalogue(root):
    """{tag: {id: variables}} over every language folder."""
    out = {}
    base = root / LOCALES
    if not base.is_dir():
        return out
    for folder in sorted(p for p in base.iterdir() if p.is_dir()):
        msgs = {}
        for f in sorted(folder.glob('*.ftl')):
            msgs.update(parse(f.read_text(encoding='utf-8')))
        out[folder.name] = msgs
    return out


def twice(root):
    """A message id in two files of one language: one replaces the other without a word."""
    errors = []
    for folder in sorted(p for p in (root / LOCALES).glob('*') if p.is_dir()):
        first = {}
        for f in sorted(folder.glob('*.ftl')):
            for ident in sorted(parse(f.read_text(encoding='utf-8'))):
                if '.' in ident:
                    continue
                if ident in first:
                    errors.append(f'{LOCALES}/{folder.name}/: `{ident}` is in {first[ident]} and in {f.name}')
                first.setdefault(ident, f.name)
    return errors


def protected_ids(root):
    """Every id of the English files that are protected."""
    out = set()
    for f in sorted((root / LOCALES / SOURCE).glob('*.ftl')):
        text = f.read_text(encoding='utf-8')
        if PROTECTED_MARK in (line.strip() for line in text.splitlines()):
            out |= parse(text).keys()
    return out


def uses(root):
    """{id: first file:line} of every id the code asks for: ordinary ones, protected ones, and the places
    that pass an ordinary message off as a protected text."""
    ordinary, protected, passed_off = {}, {}, []
    for f in sorted((root / 'crates').rglob('*.rs')):
        if 'target' in f.parts or f.parts[-3:-1] == ('i18n', 'src'):
            continue
        text = f.read_text(encoding='utf-8', errors='replace')
        def where(m):
            return f'{f.relative_to(root)}:{text[:m.start()].count(chr(10)) + 1}'
        for pattern, out in ((USE, ordinary), (DECLARED, ordinary), (PROTECTED_USE, protected),
                             (PROTECTED_DECLARED, protected)):
            for m in pattern.finditer(text):
                for ident in m.group(1).split():
                    out.setdefault(ident, where(m))
        passed_off += [where(m) for m in ORDINARY_AS_PROTECTED.finditer(text)]
    return ordinary, protected, passed_off


def brackets(code, start):
    """The text from the opening bracket at `start` to its closing one; strings and comments are skipped."""
    depth = 0
    for m in re.compile(r'"(?:\\.|[^"\\])*"|//[^\n]*|[(){}]', re.S).finditer(code, start):
        if m.group() in '({':
            depth += 1
        elif m.group() in ')}':
            depth -= 1
            if depth == 0:
                return code[start:m.end()]
    return code[start:]


def ordinary_in_questions(code):
    """(offset, id) of each ordinary message that stands in a question or on a control only the person
    presses. A notice that asks nothing says so beside it: `// i18n-no-question: <why>`."""
    out, quiet = [], 0
    for m in sorted([*QUESTION.finditer(code), *CONTROL.finditer(code)], key=lambda m: m.start()):
        held = brackets(code, m.end() - 1)
        asks = m.re is QUESTION or DECISION.search(held)
        if any(NO_QUESTION.search(line) for line in code[:m.start()].rsplit('\n', 3)[1:-1]):
            quiet = max(quiet, m.end() - 1 + len(held))
        if asks and m.start() >= quiet:
            out += [(m.end() - 1 + t.start(), t.group(1)) for t in ORDINARY.finditer(held)]
    return sorted(set(out))


def check_protected(root, ordinary, protected, passed_off):
    """The rules of behaviour 34."""
    errors = []
    ids = protected_ids(root)
    for ident, where in sorted(ordinary.items()):
        if ident in ids:
            errors.append(f'{where}: `{ident}` is protected: ask for it with protected!, not t!')
    for ident, where in sorted(protected.items()):
        if ident not in ids:
            errors.append(f'{where}: protected! asks for `{ident}`, whose English file lacks `{PROTECTED_MARK}`')
    for where in passed_off:
        errors.append(f'{where}: Protected::english takes an ordinary message; make it a protected one')
    listed = set()
    if (root / QUESTIONS).is_file():
        for line in (root / QUESTIONS).read_text(encoding='utf-8').splitlines():
            if line.strip() and not line.startswith('#'):
                listed.add(line.split(':')[0])
    deciding = set()
    for f in sorted((root / VIEWS).rglob('*.rs')):
        code = f.read_text(encoding='utf-8', errors='replace')
        code = UNIT_TESTS.sub('', code)
        for at, ident in ordinary_in_questions(code):
            line = code.count('\n', 0, at) + 1
            errors.append(f'{f.relative_to(root)}:{line}: a question of the person shows `{ident}`, an ordinary '
                          'message; move it to a protected file and ask for it with protected!')
        code = re.sub(r'//[^\n]*', '', code)
        if DECISION.search(code):
            deciding.add(f.relative_to(root / VIEWS).as_posix())
    for file in sorted(deciding - listed):
        errors.append(f'{VIEWS}/{file}: holds a decision of the person and is not named in {QUESTIONS}')
    for file in sorted(listed - deciding):
        errors.append(f'{QUESTIONS}: {file} holds no decision of the person any more; remove its line')
    return errors


def check(root):
    cat = catalogue(root)
    errors = []
    english = cat.get(SOURCE)
    if english is None:
        return [f'{LOCALES}/{SOURCE}: the source language is missing']
    ordinary, protected, passed_off = uses(root)
    used = {**ordinary, **protected}
    errors += check_protected(root, ordinary, protected, passed_off)
    errors += twice(root)
    for ident, where in sorted(used.items()):
        if ident not in english and not ident.endswith('*'):
            errors.append(f'{where}: asks for `{ident}`, which {LOCALES}/{SOURCE}/ does not define')
    starts = tuple(u[:-1] for u in used if u.endswith('*'))
    for ident in sorted(english):
        if ident in META_IDS or '.' in ident or starts and ident.startswith(starts):
            continue
        if ident not in used and not any(u.startswith(ident + '.') for u in used):
            errors.append(f'{LOCALES}/{SOURCE}/: `{ident}` is not asked for by any code; remove it')
    for tag, msgs in sorted(cat.items()):
        if tag == SOURCE:
            continue
        for ident, variables in sorted(msgs.items()):
            if ident in META_IDS:
                continue
            if ident not in english:
                errors.append(f'{LOCALES}/{tag}/: `{ident}` is not an English message (renamed or removed?)')
                continue
            for v in sorted(variables - english[ident]):
                errors.append(f'{LOCALES}/{tag}/: `{ident}` uses `${v}`, which the English message does not have')
    return errors


def status(root):
    cat = catalogue(root)
    english = {i for i in cat.get(SOURCE, {}) if i not in META_IDS}
    lines = ['| Language | Tag | Translated | Review |', '|---|---|---|---|']
    for tag, msgs in sorted(cat.items(), key=lambda kv: (kv[0] != SOURCE, kv[0])):
        folder = root / LOCALES / tag
        name = tag
        for f in folder.glob('*.ftl'):
            m = re.search(r'^language-name\s*=\s*(.+)$', f.read_text(encoding='utf-8'), re.M)
            if m:
                name = m.group(1).strip()
        review = any('### needs native review' in f.read_text(encoding='utf-8').lower()
                     for f in folder.glob('*.ftl'))
        done = len(english & set(msgs))
        share = 100 if not english else round(100 * done / len(english))
        lines.append(f'| {name} | `{tag}` | {share} % ({done}/{len(english)}) | '
                     f'{"needs native review" if review else "–"} |')
    return '\n'.join(lines)


def selftest():
    def tree(files):
        d = pathlib.Path(tempfile.mkdtemp(prefix='check-locales-'))
        for rel, text in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text, encoding='utf-8')
        return d

    good = {
        'crates/i18n/locales/en/meta.ftl': 'language-name = English\n-product = Ferris IDEA\n',
        'crates/i18n/locales/en/welcome.ftl':
            '# a comment with $nothing\nwelcome-open = Open\n    .tooltip = Open { $what }\n'
            'welcome-count = { $count ->\n    [one] one file\n   *[other] { $count } files\n}\n'
            'welcome-dyn-a = A\n',
        'crates/i18n/locales/de/meta.ftl': 'language-name = Deutsch\n',
        'crates/i18n/locales/de/welcome.ftl':
            'welcome-open = Öffnen\n    .tooltip = { $what } öffnen\n'
            'welcome-count = { $count ->\n   *[other] { $count } Dateien\n}\n',
        'crates/workbench/src/w.rs':
            'let a = t!("welcome-open");\nlet b = t!("welcome-open.tooltip", what = x);\n'
            'let c = ferris_idea_i18n::message_with("welcome-count", &[]);\n// i18n-id: welcome-dyn-a\n',
        'crates/i18n/locales/en/share.ftl': f'### Sharing\n{PROTECTED_MARK}\n\nshare-start = Start\nshare-role-a = A\n',
        'crates/workbench/src/share.rs':
            'button(protected!("share-start"), Effect::Trust);\n// i18n-protected-id: share-role-a\n',
        'crates/workbench/src/calm.rs':
            '// `Effect::Trust` is not used here\n#[cfg(test)]\nmod tests {\n    use Effect::Trust;\n}\n',
        'crates/workbench/tests/protected_questions.txt': '# head\n\nshare.rs: starting a share\n',
    }
    d = tree(good)
    assert check(d) == [], check(d)
    assert parse(good['crates/i18n/locales/en/welcome.ftl'])['welcome-count'] == {'count'}
    table = status(d)
    assert '| Deutsch | `de` | 50 % (3/6) | – |' in table, table

    def fails(change, needle):
        files = dict(good)
        files.update(change)
        errors = check(tree(files))
        assert any(needle in e for e in errors), (needle, errors)

    fails({'crates/workbench/src/x.rs': 't!("welcome-missing")'}, 'asks for `welcome-missing`')
    fails({'crates/workbench/src/w.rs': 'let a = t!("welcome-open");\n// i18n-id: welcome-dyn-a\n'},
          '`welcome-count` is not asked for')
    fails({'crates/i18n/locales/de/old.ftl': 'welcome-gone = Weg\n'}, '`welcome-gone` is not an English message')
    fails({'crates/i18n/locales/de/welcome.ftl': 'welcome-open = { $name } öffnen\n'},
          '`welcome-open` uses `$name`')
    fails({'crates/i18n/locales/de/welcome.ftl': 'welcome-open = Öffnen\n    .tooltip = { $wat }\n'},
          '`welcome-open.tooltip` uses `$wat`')
    fails({'crates/workbench/src/x.rs': '// i18n-id: other-*\n', 'crates/i18n/locales/en/o.ftl': 'another-a = A\n'},
          '`another-a` is not asked for')
    many = {**good, 'crates/workbench/src/x.rs': '// i18n-id: other-*\n',
            'crates/i18n/locales/en/o.ftl': 'other-a = A\nother-b = B\n'}
    assert check(tree(many)) == [], check(tree(many))
    for tag in ('en', 'de'):
        fails({f'crates/i18n/locales/{tag}/second.ftl': 'welcome-open = Two\n'},
              f'locales/{tag}/: `welcome-open` is in second.ftl and in welcome.ftl')
    # AK-25: protected texts stay apart from the others, and no decision is forgotten.
    fails({'crates/workbench/src/x.rs': 't!("share-start")'}, 'x.rs:1: `share-start` is protected')
    fails({'crates/workbench/src/x.rs': '\n// i18n-id: share-role-a\n'}, 'x.rs:2: `share-role-a` is protected')
    fails({'crates/workbench/src/x.rs': 'protected!(\n    "welcome-open"\n)'}, 'protected! asks for `welcome-open`')
    fails({'crates/workbench/src/x.rs': 'Protected::english(t!("welcome-open"))'}, 'takes an ordinary message')
    fails({'crates/workbench/src/x.rs': 'node.reserved(Reserved::Keychain)'}, 'x.rs: holds a decision')
    fails({'crates/workbench/src/share.rs': 'protected!("share-start");\n// i18n-protected-id: share-role-a\n'},
          'share.rs holds no decision')
    asks = 'a question of the person shows `welcome-open`'
    for code in ('let b = [\n  gpui::PromptButton::ok(t!("welcome-open")),\n];',
                 'window.prompt(Level::Info, &t!("welcome-open"), None, &b, cx)',
                 'DrawnQuestion {\n  message: t!("welcome-open"),\n}',
                 'b.semantics(node(t!("welcome-open"), ")").effects(&[Effect::Trust]))'):
        fails({'crates/workbench/src/share.rs': good['crates/workbench/src/share.rs'] + code}, asks)
    calm = {**good, 'crates/workbench/src/x.rs':
            'b.semantics(node(t!("welcome-open")).effects(&[Effect::Write]))\n'
            '// i18n-no-question: only OK\nwindow.prompt(&t!("welcome-open"))\n'}
    assert check(tree(calm)) == [], check(tree(calm))
    print('check-locales selftest: ok')


def main(argv):
    root = pathlib.Path(__file__).resolve().parent.parent
    if '--root' in argv:
        i = argv.index('--root')
        root = pathlib.Path(argv[i + 1]).resolve()
        argv = argv[:i] + argv[i + 2:]
    cmd = argv[0] if argv else 'check'
    if cmd == 'selftest':
        selftest()
        fixed_texts().selftest()
        return 0
    if cmd == 'status':
        print(status(root))
        return 0
    if cmd != 'check':
        print(__doc__, file=sys.stderr)
        return 2
    errors = check(root) + fixed_texts().check(root)
    for e in errors:
        print(e if e.startswith('  ') else f'ERROR: {e}')
    cat = catalogue(root)
    print(f'locales: {len(cat)} language(s), {len(cat.get(SOURCE, {}))} English message(s), '
          f'{len(errors)} error(s)')
    return 1 if errors else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
