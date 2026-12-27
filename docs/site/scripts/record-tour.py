#!/usr/bin/env python3
"""Records a tour for the documentation site from the running Ferris IDEA window.

A tour is written as a script, src/content/tours/<id>/script.json, and this program turns it
into real frames and the manifest tour.json that the Tour component plays (media/README.md):

    {
      "title": "The same tickets in several views",
      "project": "throwaway demo project with 18 demo tickets; theme Ferris IDEA Dark",
      "crop": [0, 0, 1, 0.6],            # optional: x, y, width, height as shares of the window
      "width": 1600,                       # frame width in pixels after scaling
      "steps": [
        {
          "drive": ["click", "id=tickets-view-kanban"],    # one `ferris-idea drive` verb
          "settle_ms": 600,                                 # optional wait before the frame
          "spot": "id=tickets-view-kanban",                 # optional: element to ring
          "action": "Click Kanban",
          "caption": "Kanban groups the same tickets into columns by state.",
          "alt": "Kanban view with the columns proposed, ready, assigned and in progress",
          "duration": 3200
        }
      ]
    }

Each step runs `ferris-idea drive --project <folder> <verb …>`, waits, takes
`ferris-idea drive screenshot` of the window as it draws itself (no screen recording), crops and
scales it, and writes it as WebP. With "spot", the element's bounds from `drive --json find` become
the spotlight of that step. Nothing is drawn or edited: frames are the window's own pixels.

Usage: record-tour.py <tour folder> --project <folder> [--bin <ferris-idea>] [--build "v1.6.0 release build"]

Needs a running window on that project with external driving on (the `ui` right, and `write` for
typing), and Pillow for WebP (`python3 -m pip install --user Pillow`).
"""
import argparse
import datetime
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time


def drive(binary, project, args, json_out=False):
    cmd = [binary, "drive", "--project", project] + (["--json"] if json_out else []) + list(args)
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    if r.returncode != 0:
        sys.exit(f"drive {' '.join(args)} failed ({r.returncode}): {r.stderr.strip() or r.stdout.strip()}")
    return r.stdout


def bounds_of(binary, project, locator):
    """The first match's bounds [x, y, w, h] in window points, or None when the driver gives none."""
    try:
        result = json.loads(drive(binary, project, ["find", locator], json_out=True))
    except json.JSONDecodeError:
        return None
    matches = result.get("matches") or result.get("result", {}).get("matches") or []
    if not matches:
        return None
    b = matches[0].get("bounds") or matches[0].get("visible_bounds")
    if isinstance(b, dict):
        b = [b.get("x"), b.get("y"), b.get("w", b.get("width")), b.get("h", b.get("height"))]
    return b if isinstance(b, list) and len(b) == 4 and all(isinstance(v, (int, float)) for v in b) else None


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("tour", type=pathlib.Path)
    ap.add_argument("--project", required=True)
    ap.add_argument("--bin", default=shutil.which("ferris-idea") or "ferris-idea")
    ap.add_argument("--build", help='what made the frames, e.g. "v1.6.0 release build"')
    a = ap.parse_args()
    try:
        from PIL import Image
    except ImportError:
        sys.exit("Pillow is needed: python3 -m pip install --user Pillow")

    script = json.loads((a.tour / "script.json").read_text())
    version = subprocess.run([a.bin, "--version"], capture_output=True, text=True).stdout.strip()
    build = a.build or version
    width = int(script.get("width", 1600))
    crop = script.get("crop", [0, 0, 1, 1])
    steps, size = [], None
    with tempfile.TemporaryDirectory(prefix="ferris-idea-tour-") as tmp:
        for i, step in enumerate(script["steps"], 1):
            if step.get("drive"):
                drive(a.bin, a.project, step["drive"])
            time.sleep(step.get("settle_ms", 500) / 1000)
            raw = pathlib.Path(tmp) / f"{i}.png"
            shot = json.loads(drive(a.bin, a.project, ["screenshot", str(raw)], json_out=True) or "{}")
            # Pixels per window point (2 on a Retina display), as the driver reports it.
            scale_px = float(shot.get("scale") or shot.get("result", {}).get("scale") or 1)
            img = Image.open(raw).convert("RGB")
            W, H = img.size
            box = (round(crop[0] * W), round(crop[1] * H), round((crop[0] + crop[2]) * W), round((crop[1] + crop[3]) * H))
            img = img.crop(box)
            scale = width / img.size[0]
            img = img.resize((width, round(img.size[1] * scale)), Image.LANCZOS)
            size = size or img.size
            if img.size != size:
                sys.exit(f"step {i}: frame size {img.size} differs from {size}; keep the window size fixed")
            name = f"{i}-{step.get('name', 'step')}.webp"
            img.save(a.tour / name, "WEBP", quality=82, method=6)
            entry = {k: step[k] for k in ("caption", "alt", "action", "duration") if k in step}
            entry["frame"] = name
            if step.get("spot"):
                b = bounds_of(a.bin, a.project, step["spot"])
                if b:
                    # Window points -> pixels of the screenshot -> per cent of the cropped frame.
                    px = scale_px
                    x0, y0 = b[0] * px - box[0], b[1] * px - box[1]
                    cw, ch = box[2] - box[0], box[3] - box[1]
                    entry["focus"] = {
                        "x": round(100 * x0 / cw, 1), "y": round(100 * y0 / ch, 1),
                        "w": round(100 * b[2] * px / cw, 1), "h": round(100 * b[3] * px / ch, 1),
                    }
                else:
                    print(f"step {i}: no bounds for {step['spot']}; add `focus` by hand or leave it out")
            steps.append(entry)
            print(f"step {i}: {name}")
    manifest = {
        "title": script["title"],
        "build": build,
        "recorded": datetime.date.today().isoformat(),
        "how": "ferris-idea drive, then ferris-idea drive screenshot after each step (docs/site/scripts/record-tour.py)",
        "project": script.get("project", ""),
        "width": size[0],
        "height": size[1],
        "steps": steps,
    }
    (a.tour / "tour.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    print(f"wrote {a.tour / 'tour.json'}: {len(steps)} steps; check every caption and alt text against the frames")


if __name__ == "__main__":
    main()
