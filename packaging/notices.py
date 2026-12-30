"""Collect dependency notices from the Cargo registry used by this build."""
import json
import pathlib
import subprocess
import platform

target = platform.machine() + "-unknown-linux-gnu"
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
    "--filter-platform", target,
]))
notices = {}
for package in metadata["packages"]:
    if not package["source"]:
        continue
    label = f'{package["name"]} {package["version"]}'
    print(label, package["license"] or "See upstream license", package["repository"] or "")
    root = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(root.iterdir()):
        if file.name.upper().startswith(("LICENSE", "LICENCE", "NOTICE", "COPYING")) and file.is_file():
            body = file.read_text(errors="replace").strip()
            notices.setdefault(body, []).append(label)
for body, packages in notices.items():
    print("\n", ", ".join(packages), "\n\n", body, sep="")
