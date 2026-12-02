#!/usr/bin/env python3
"""Publish the committed replacement tree to the target repository, without force."""

import argparse
import base64
import datetime
import json
import os
from pathlib import Path
import re
import subprocess
import urllib.request


ROOT = Path(__file__).resolve().parents[1]
REPOSITORY = "Anon-deisu/mindustry-rust"
API = f"https://api.github.com/repos/{REPOSITORY}/git"
GIT_ENV = {**os.environ, "GIT_NO_LAZY_FETCH": "1", "GIT_TERMINAL_PROMPT": "0", "GCM_INTERACTIVE": "never"}


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=ROOT, env=GIT_ENV)


def identity(line: str) -> dict:
    match = re.fullmatch(r"(.*) <([^>]*)> (\d+) ([+-]\d{4})", line)
    name, email, timestamp, zone = match.groups()
    minutes = int(zone[1:3]) * 60 + int(zone[3:5])
    if zone[0] == "-":
        minutes = -minutes
    timezone = datetime.timezone(datetime.timedelta(minutes=minutes))
    date = datetime.datetime.fromtimestamp(int(timestamp), timezone).isoformat()
    return {"name": name, "email": email, "date": date}


class GitHub:
    def __init__(self, proxy=None):
        result = subprocess.run(
            ["git", "credential", "fill"],
            input="protocol=https\nhost=github.com\n\n",
            text=True,
            capture_output=True,
            check=True,
            cwd=ROOT,
            env=GIT_ENV,
        )
        credential = dict(line.split("=", 1) for line in result.stdout.splitlines())
        self.token = credential["password"]
        proxies = {} if proxy is None else {"http": proxy, "https": proxy}
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler(proxies))

    def request(self, path: str, payload=None, method=None):
        request = urllib.request.Request(
            API + path,
            data=None if payload is None else json.dumps(payload, ensure_ascii=False).encode("utf-8"),
            headers={
                "Authorization": "Bearer " + self.token,
                "Accept": "application/vnd.github+json",
                "Content-Type": "application/json",
                "User-Agent": "mindustry-rust-repository-sync",
                "X-GitHub-Api-Version": "2022-11-28",
            },
            method=method,
        )
        with self.opener.open(request, timeout=180) as response:
            return json.load(response)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true", help="Create the full tree and advance remote main non-forcibly.")
    parser.add_argument("--proxy", metavar="URL", help="Use an explicitly selected HTTP(S) proxy for this invocation.")
    args = parser.parse_args()

    head = git("rev-parse", "HEAD").decode().strip()
    header, message = git("cat-file", "commit", head).decode("utf-8").split("\n\n", 1)
    fields = [line.split(" ", 1) for line in header.splitlines()]
    parents = [value for key, value in fields if key == "parent"]
    metadata = dict(fields)
    if len(parents) != 1 or "gpgsig" in metadata:
        raise ValueError("Publish a single-parent, unsigned progress commit.")

    github = GitHub(args.proxy)
    remote = github.request("/ref/heads/main")["object"]["sha"]
    print(f"Target: https://github.com/{REPOSITORY}/tree/main")
    print(f"Remote: {remote}")
    print(f"Local:  {head}")
    if head == remote:
        print("The committed tree is already synchronized.")
        return
    if parents != [remote]:
        raise ValueError("Remote main must be the direct parent of the local progress commit.")

    records = git("ls-tree", "-rz", "--full-tree", head).split(b"\0")[:-1]
    print(f"Replacement tree: {metadata['tree']} ({len(records)} files)")
    if not args.publish:
        print("Read-only inspection complete; add --publish to synchronize.")
        return

    entries = []
    for record in records:
        info, path = record.split(b"\t", 1)
        mode, kind, sha = info.decode().split()
        if kind != "blob":
            raise ValueError("The replacement repository must contain files, not nested Git repositories.")
        content = git("cat-file", "blob", sha)
        entry = {"path": path.decode("utf-8"), "mode": mode, "type": kind}
        try:
            entry["content"] = content.decode("utf-8")
        except UnicodeDecodeError:
            blob = github.request("/blobs", {"content": base64.b64encode(content).decode("ascii"), "encoding": "base64"})
            if blob["sha"] != sha:
                raise ValueError("Uploaded binary blob differs from the local Git object.")
            entry["sha"] = sha
        entries.append(entry)

    # No base_tree: this is the complete replacement, not a patch over the old code.
    # GitHub rejects POST /trees with zero entries. Its commit endpoint accepts
    # Git's canonical empty-tree object directly.
    tree = github.request("/trees", {"tree": entries}) if entries else {"sha": "4b825dc642cb6eb9a060e54bf8d69288fbee4904"}
    if tree["sha"] != metadata["tree"]:
        raise ValueError("Uploaded tree differs from the local committed tree.")
    commit = github.request("/commits", {
        "message": message,
        "tree": tree["sha"],
        "parents": parents,
        "author": identity(metadata["author"]),
        "committer": identity(metadata["committer"]),
    })
    if commit["sha"] != head:
        raise ValueError(f"Uploaded commit {commit['sha']} differs from local {head}; remote main was not changed.")
    github.request("/refs/heads/main", {"sha": head, "force": False}, "PATCH")
    published = github.request("/ref/heads/main")["object"]["sha"]
    if published != head:
        raise ValueError("Remote main changed during synchronization.")
    git("update-ref", "refs/remotes/origin/main", head)
    print(f"Published and verified: {head}")


if __name__ == "__main__":
    main()
