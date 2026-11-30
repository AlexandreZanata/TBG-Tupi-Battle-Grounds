#!/usr/bin/env python3
"""Turn a successful main desktop build into its version's single tag and exact-byte publication.

Runs in native-release.yml after the Linux and Windows main builds. The tag is
created once from a commit still on main; the publication is a tag-ref run that
promotes this run's artifacts, so the published bytes are the tested bytes.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess

from classic_changes import fetch_commit
from native_release_policy import client_version, native_changes, release_relevant

WORKFLOW = 'native-release.yml'


class GitHub:
    def __init__(self, repository):
        self.repository = repository

    def api(self, path, *args):
        result = subprocess.run(['gh', 'api', f'repos/{self.repository}/{path}', *args],
                                text=True, capture_output=True)
        if result.returncode != 0:
            if 'HTTP 404' in result.stderr:
                return None
            if 'HTTP 422' in result.stderr:
                raise FileExistsError(result.stderr.strip())
            raise RuntimeError(result.stderr.strip())
        return json.loads(result.stdout) if result.stdout.strip() else {}

    def tag_target(self, tag):
        ref = self.api(f'git/ref/tags/{tag}')
        if ref is None:
            return None
        target = ref['object']
        if target['type'] == 'tag':
            target = self.api(f"git/tags/{target['sha']}")['object']
        return target['sha']

    def on_main(self, sha):
        compare = self.api(f'compare/main...{sha}')
        return compare is not None and compare['status'] in {'behind', 'identical'}

    def changed(self, base, head):
        compare = self.api(f'compare/{base}...{head}')
        if compare is None or compare['status'] not in {'ahead', 'identical'}:
            return None
        fetch_commit(base)
        fetch_commit(head)
        return native_changes(base, head)

    def create_tag(self, tag, sha):
        self.api('git/refs', '-X', 'POST', '-f', f'ref=refs/tags/{tag}', '-f', f'sha={sha}')

    def published(self, tag):
        release = self.api(f'releases/tags/{tag}')
        names = {asset['name'] for asset in (release or {}).get('assets', [])}
        return bool(release) and not release.get('draft') and {'tbg-native-release.json', 'native-provenance.jsonl'} <= names

    def dispatch(self, tag, run_id):
        # workflow_dispatch is the one event GITHUB_TOKEN may start (actions: write).
        self.api(f'actions/workflows/{WORKFLOW}/dispatches', '-X', 'POST', '-f', f'ref={tag}',
                 '-f', 'inputs[publish]=true', '-f', f'inputs[promotion_run]={run_id}')


def scope(github, sha, before, version):
    if not github.on_main(sha):
        raise SystemExit(f'{sha} is no longer on main; refusing to schedule a desktop release build.')
    changed = github.changed(before, sha)
    if changed is None:
        raise SystemExit('Cannot establish the Classic desktop inputs in the main push.')
    if not release_relevant(changed):
        return False
    tag = 'v' + version
    target = github.tag_target(tag)
    if target is None:
        return True
    if target == sha:
        return not github.published(tag)
    changed = github.changed(target, sha)
    if changed is None or release_relevant(changed):
        raise SystemExit(f'Version contention: {tag} already names {target} and shipped inputs changed since; '
                         'bump crates/tbg-client/Cargo.toml in a reviewed pull request.')
    return False


def release(github, sha, version, run_id):
    tag = 'v' + version
    if not github.on_main(sha):
        raise SystemExit(f'{sha} is no longer on main; refusing to dispatch {tag}.')
    target = github.tag_target(tag)
    if target is None:
        try:
            github.create_tag(tag, sha)
        except FileExistsError:
            target = github.tag_target(tag)
            if target != sha:
                raise SystemExit(f'Version contention: {tag} was just created for {target}; bump the client version.')
        github.dispatch(tag, run_id)
        return f'tagged {tag} at {sha} and dispatched its publication'
    if target == sha:
        if github.published(tag):
            return f'{tag} is already published from this source'
        github.dispatch(tag, run_id)
        return f'{tag} names this source but is not fully published; dispatched again'
    paths = github.changed(target, sha)
    if paths is not None and not release_relevant(paths):
        return f'{tag} already covers the shipped inputs of {sha}; nothing to publish'
    raise SystemExit(f'Version contention: {tag} already names {target} and shipped inputs changed since; '
                     'bump crates/tbg-client/Cargo.toml in a reviewed pull request.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='?', choices=['scope', 'release'], default='release')
    args = parser.parse_args()
    github = GitHub(os.environ['GITHUB_REPOSITORY'])
    source, version = os.environ['SOURCE_SHA'], client_version()
    if args.command == 'scope':
        build = scope(github, source, os.environ['SOURCE_BASE'], version)
        with Path(os.environ['GITHUB_OUTPUT']).open('a') as stream:
            stream.write(f'build={str(build).lower()}\n')
    else:
        print(release(github, source, version, os.environ['NATIVE_BUILD_RUN']))


if __name__ == '__main__':
    main()
