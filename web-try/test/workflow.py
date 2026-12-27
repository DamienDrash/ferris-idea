"""The Pages workflow runs for a pull request that changes a file the page is built from: python3 -I test/workflow.py

GitHub reads the paths from the workflow itself, so they stand there a second time; this compares them with the list
in engine/taken.rs and with what build.sh and notices.py read.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
NAME = ".github/workflows/pages.yml"  # the development repository keeps the public one below docs/
found = [p for p in (*sorted(ROOT.glob("docs/*/*/" + NAME)), ROOT / NAME) if p.is_file()]
workflow = found[0] if found else sys.exit("workflow.py: no pages.yml")
rows = (ROOT / "web-try/engine/taken.rs").read_text("utf-8").partition("= &[")[2]
taken = ["crates/" + f for f in re.findall(r'^\s*\(\s*"([^"]+)"', rows, re.M)]
if not taken:
    sys.exit("workflow.py: no files found in engine/taken.rs")
needed = {*taken, "web-try/**", "crates/editor/**", "crates/languages/queries/**", "crates/ui/themes/LICENSE-Nord.txt",
          "LICENSES/Apache-2.0.txt", "Cargo.toml", "rust-toolchain.toml"}
paths = re.search(r"^  pull_request:\n    paths:\n((?:      .*\n)+)", workflow.read_text("utf-8"), re.M)
listed = {line.strip()[2:] for line in paths[1].splitlines() if line.strip().startswith("- ")} if paths else set()
if "docs/site/**" not in listed:  # favicon.svg, and a sign that the list was read
    sys.exit(f"workflow.py: the paths of {workflow.name} are not read any more")
missing = sorted(needed - listed)
if missing:
    sys.exit(f"workflow.py: {workflow.name} does not run for a change of: " + ", ".join(missing))
print(f"workflow.py: {workflow.name} runs for each of the {len(needed)} paths")
