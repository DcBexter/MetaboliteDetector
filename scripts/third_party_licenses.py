"""Writes the licence texts of all libraries and fonts inside the app and md-cli, for Windows and Linux.
Run in the repository root: python scripts/third_party_licenses.py <target file>"""
import json
import pathlib
import subprocess
import sys

crates, used = {}, set()
for system in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"):
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", system], encoding="utf-8"))
    crates |= {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    # Only what ends up in the programs: no libraries used just for building or testing.
    todo, found = list(meta["workspace_members"]), set()
    while todo:
        i = todo.pop()
        if i not in found:
            found.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    used |= found - set(meta["workspace_members"])

texts, bare = {}, []
for p in sorted((crates[i] for i in used), key=lambda p: (p["name"], p["version"])):
    base = pathlib.Path(p["manifest_path"]).parent
    name = f'{p["name"]} {p["version"]} ({p["license"] or "see text"})'
    files = [f for f in sorted(base.rglob("*"))
             if f.is_file() and f.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache")
             and (f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"))
                  or f.parent.name == "fonts")]
    for f in files:
        text = f.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
        texts.setdefault(text, []).append(name if f.parent == base else f"{name}: {f.relative_to(base).as_posix()}")
    if not files:
        bare.append(f'{name}\n    {", ".join(p["authors"]) or "no authors given"}\n    {p["repository"] or ""}')

# A wrong filter would leave texts out without any error: a library of a library, a font, a build tool.
listed = "\n".join(sum(texts.values(), []))
assert "rustls " in listed and "OFL.txt" in listed, "licence texts are missing"
assert not any(crates[i]["name"] == "cc" for i in used), "build tools are not part of the programs"

line = "=" * 80
out = ["MetaboliteDetector contains the following libraries and fonts."]
if bare:
    out.append("Packages without a licence file of their own:\n\n" + "\n".join(bare))
out += ["\n".join(names) + "\n\n" + text for text, names in texts.items()]
pathlib.Path(sys.argv[1]).write_text(f"\n\n{line}\n\n".join(out) + "\n", "utf-8", newline="\n")
print(f"{len(used)} libraries, {len(texts)} texts, {len(bare)} without a licence file")
