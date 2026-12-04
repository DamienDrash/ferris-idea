"""Writes the MCP Bundle (.mcpb) of Ferris IDEA for one version.

    python3 -I scripts/mcpb/build.py <version> <out dir>

The bundle installs Ferris IDEA's MCP server in clients that read MCP Bundles (Claude Desktop and
others) in one step, and is the package the official MCP Registry lists
(io.github.DamienDrash/ferris-idea, registryType "mcpb"; server.json). Spec:
https://github.com/modelcontextprotocol/mcpb

The bundle holds no copy of the IDE: the IDE is one large program per platform, and the macOS
program is signed and notarized only inside its app. It holds the launcher
packaging/mcpb/ferris-idea-mcp, which starts `ferris-idea mcp <project folder>` of the Ferris IDEA
the user installed (DMG, Homebrew cask, .deb, AppImage or archive), plus manifest, icon and licence.
The user picks the project folder when installing the bundle. The zip is reproducible: sorted
entries, fixed time stamps and permissions, so the same version gives the same SHA-256.
Python standard library only.
"""
import hashlib
import json
import pathlib
import re
import stat
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
REPO_URL = "https://github.com/DamienDrash/ferris-idea"


def manifest(version):
    return {
        "manifest_version": "0.3",
        "name": "ferris-idea",
        "display_name": "Ferris IDEA",
        "version": version,
        "description": "Rust-native IDE for code and databases: 400+ IDE operations as MCP tools, "
                       "under rights you grant.",
        "long_description": (
            "Ferris IDEA is an open-source (Apache-2.0), Rust-native IDE for code and databases. "
            "This extension starts its MCP server, `ferris-idea mcp <project folder>`, on your "
            "device: more than 400 of the IDE's operations as typed tools (rename a symbol, set a "
            "breakpoint and step, run SQL, Git, tests).\n\n"
            "Install Ferris IDEA first: on macOS `brew install --cask damiendrash/tap/ferris-idea` "
            "or the DMG of the latest release; on Linux the .deb, AppImage or archive of the latest "
            "release. The extension holds no copy of the IDE; it finds the installed program, or "
            "uses the one you name in its settings.\n\n"
            "Without rights your assistant can read the project's files and get previews. Every tool "
            "that changes something checks a right that only you grant, in `agent-permissions.toml` "
            "of your settings folder; no tool writes that file. Whatever a tool returns goes to the "
            "AI provider your assistant uses. Details: " + REPO_URL + "/blob/main/llms-install.md"
        ),
        "author": {"name": "Ferris IDEA project", "url": REPO_URL},
        "repository": {"type": "git", "url": REPO_URL},
        "homepage": REPO_URL,
        "documentation": REPO_URL + "/blob/main/llms-install.md",
        "support": REPO_URL + "/issues",
        "icon": "icon.png",
        "server": {
            "type": "binary",
            "entry_point": "server/ferris-idea-mcp",
            "mcp_config": {
                "command": "/bin/sh",
                "args": ["${__dirname}/server/ferris-idea-mcp", "${user_config.project_folder}"],
                "env": {"FERRIS_IDEA_PROGRAM": "${user_config.ferris_idea_program}"},
            },
        },
        "tools_generated": True,
        "user_config": {
            "project_folder": {
                "type": "directory",
                "title": "Project folder",
                "description": "The folder the assistant works in. Rights to change files in it "
                               "are granted separately, by you.",
                "required": True,
            },
            "ferris_idea_program": {
                "type": "file",
                "title": "Ferris IDEA program",
                "description": "Only if Ferris IDEA is not found by itself, for example an "
                               "AppImage: the path of the ferris-idea program.",
                "required": False,
                "default": "",
            },
        },
        "keywords": ["ide", "rust", "database", "sql", "refactoring", "debugger", "git", "lsp"],
        "license": "Apache-2.0",
        "compatibility": {"platforms": ["darwin", "linux"]},
    }


def main(argv):
    if len(argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", argv[0]):
        sys.exit("usage: build.py <version, e.g. 1.5.1> <out dir>")
    version, out = argv[0], pathlib.Path(argv[1])
    files = {
        "manifest.json": (json.dumps(manifest(version), indent=2, ensure_ascii=False) + "\n").encode(),
        "icon.png": (ROOT / "docs/design/assets/ferris-idea-app-icon-512.png").read_bytes(),
        "server/ferris-idea-mcp": (ROOT / "packaging/mcpb/ferris-idea-mcp").read_bytes(),
        "LICENSE": (ROOT / "LICENSES/Apache-2.0.txt").read_bytes(),
    }
    out.mkdir(parents=True, exist_ok=True)
    bundle = out / f"ferris-idea-mcp-{version}.mcpb"
    with zipfile.ZipFile(bundle, "w", zipfile.ZIP_DEFLATED) as z:
        for name in sorted(files):
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            mode = 0o755 if name.startswith("server/") else 0o644
            info.external_attr = (mode | stat.S_IFREG) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, files[name])
    sha = hashlib.sha256(bundle.read_bytes()).hexdigest()
    (out / (bundle.name + ".sha256")).write_text(f"{sha}  {bundle.name}\n")
    print(f"{bundle} {sha}")


if __name__ == "__main__":
    main(sys.argv[1:])
