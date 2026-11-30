#!/usr/bin/env bash
# Bootstrap the two Origins roles inside a newly created local PostgreSQL volume.

case "${TBG_ORIGINS_DB_NAME:-}" in
  tbg_origins|tbg_origins_test) ;;
  *) echo "Unsupported Origins database name" >&2; exit 1 ;;
esac

psql --no-psqlrc --quiet --set ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname postgres <<'SQL'
SET log_min_error_statement = 'panic';
\getenv db TBG_ORIGINS_DB_NAME
\getenv migrator_secret TBG_ORIGINS_PG_MIGRATOR_PASSWORD
\getenv runtime_secret TBG_ORIGINS_PG_RUNTIME_PASSWORD
CREATE ROLE tbg_origins_migrator LOGIN PASSWORD :'migrator_secret';
CREATE ROLE tbg_origins_runtime LOGIN PASSWORD :'runtime_secret';
CREATE DATABASE :"db" OWNER tbg_origins_migrator;
REVOKE ALL ON DATABASE :"db" FROM PUBLIC;
GRANT CONNECT ON DATABASE :"db" TO tbg_origins_runtime;
SQL
