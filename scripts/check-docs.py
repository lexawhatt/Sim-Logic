#!/usr/bin/env python3
"""Check public Markdown links and test Rust snippets as external consumers."""

import argparse
import json
import shlex
import shutil
import tempfile
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parent.parent


def prose(path):
    """Omit fenced examples: their strings are not documentation links."""
    lines = []
    fence = None
    for line in path.read_text(encoding="utf-8").splitlines():
        marker = re.match(r"^\s*(`{3,}|~{3,})", line)
        if marker:
            token = marker.group(1)
            if fence is None:
                fence = token
            elif token[0] == fence[0] and len(token) >= len(fence):
                fence = None
            lines.append("")
        else:
            lines.append(line if fence is None else "")
    return lines


def heading_ids(path):
    ids = set()
    counts = {}
    for line in prose(path):
        match = re.match(r"^#{1,6}\s+(.+?)\s*#*\s*$", line)
        if not match:
            continue
        heading = match.group(1).lower()
        base = re.sub(r"[^\w\- ]", "", heading).replace(" ", "-")
        count = counts.get(base, 0)
        counts[base] = count + 1
        ids.add(f"{base}-{count}" if count else base)
    return ids


def check_links():
    files = [ROOT / "README.md", ROOT / "CHANGELOG.md", ROOT / "examples/README.md"]
    files.extend(sorted((ROOT / "DOCUMENTATION").rglob("*.md")))
    files.extend(sorted((ROOT / "tests/assets").rglob("*.md")))
    files.extend(sorted((ROOT / "src/rendering/easter_eggs/assets").rglob("*.md")))
    failures = []
    for path in files:
        for number, line in enumerate(prose(path), 1):
            # Keep both the image and its enclosing lesson link visible.
            line = re.sub(r"\[(!\[[^\]]*\]\([^)]+\))\]\(", r"\1 [](", line)
            for match in re.finditer(r'\[[^\]]*\]\(([^\s)]+)(?:\s+"[^"]*")?\)', line):
                link = match.group(1).strip("<>")
                parts = urlsplit(link)
                if parts.scheme or parts.netloc:
                    continue
                target = (path.parent / unquote(parts.path)).resolve() if parts.path else path
                problem = None
                if not target.exists():
                    problem = "missing target"
                elif parts.fragment and target.suffix == ".md":
                    if unquote(parts.fragment) not in heading_ids(target):
                        problem = "missing heading"
                if problem:
                    failures.append(f"{path.relative_to(ROOT)}:{number}: {problem}: {link}")
    if failures:
        raise RuntimeError("\n".join(failures))
    print(f"Local documentation links: {len(files)} files passed.", flush=True)


# Keep each consumer as small as the documented setup. A block may opt into
# another feature set with an HTML comment directly above its opening fence.
FEATURES = {
    "README.md": ("desktop",),
    "DOCUMENTATION/guides/Desktop-Overlay.md": ("desktop",),
    "DOCUMENTATION/guides/Audio-Output.md": ("audio",),
    "DOCUMENTATION/rendering/Text.md": ("headless-text",),
}


def rust_blocks():
    documents = [ROOT / "README.md", ROOT / "examples/README.md", *sorted((ROOT / "DOCUMENTATION").rglob("*.md"))]
    fence = re.compile(r"^[ \t]*```rust([^\n]*)\n(.*?)^[ \t]*```[ \t]*$", re.MULTILINE | re.DOTALL)
    for document in documents:
        name = document.relative_to(ROOT).as_posix()
        source = document.read_text(encoding="utf-8")
        for match in fence.finditer(source):
            number = source[:match.start()].count("\n") + 1
            mode, body = match.groups()
            if mode not in ("", ",no_run"):
                raise RuntimeError(f"{name}:{number}: unsupported or skipped Rust test: {mode}")
            before = source[:match.start()].rstrip().splitlines()[-1:]
            directive = re.fullmatch(r"<!-- (features|run-with): (.+) -->", before[0] if before else "")
            features = FEATURES.get(name, ())
            fixture = None
            if directive:
                kind, value = directive.groups()
                if kind == "features":
                    features = tuple(value.split(","))
                else:
                    fixture = ROOT / value
                    if not fixture.is_file() or mode != ",no_run":
                        raise RuntimeError(f"{name}:{number}: invalid run-with fixture")
            yield features, f"{name}:{number}", mode, body, fixture


def check_catalog(metadata):
    """Every example has a command that selects its declared features."""
    package = next(p for p in metadata["packages"] if p["name"] == "sim-logic")
    targets = {t["name"]: t for t in package["targets"] if "example" in t["kind"]}
    catalog = (ROOT / "examples/README.md").read_text(encoding="utf-8")
    commands = re.findall(r"`(cargo run [^`\n]+)`", catalog)
    seen = set()
    for command in commands:
        args = shlex.split(command)
        if "--example" not in args or "--locked" not in args:
            raise RuntimeError(f"Expected a locked example command: {command}")
        name = args[args.index("--example") + 1]
        if name not in targets or name in seen:
            raise RuntimeError(f"Missing Cargo target or duplicate catalog entry: {name}")
        seen.add(name)
        features = set() if "--no-default-features" in args else set(package["features"]["default"])
        if "--features" in args:
            features.update(args[args.index("--features") + 1].split(","))
        missing = set(targets[name].get("required-features", ())) - features
        if missing or features - package["features"].keys():
            raise RuntimeError(f"Wrong feature selection for {name}: {features}")
    if missing := targets.keys() - seen:
        raise RuntimeError(f"Add these examples to the catalog: {sorted(missing)}")
    intro = (ROOT / "DOCUMENTATION/Getting-Started.md").read_text(encoding="utf-8")
    for name in ("first_light", "first_tick"):
        program = (ROOT / f"examples/{name}.rs").read_text(encoding="utf-8")
        if f"\n{program}```" not in intro:
            raise RuntimeError(f"The tutorial listing differs from examples/{name}.rs")
    print(f"Project catalog: {len(seen)} commands and two starter listings passed.", flush=True)


def check_programs(target):
    groups = {}
    for features, *example in rust_blocks():
        groups.setdefault(features, []).append(example)
    for features, examples in sorted(groups.items()):
        profile = ",".join(features) or "headless"
        print(f"Testing {len(examples)} Markdown blocks ({profile})", flush=True)
        # A real consumer catches accidental imports of transitive crates and
        # missing derive paths. Seed with the repository lockfile, then let
        # Cargo record the consumer itself and prune unused dependencies.
        with tempfile.TemporaryDirectory(prefix="sim-logic-docs-") as directory:
            project = Path(directory)
            shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
            manifest = project / "Cargo.toml"
            manifest.write_text(f"""[package]
name = "sim-logic-docs"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies.sim-logic]
path = {json.dumps(str(ROOT))}
default-features = false
features = {json.dumps(features)}

[profile.dev]
debug = "line-tables-only"
incremental = false
""", encoding="utf-8")
            bins = project / "src" / "bin"
            bins.mkdir(parents=True)
            docs = []
            programs = {}
            for index, (location, mode, body, fixture) in enumerate(examples):
                docs.append(f"## {location}\n\n```rust{mode}\n{body}```\n")
                if fixture:
                    program = f"fixture_{index}"
                    (bins / f"{program}.rs").write_text(body, encoding="utf-8")
                    programs[program] = [fixture]
                print(f"  {location} ({'compile' if mode and not fixture else 'run'})")
            if not features:
                shutil.copyfile(ROOT / "examples/two_worlds.rs", bins / "two_worlds.rs")
                programs["two_worlds"] = []
            (project / "src/lib.rs").write_text('#![doc = include_str!("examples.md")]\n', encoding="utf-8")
            (project / "src/examples.md").write_text("\n".join(docs), encoding="utf-8")
            options = ["--manifest-path", manifest, "--target-dir", target]
            subprocess.run(["cargo", "test", "--doc", *options], cwd=ROOT, check=True)
            for binary, arguments in programs.items():
                subprocess.run(["cargo", "run", "--locked", *options, "--bin", binary, "--", *arguments],
                               cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--examples", action="store_true", help="also check the exact Markdown Rust programs")
    parser.add_argument("--catalog", action="store_true", help="check Cargo example names, features and starter listings")
    args = parser.parse_args()
    check_links()
    if args.catalog or args.examples:
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"], cwd=ROOT,
        ))
        check_catalog(metadata)
        if args.examples:
            check_programs(metadata["target_directory"])


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
