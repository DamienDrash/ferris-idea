#!/usr/bin/env python3
"""The desktop's icons in the mobile apps (SPEC-0382 behaviour 4).

Writes an asset catalogue with the chosen New UI icons of `crates/ui/icons` (Apache-2.0, recorded
in docs/legal/PROVENANCE.md), each with its light and its dark file, into the folder given
(scripts/build-mobile.sh passes mobile/ios/Generated/Icons.xcassets). The icons are copied
unchanged at build time, so Git holds one copy only and the app cannot drift from the desktop.
Beside it goes FileIcons.swift: which file name has which icon, read from the desktop's table
(`file_icon` in crates/ui/src/icons.rs).

For Android the same icons become vector drawables (`drawable` and `drawable-night`), written from
the SVG files at build time, and the table FileIcons.kt. The converter knows the SVG features these
icons use and stops at any other, so no icon loses a part silently.

    python3 -I scripts/mobile-icons.py <folder>
    python3 -I scripts/mobile-icons.py --android <resource folder> <Kotlin folder>
    python3 -I scripts/mobile-icons.py --list   # the names and their sources
"""

from __future__ import annotations

import json
import re
import shutil
import sys
from pathlib import Path
from xml.etree import ElementTree
from xml.sax.saxutils import quoteattr

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "crates/ui/icons"

# Name in the app -> file under crates/ui/icons, without `_dark` and `.svg`.
CHOSEN = {
    # Tool windows (the bar at the bottom, behaviour 5).
    "tw.project": "toolwindows/project@20x20",
    "tw.run": "toolwindows/run@20x20",
    "tw.commit": "toolwindows/commit@20x20",
    "tw.debug": "toolwindows/debug@20x20",
    "tw.problems": "toolwindows/problems@20x20",
    "tw.terminal": "toolwindows/terminal@20x20",
    "tw.search": "general/search@20x20",
    "tw.notifications": "toolwindows/notifications@20x20",
    # Actions.
    "add": "general/add",
    "delete": "general/delete",
    "search": "general/search",
    "refresh": "general/refresh",
    "settings": "general/settings",
    "more": "general/moreVertical",
    "preview": "ferris-idea/preview",
    "chevron.right": "general/chevronRight",
    "chevron.down": "general/chevronDown",
    "close": "general/closeSmall",
    "hide": "general/hide",
    "up": "general/up",
    "down": "general/down",
    "lock": "ferris-idea/lock",
    "offline": "ferris-idea/offline",
    "branch": "general/vcs",
    # Run and debug.
    "run": "run/run",
    "debug": "run/debug",
    "stop": "run/stop",
    "resume": "run/resume",
    "step.over": "run/stepOver",
    "step.into": "run/stepInto",
    "step.out": "run/stepOut",
    "test.passed": "run/testPassed",
    "test.failed": "run/testFailed",
    "test.error": "run/testError",
    "test.ignored": "run/testIgnored",
    # Problems.
    "problem.error": "status/error",
    "problem.warning": "status/warning",
    "problem.info": "status/info",
    # Folders; the file types come from the desktop's own table, see file_icons().
    "folder": "nodes/folder",
    # The states of an agent, as the desktop's list of agent sessions shows them.
    "agent.working": "ferris-idea/ai-working",
    "agent.waits": "ferris-idea/ai-needs-approval",
    "agent.done": "ferris-idea/ai-done",
    "agent.failed": "ferris-idea/ai-error",
    "agent.ready": "ferris-idea/ai-ready",
    "agent.ended": "ferris-idea/ai-stopped",
    "tw.agents": "ferris-idea/chat",
}


def file_icons() -> tuple[dict, dict, str]:
    """The desktop's file-type table: icon by lower-case name, by extension, and the fallback."""
    src = (ROOT / "crates/ui/src/icons.rs").read_text()
    ignore = re.search(r"IGNORE_FILES: &\[&str\] = &\[(.*?)\];", src, re.S)
    body = re.search(r"pub fn file_icon\(.*?\n}\n", src, re.S)
    if not ignore or not body or body[0].count("match ") != 2:
        raise SystemExit("crates/ui/src/icons.rs: file_icon no longer has the form read here")
    code = re.sub(r"//.*", "", body[0])
    by_name, by_ext = (
        {
            key: icon
            for keys, icon in re.findall(
                r'("[^"]+"(?:\s*\|\s*"[^"]+")*)\s*=>\s*\{?\s*(?:return\s+)?"([^"]+)"', part
            )
            for key in re.findall(r'"([^"]+)"', keys)
        }
        for part in code.split("match ext", 1)
    )
    by_name |= dict.fromkeys(re.findall(r'"([^"]+)"', ignore[1]), "ferris-idea/ignore")
    fallback = re.search(r'_ => "([^"]+)"', code)
    if len(by_name) < 10 or len(by_ext) < 50 or not fallback:
        raise SystemExit(f"read only {len(by_name)} names and {len(by_ext)} extensions")
    return by_name, by_ext, fallback[1]


def app_name(icon: str) -> str:
    return "file." + icon.rsplit("/", 1)[1]


def chosen() -> dict:
    by_name, by_ext, fallback = file_icons()
    files = sorted({*by_name.values(), *by_ext.values(), fallback})
    return CHOSEN | {app_name(i): i for i in files}


def swift() -> str:
    by_name, by_ext, fallback = file_icons()

    def table(name: str, rows: dict) -> str:
        lines = "".join(f'        "{k}": "{app_name(v)}",\n' for k, v in sorted(rows.items()))
        return f"    static let {name}: [String: String] = [\n{lines}    ]\n"

    return (
        "// Generated by scripts/mobile-icons.py from file_icon in crates/ui/src/icons.rs.\n"
        "enum FileIcons {\n"
        + table("byName", by_name)
        + table("byExtension", by_ext)
        + f'    static let other = "{app_name(fallback)}"\n}}\n'
    )


def contents(name: str) -> dict:
    return {
        "images": [
            {"filename": f"{name}.svg", "idiom": "universal"},
            {
                "appearances": [{"appearance": "luminosity", "value": "dark"}],
                "filename": f"{name}_dark.svg",
                "idiom": "universal",
            },
        ],
        "info": {"author": "xcode", "version": 1},
        "properties": {
            "preserves-vector-representation": True,
            "template-rendering-intent": "original",
        },
    }


def write(out: Path) -> None:
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    (out / "Contents.json").write_text(json.dumps({"info": {"author": "xcode", "version": 1}}))
    icons = chosen()
    for name, src in icons.items():
        light = ICONS / f"{src}.svg"
        dark = ICONS / f"{src}_dark.svg"
        if not light.exists():
            raise SystemExit(f"missing icon {light.relative_to(ROOT)}")
        folder = out / f"{name}.imageset"
        folder.mkdir()
        shutil.copyfile(light, folder / f"{name}.svg")
        shutil.copyfile(dark if dark.exists() else light, folder / f"{name}_dark.svg")
        (folder / "Contents.json").write_text(json.dumps(contents(name), indent=2))
    (out.parent / "FileIcons.swift").write_text(swift())
    print(f"icons: {len(icons)} from crates/ui/icons -> {out}")


SVG = "{http://www.w3.org/2000/svg}"
COLOURS = {"black": "#000000", "white": "#FFFFFF"}
# What a shape takes over from the elements around it.
INHERITED = ("fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "fill-rule")
GEOMETRY = {
    "path": {"d"},
    "rect": {"x", "y", "width", "height", "rx"},
    "circle": {"cx", "cy", "r"},
    "ellipse": {"cx", "cy", "rx", "ry"},
    "polygon": {"points"},
    "g": {"clip-path"},
}
# Say nothing about how the icon looks: the clip rule outside a clip path, the desktop's palette key.
IGNORED = {"clip-rule", "color-fill-key", "id"}
ARGUMENTS = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}
NUMBER = re.compile(r"[\s,]*([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)")
FLAG = re.compile(r"[\s,]*([01])")


def number(text: float | str) -> str:
    return f"{float(text):.4f}".rstrip("0").rstrip(".")


def path_data(d: str) -> str:
    """The path with every number apart: Android reads no flags written together (`a1 1 0 01.5`)."""
    out, at, command = [], 0, ""
    while d[at:].strip(" ,\t\r\n"):
        at += len(d[at:]) - len(d[at:].lstrip(" ,\t\r\n"))
        if d[at].isalpha():
            command = d[at]
            at += 1
            out.append(command)
        elif command in "Zz" or not command:
            raise ValueError(f"path data at {d[at:at + 20]!r}")
        for i in range(ARGUMENTS[command.upper()]):
            m = (FLAG if command in "Aa" and i in (3, 4) else NUMBER).match(d, at)
            if not m:
                raise ValueError(f"path data at {d[at:at + 20]!r}")
            out.append(number(m[1]))
            at = m.end()
    return " ".join(out)


def shape(tag: str, a: dict) -> str:
    """The outline of an SVG shape as path data."""
    if tag == "path":
        return path_data(a["d"])
    if tag == "polygon":
        return path_data("M" + a["points"] + "Z")
    if tag == "rect":
        x, y, w, h = (float(a.get(k, 0)) for k in ("x", "y", "width", "height"))
        r = min(float(a.get("rx", 0)), w / 2, h / 2)
        arc = f"a{r} {r} 0 0 1 " if r else "l"
        return path_data(
            f"M{x + r} {y}h{w - 2 * r}{arc}{r} {r}v{h - 2 * r}{arc}{-r} {r}"
            f"h{2 * r - w}{arc}{-r} {-r}v{2 * r - h}{arc}{r} {-r}z"
        )
    cx, cy = float(a["cx"]), float(a["cy"])
    rx, ry = (float(a["r"]),) * 2 if tag == "circle" else (float(a["rx"]), float(a["ry"]))
    return path_data(f"M{cx - rx} {cy}a{rx} {ry} 0 1 0 {2 * rx} 0a{rx} {ry} 0 1 0 {-2 * rx} 0z")


def colour(value: str) -> str | None:
    value = COLOURS.get(value, value)
    if value == "none":
        return None
    if not re.fullmatch(r"#(?:[0-9A-Fa-f]{3}|[0-9A-Fa-f]{6})", value):
        raise ValueError(f"colour {value!r}")
    return value.upper()


def transform(value: str) -> dict:
    name, args = re.fullmatch(r"(\w+)\(([^)]*)\)", value.strip()).groups()
    n = [number(v) for v in re.split(r"[\s,]+", args.strip())]
    if name == "translate" and len(n) == 2:
        return {"translateX": n[0], "translateY": n[1]}
    if name == "rotate" and len(n) == 3:
        return {"rotation": n[0], "pivotX": n[1], "pivotY": n[2]}
    raise ValueError(f"transform {value!r}")


def element(name: str, attributes: dict, inner: str | None = None) -> str:
    text = "".join(f" android:{k}={quoteattr(v)}" for k, v in attributes.items())
    return f"<{name}{text}/>\n" if inner is None else f"<{name}{text}>\n{inner}</{name}>\n"


def full_canvas(root: ElementTree.Element, reference: str) -> bool:
    """A clip path that is the whole icon cuts nothing off."""
    clip = root.find(f".//{SVG}clipPath[@id='{reference[5:-1]}']")
    if clip is None or len(clip) != 1 or clip[0].tag != SVG + "rect":
        return False
    a, box = clip[0].attrib, root.attrib["viewBox"].split()
    return set(a) <= {"width", "height", "fill"} and [a["width"], a["height"]] == box[2:]


def vector(svg: str) -> str:
    """An SVG icon as an Android vector drawable."""
    root = ElementTree.fromstring(svg)
    x, y, width, height = root.attrib["viewBox"].split()
    if (x, y) != ("0", "0"):
        raise ValueError(f"viewBox {root.attrib['viewBox']!r}")

    def draw(node: ElementTree.Element, style: dict) -> str:
        tag, a = node.tag.removeprefix(SVG), dict(node.attrib)
        if tag == "defs":
            return ""
        if tag not in GEOMETRY:
            raise ValueError(f"element <{tag}>")
        unknown = set(a) - GEOMETRY[tag] - set(INHERITED) - IGNORED - {"transform"}
        if unknown:
            raise ValueError(f"<{tag}> has {sorted(unknown)}")
        if "clip-path" in a and not full_canvas(root, a["clip-path"]):
            raise ValueError("a clip path that is not the whole icon")
        style = style | {k: a[k] for k in INHERITED if k in a}
        if tag == "g":
            out = "".join(draw(child, style) for child in node)
        else:
            fill, stroke = colour(style.get("fill", "black")), colour(style.get("stroke", "none"))
            look = {"pathData": shape(tag, a)}
            if fill:
                look["fillColor"] = fill
                if style.get("fill-rule") == "evenodd":
                    look["fillType"] = "evenOdd"
            if stroke:
                look |= {"strokeColor": stroke, "strokeWidth": number(style.get("stroke-width", 1))}
                for key, name in (("stroke-linecap", "strokeLineCap"), ("stroke-linejoin", "strokeLineJoin")):
                    if key in style:
                        look[name] = style[key]
                look["strokeMiterLimit"] = number(style.get("stroke-miterlimit", 4))
            out = element("path", look)
        return element("group", transform(a["transform"]), out) if "transform" in a else out

    style = {k: root.attrib[k] for k in INHERITED if k in root.attrib}
    size = {
        "width": f"{width}dp", "height": f"{height}dp", "viewportWidth": width, "viewportHeight": height,
    }  # fmt: skip
    body = element("vector", size, "".join(draw(child, style) for child in root))
    return body.replace("<vector", '<vector xmlns:android="http://schemas.android.com/apk/res/android"', 1)


def resource(name: str) -> str:
    """The Android resource of an icon: `file.java` is `R.drawable.file_java`."""
    return re.sub(r"[^a-z0-9]+", "_", re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name).lower())


def kotlin() -> str:
    by_name, by_ext, fallback = file_icons()

    def table(name: str, rows: dict) -> str:
        lines = "".join(f'            "{k}" to R.drawable.{resource(app_name(v))},\n' for k, v in sorted(rows.items()))
        return f"    val {name}: Map<String, Int> =\n        mapOf(\n{lines}        )\n"

    return (
        "// Generated by scripts/mobile-icons.py from file_icon in crates/ui/src/icons.rs.\n"
        "package dev.ferrisidea.mobile\n\ninternal object FileIcons {\n"
        + table("byName", by_name)
        + table("byExtension", by_ext)
        + f"    val other = R.drawable.{resource(app_name(fallback))}\n}}\n"
    )


def write_android(res: Path, code: Path) -> None:
    icons = chosen()
    if len({resource(n) for n in icons}) != len(icons):
        raise SystemExit("two icons have the same Android resource name")
    for folder, suffix in (("drawable", ""), ("drawable-night", "_dark")):
        out = res / folder
        if out.exists():
            shutil.rmtree(out)
        out.mkdir(parents=True)
        for name, src in icons.items():
            file = ICONS / f"{src}{suffix}.svg"
            if not file.exists():
                if suffix:
                    continue  # Android takes the light one.
                raise SystemExit(f"missing icon {file.relative_to(ROOT)}")
            try:
                text = vector(file.read_text())
            except (ValueError, KeyError) as e:
                raise SystemExit(f"{file.relative_to(ROOT)}: cannot be converted: {e}") from e
            (out / f"{resource(name)}.xml").write_text(text)
    code.mkdir(parents=True, exist_ok=True)
    (code / "FileIcons.kt").write_text(kotlin())
    print(f"icons: {len(icons)} from crates/ui/icons -> {res}")


def main() -> int:
    args = sys.argv[1:]
    if args == ["--list"]:
        for name, src in chosen().items():
            print(f"{name}\tcrates/ui/icons/{src}.svg")
        return 0
    if len(args) == 3 and args[0] == "--android":
        write_android(Path(args[1]), Path(args[2]))
        return 0
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    write(Path(args[0]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
