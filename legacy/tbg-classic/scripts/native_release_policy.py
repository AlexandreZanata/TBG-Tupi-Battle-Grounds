"""Which changes need a new desktop version, read from the reviewed sources."""
import fnmatch
import re
import tomllib
from pathlib import Path

from classic_changes import changed_paths, classic_tree, git, repository_root

ROOT = Path(__file__).resolve().parents[1]
NATIVE_COMMON_PATHS = ('.gitattributes', '.github/cargo-windows-release.toml')
NOTICE = 'THIRD_PARTY_NOTICES.md'
# The P01 README link repair changed this one bundled notice without altering
# any license terms. Exempt only the exact mode/object pair across the move.
RELOCATED_NOTICE = (
    b'100644 blob 7c4bb0b7b6a0e6a1771d939b3f975859437b16c2',
    b'100644 blob c95b7394553ce6a0a058028c3ec950cab6ee69d2',
)
# Inputs that change the shipped packages. The workflow, guards and tests also
# rebuild packages (native-release.yml paths) but never need a new version alone.
RELEASE_PREFIXES = ('crates/tbg-client/', 'crates/tbg-core/', 'crates/tbg-update/', 'deploy/native/', 'docs/patches/')
RELEASE_FILES = {'Cargo.toml', 'Cargo.lock', '.gitattributes', 'rust-toolchain.toml', 'LICENSE',
                 'THIRD_PARTY_NOTICES.md', '.github/cargo-windows-release.toml', 'scripts/package-native.py',
                 'scripts/native-release-manifest.py', 'scripts/package-appimage.sh', 'scripts/install-linux.sh',
                 'scripts/managed-bootstrap.sh'}
RELEASE_GLOBS = ('scripts/*windows*.ps1',)
NOT_SHIPPED = ('/tests/', '/examples/', '/benches/')


def release_relevant(paths):
    def shipped(path):
        if path in RELEASE_FILES or any(fnmatch.fnmatchcase(path, glob) for glob in RELEASE_GLOBS):
            return True
        return path.startswith(RELEASE_PREFIXES) and not any(part in path for part in NOT_SHIPPED)
    return any(shipped(path) for path in paths)


def native_changes(base, head='HEAD'):
    paths = changed_paths(base, head, common_paths=NATIVE_COMMON_PATHS)
    if NOTICE not in paths:
        return paths
    root = repository_root()
    old, new = classic_tree(root, base), classic_tree(root, head)
    if old.endswith('^{tree}') and not new.endswith('^{tree}'):
        objects = tuple(git(root, 'ls-tree', ref, '--', NOTICE).partition(b'\t')[0] for ref in (old, new))
        if objects == RELOCATED_NOTICE:
            paths.remove(NOTICE)
    return paths


def client_version(root=ROOT):
    return tomllib.loads((Path(root)/'crates/tbg-client/Cargo.toml').read_text())['package']['version']


def notes_version(root=ROOT):
    """The version deploy/native/RELEASE-NOTES.md was written for (its title line)."""
    title = (Path(root)/'deploy/native/RELEASE-NOTES.md').read_text().splitlines()[0]
    match = re.match(r'TBG (\S+) ', title)
    return match[1] if match else None
