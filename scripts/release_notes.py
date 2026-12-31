"""Render Veyra's GitHub release page or the notes for a main-branch push."""

import argparse
import os
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
REPO = os.environ.get("GITHUB_REPOSITORY", "v3ndettaaa/veyra")


def section(changelog, heading):
    marker = f"## {heading}"
    lines = changelog.splitlines()
    if lines.count(marker) != 1:
        raise ValueError(f"Expected exactly one {marker} in CHANGELOG.md")
    start = lines.index(marker) + 1
    end = next((i for i in range(start, len(lines)) if lines[i].startswith("## ")), len(lines))
    return "\n".join(lines[start:end]).strip()


def render(tag, version, changelog, previous):
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag) or tag != f"v{version}":
        raise ValueError(f"Tag {tag} must match workspace version v{version}")
    notes = section(changelog, tag)
    if not notes:
        raise ValueError(f"Add highlights under ## {tag} in CHANGELOG.md")
    repo = f"https://github.com/{REPO}"
    raw = f"https://raw.githubusercontent.com/{REPO}/{tag}"
    download = f"{repo}/releases/download/{tag}"
    image = f"Veyra-{tag}-x86_64.AppImage"
    archive = f"veyra-{tag}-x86_64-linux.tar.gz"
    notes = notes.replace("](docs/images/", f"]({raw}/docs/images/")
    history = f"{repo}/compare/{previous}...{tag}" if previous else f"{repo}/commits/{tag}"
    return f"""![Veyra • Linux Control Center]({raw}/docs/images/release-header.svg)

{notes}

## 📦 Downloads

**Linux · x86_64** &nbsp;·&nbsp; Wayland or X11 &nbsp;·&nbsp; Vulkan

| Choose your format | Download |
| --- | --- |
| Portable app | [**AppImage** ↗]({download}/{image}) |
| Manual installation | [**Linux archive** ↗]({download}/{archive}) |
| Delta updates for AppImage managers | [zsync metadata]({download}/{image}.zsync) |
| Verify either binary | [SHA-256 checksums]({download}/SHA256SUMS.txt) |

**Already using Veyra?** Open **Updates → Check for updates**.

<details>
<summary>Run the AppImage or verify a download</summary>

From the directory containing the AppImage, run

```bash
chmod +x {image}
./{image}
```

To verify a download, save `SHA256SUMS.txt` alongside the AppImage or archive and run

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt
```

Check that the file you downloaded is listed as `OK`.

</details>

[Full changelog]({history}) · [Installation guide]({repo}/blob/{tag}/README.md) · [Report an issue]({repo}/issues/new)"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", nargs="?", help="Release tag. Omit for a push summary.")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    changelog = (ROOT / "CHANGELOG.md").read_text()
    if not args.tag:
        notes = section(changelog, "Unreleased") or section(changelog, f"v{version}")
        ref = os.environ.get("GITHUB_SHA", "main")
        raw = f"https://raw.githubusercontent.com/{REPO}/{ref}"
        print(notes.replace("](docs/images/", f"]({raw}/docs/images/"))
        return
    previous = subprocess.run(
        ["git", "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", "--exclude", args.tag, "HEAD"],
        cwd=ROOT, capture_output=True, text=True, check=False,
    ).stdout.strip()
    print(render(args.tag, version, changelog, previous))


if __name__ == "__main__":
    main()
