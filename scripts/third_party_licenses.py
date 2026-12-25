"""Writes the licence texts of all libraries and fonts inside the app and md-cli, for Windows and Linux.
Run in the repository root: python scripts/third_party_licenses.py <target file>"""
import argparse
import json
import pathlib
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("target_file", type=pathlib.Path)
target_file = parser.parse_args().target_file

crates, used = {}, set()
for target in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", target], encoding="utf-8"))
    crates |= {crate["id"]: crate for crate in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    # Only what ends up in the programs: no libraries used just for building or testing.
    todo, reached = list(metadata["workspace_members"]), set()
    while todo:
        crate_id = todo.pop()
        if crate_id not in reached:
            reached.add(crate_id)
            todo += [dep["pkg"] for dep in nodes[crate_id]["deps"]
                     if any(kind["kind"] is None for kind in dep["dep_kinds"])]
    used |= reached - set(metadata["workspace_members"])

names_by_text, without_file = {}, []
for crate in sorted((crates[crate_id] for crate_id in used), key=lambda crate: (crate["name"], crate["version"])):
    folder = pathlib.Path(crate["manifest_path"]).parent
    name = f'{crate["name"]} {crate["version"]} ({crate["license"] or "see text"})'
    files = [f for f in sorted(folder.rglob("*"))
             if f.is_file() and f.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache")
             and (f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"))
                  or f.parent.name == "fonts")]
    for f in files:
        text = f.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
        names_by_text.setdefault(text, []).append(
            name if f.parent == folder else f"{name}: {f.relative_to(folder).as_posix()}")
    if not files:
        without_file.append(
            f'{name}\n    {", ".join(crate["authors"]) or "no authors given"}\n    {crate["repository"] or ""}')

# A wrong filter would leave texts out without any error: a library of a library, a font, a build tool.
listed = "\n".join(sum(names_by_text.values(), []))
assert "rustls " in listed and "OFL.txt" in listed, "licence texts are missing"
assert not any(crates[crate_id]["name"] == "cc" for crate_id in used), "build tools are not part of the programs"

separator = "=" * 80
sections = ["MetaboliteDetector contains the following libraries and fonts."]
if without_file:
    sections.append("Packages without a licence file of their own:\n\n" + "\n".join(without_file))
sections += ["\n".join(names) + "\n\n" + text for text, names in names_by_text.items()]
target_file.write_text(f"\n\n{separator}\n\n".join(sections) + "\n", "utf-8", newline="\n")
print(f"{len(used)} libraries, {len(names_by_text)} texts, {len(without_file)} without a licence file")
