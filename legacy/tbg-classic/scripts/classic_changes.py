"""Compare reviewed Classic trees independently of their location in Git."""
import os
import re
import subprocess
from pathlib import Path

CLASSIC_PATH = "legacy/tbg-classic"
ROOT_ONLY = (".gitattributes", ".github", ".gitignore", "archive")


def repository_root():
    return Path(subprocess.check_output(
        ["git", "rev-parse", "--show-toplevel"], text=True
    ).strip())


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root)


def fetch_commit(sha):
    """Make an exact GitHub source available without fetching unrelated history."""
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("Classic candidate requires its full Git commit SHA")
    root = repository_root()
    probe = subprocess.run(
        ["git", "cat-file", "-e", sha + "^{commit}"], cwd=root,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    if probe.returncode:
        subprocess.run(
            ["git", "fetch", "--no-tags", "--no-write-fetch-head", "--filter=blob:none",
             "--depth=1", "origin", sha],
            cwd=root, check=True,
        )


def resolve_commit(root, ref):
    return git(root, "rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}").decode().strip()


def classic_tree(root, ref):
    return tree_for_commit(root, resolve_commit(root, ref))


def tree_for_commit(root, commit):
    if git(root, "ls-tree", "-d", commit, "--", CLASSIC_PATH):
        return f"{commit}:{CLASSIC_PATH}"
    historical = git(root, "ls-tree", "-d", "--name-only", commit, "--", "crates/tbg-core", "crates/tbg-client")
    if set(historical.splitlines()) == {b"crates/tbg-core", b"crates/tbg-client"}:
        return f"{commit}^{{tree}}"
    raise ValueError(f"No Classic source tree at {commit}")


def changed_paths(base, head="HEAD", *, common_paths=()):
    """Return Classic-relative changed paths plus explicitly shared root inputs."""
    root = repository_root()
    diff = ("diff", "--name-only", "-z", "--no-renames")
    base = resolve_commit(root, base)
    head = resolve_commit(root, head)
    old = tree_for_commit(root, base)
    new = tree_for_commit(root, head)
    scope = [".", *(f":(top,exclude){path}" for path in ROOT_ONLY)]
    paths = set(os.fsdecode(git(root, *diff, old, new, "--", *scope)).split("\0"))
    if common_paths:
        # Historical root input names also appear in the old Classic tree. Use
        # only their real repository-root changes across the relocation.
        paths.difference_update(common_paths)
        paths.update(os.fsdecode(git(root, *diff, base, head, "--", *common_paths)).split("\0"))
    paths.discard("")
    return sorted(paths)
