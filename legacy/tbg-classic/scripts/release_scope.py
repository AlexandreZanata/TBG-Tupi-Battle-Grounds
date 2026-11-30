"""Select real Classic changes since the last published candidate."""
import json
import os
import re
import subprocess
from pathlib import Path

import classic_changes

COMMON_PATHS = ('.gitattributes',)


def gh(path):
    return json.loads(subprocess.check_output(['gh', 'api', path], text=True))


def last_candidate(repository, prefix):
    tag_pattern = re.compile(re.escape(prefix) + r'-[0-9a-f]{40}')
    tags = []
    page = 1
    while True:
        releases = gh(f'repos/{repository}/releases?per_page=100&page={page}')
        tags.extend(
            release for release in releases
            if not release.get('draft') and tag_pattern.fullmatch(release.get('tag_name', ''))
        )
        if len(releases) < 100:
            break
        page += 1
    newest = max(tags, key=lambda release: release['published_at'], default=None)
    return newest['tag_name'].split('-', 1)[1] if newest else None


def changed_paths(repository, prefix, head):
    base = last_candidate(repository, prefix)
    if base is None:
        raise ValueError(f"No published Classic {prefix} candidate to compare")
    if base == head:
        return []
    compare = gh(f'repos/{repository}/compare/{base}...{head}')
    if compare.get('status') != 'ahead' or compare.get('merge_base_commit', {}).get('sha') != base:
        raise ValueError(f"Published Classic {prefix} candidate is not an ancestor of {head}")
    # GitHub caps compare file lists. Fetch the checked commit and compare the
    # precise scoped trees, even across the large Classic relocation.
    classic_changes.fetch_commit(base)
    return classic_changes.changed_paths(base, head, common_paths=COMMON_PATHS)


def decide(prefix, relevant, label):
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    # workflow_run does not carry the originating push's before SHA. Requiring
    # a Classic delta against main's first parent keeps Origins-only events
    # out of release selection, including when older Classic work is pending.
    try:
        current = classic_changes.changed_paths(head + '^1', head, common_paths=COMMON_PATHS)
    except subprocess.CalledProcessError as error:
        raise ValueError(f"Cannot compare main commit {head} with its first parent") from error
    paths = changed_paths(os.environ['GITHUB_REPOSITORY'], prefix, head) if current else []
    value = 'true' if relevant(paths) else 'false'
    if output := os.environ.get('GITHUB_OUTPUT'):
        with Path(output).open('a') as stream:
            stream.write('deployable=' + value + '\n')
    basis = f'{len(paths)} paths since the published Classic candidate' if current else 'no Classic or shared input in this main commit'
    print(f'{label} changed: {value} ({basis})')
