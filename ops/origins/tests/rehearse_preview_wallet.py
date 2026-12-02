#!/usr/bin/env python3
"""Rehearse a tagged legacy preview upgrading through the normal operator CLI on a disposable DB."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from urllib.parse import unquote, urlparse


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous_server", "previous_content", "candidate_server", "candidate_content"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    env = os.environ.copy()
    for role in ("MIGRATOR", "RUNTIME"):
        url = env[f"TBG_ORIGINS_TEST_{role}_URL"]
        parsed = urlparse(url)
        if parsed.hostname not in ("127.0.0.1", "::1") or parsed.path != "/tbg_origins_test":
            raise SystemExit("A disposable loopback origins-db-fixture is required")
        key = "TBG_ORIGINS_MIGRATOR_URL" if role == "MIGRATOR" else "TBG_ORIGINS_DB_URL"
        env[key] = url

    def cli(binary, bundle, *args, ok=True):
        result = subprocess.run([binary, *args], env={**env, "TBG_ORIGINS_CONTENT_DIR": str(bundle)})
        if (result.returncode == 0) != ok:
            raise RuntimeError(f"Unexpected outcome of {args[0]} with {bundle.name}")

    migrator = urlparse(env["TBG_ORIGINS_MIGRATOR_URL"])
    container = env["TBG_ORIGINS_TEST_POSTGRES_CONTAINER"]

    def sql(query):
        return subprocess.check_output(
            ["docker", "exec", "-i", "-e", "PGPASSWORD", container,
             "psql", "-h", "127.0.0.1", "-U", migrator.username, "-d", "tbg_origins_test",
             "-XqAt", "-v", "ON_ERROR_STOP=1"],
            input=query, text=True, env={**env, "PGPASSWORD": unquote(migrator.password)},
        ).strip()

    def snapshot():
        return sql("""
            SELECT w.available,w.reserved,w.economy_revision,cb.balance,cb.economy_revision,a.appearance_id,
                   (SELECT count(*) FROM tbg_origins.wallet_transactions WHERE kind='preview_migration'),
                   (SELECT string_agg(delta_amount::text,',' ORDER BY delta_amount)
                      FROM tbg_origins.wallet_entries)
            FROM tbg_origins.wallet_accounts w
            JOIN tbg_origins.character_balances cb USING(world_id,character_id,currency_key)
            JOIN tbg_origins.preview_accounts a USING(world_id,character_id);
        """)

    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        assert sql("SELECT to_regclass('tbg_origins.worlds') IS NULL") == "t", "empty fixture required"
        cli(args.previous_server, args.previous_content, "migrate")
        cli(args.previous_server, args.previous_content, "issue", "--dev", tmp / "credential")
        sql("""
            UPDATE tbg_origins.character_balances SET balance=87,economy_revision=9;
            INSERT INTO tbg_origins.preview_accounts(world_id,character_id,key_digest,appearance_id)
            SELECT world_id,character_id,sha256('wallet-rehearsal'::bytea),'human_scout'
            FROM tbg_origins.characters;
        """)
        old = hashlib.sha256((args.previous_content / "catalog.json").read_bytes()).hexdigest()
        cli(args.candidate_server, args.previous_content, "migrate")
        assert sql("SELECT to_regclass('tbg_origins.wallet_accounts') IS NULL") == "t"
        cli(args.candidate_server, args.candidate_content, "rebind-catalog", old)
        damaged = tmp / "incomplete"
        shutil.copytree(args.candidate_content, damaged)
        (damaged / "ground-loot.json").unlink()
        cli(args.candidate_server, damaged, "migrate", ok=False)
        cli(args.candidate_server, args.candidate_content, "migrate")
        assert snapshot() == "87|0|10|87|9|human_scout|1|-87,87"
        sql("UPDATE tbg_origins.wallet_accounts SET available=60,reserved=27,economy_revision=11;")
        cli(args.candidate_server, args.candidate_content, "migrate")
        assert snapshot() == "60|27|11|87|9|human_scout|1|-87,87"
        print("PASS: legacy 87 at revision 9, one double-entry migration, 60 available + 27 reserved "
              "at revision 11 on replay, account retained, current incomplete bundle rejected.")


if __name__ == "__main__":
    main()
