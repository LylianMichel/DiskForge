#!/usr/bin/env bash
# Explicit Linux developer/CI fixture only, not installation or deployment.
# Usage: bash .../test-postgres-fixture.sh /path/to/postgresql-17/bin
set -euo pipefail
if [[ $# != 1 || $(id -u) == 0 ]]; then
  echo 'Supply one PostgreSQL 17 bin directory as a non-root user.' >&2
  exit 1
fi
BIN=$(realpath -- "$1")
for executable in postgres initdb pg_ctl psql; do
  [[ -x "$BIN/$executable" ]] || { echo 'Missing PostgreSQL fixture binary.' >&2; exit 1; }
done
"$BIN/postgres" --version | grep -Eq '^postgres \(PostgreSQL\) 17\.' || { echo 'PostgreSQL 17 required.' >&2; exit 1; }
command -v python3 >/dev/null
command -v cargo >/dev/null
command -v openssl >/dev/null  # synthetic HTTPS certificate integration tests

# Do not reuse any installed PostgreSQL cluster, database, DSN or login.
unset PGHOST PGHOSTADDR PGPORT PGDATABASE PGUSER PGPASSWORD PGOPTIONS PGSERVICE PGSERVICEFILE PGSSLMODE PGPASSFILE PGAPPNAME PGCONNECT_TIMEOUT PGDATA
umask 077
RUN=$(mktemp -d "${TMPDIR:-/tmp}/diskforge-pg-fixture.XXXXXXXX")
chmod 700 "$RUN"
cleanup(){
  if "$BIN/pg_ctl" -D "$RUN/data" status >/dev/null 2>&1; then
    if ! "$BIN/pg_ctl" -D "$RUN/data" -m fast -w stop >/dev/null 2>&1; then
      echo 'Fixture shutdown failed; private temporary data retained.' >&2
      return 1
    fi
  fi
  # Only the unique disposable directory created by this invocation.
  rm -rf -- "$RUN"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
python3 - "$RUN" <<'PY'
import os,secrets,sys
from pathlib import Path
root=Path(sys.argv[1])
for name in ('admin.secret','fixture.secret'):
    fd=os.open(root/name,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'w') as stream: stream.write(secrets.token_hex(24))
PY
"$BIN/initdb" -D "$RUN/data" --username=fixture_admin --pwfile="$RUN/admin.secret" \
  --auth-local=scram-sha-256 --auth-host=scram-sha-256 --no-locale --encoding=UTF8 \
  >"$RUN/init.log" 2>&1
PORT=$(python3 - <<'PY'
import socket
with socket.socket() as sock:
    sock.bind(('127.0.0.1',0))
    print(sock.getsockname()[1])
PY
)
# Explicit TCP loopback only; disable Unix sockets and public listen addresses.
"$BIN/pg_ctl" -D "$RUN/data" -l "$RUN/server.log" \
  -o "-h 127.0.0.1 -p $PORT -c unix_socket_directories='' -c max_connections=12 -c shared_buffers=16MB -c fsync=on -c synchronous_commit=on -c log_statement=none" -w start >/dev/null
python3 - "$BIN" "$RUN" "$PORT" <<'PY'
from pathlib import Path
import subprocess,sys,os
bin,root,port=sys.argv[1:]
pw=Path(root,'fixture.secret').read_text()
assert len(pw)==48 and all(c in '0123456789abcdef' for c in pw)
sql=f"CREATE ROLE df_homecloud_fixture LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '{pw}';\nCREATE DATABASE df_homecloud_fixture OWNER df_homecloud_fixture;\n"
subprocess.run([bin+'/psql','-X','-h','127.0.0.1','-p',port,'-U','fixture_admin','-d','postgres','-q','-v','ON_ERROR_STOP=1'],
  input=sql,text=True,env={**os.environ,'PGPASSFILE':'/dev/null','PGPASSWORD':Path(root,'admin.secret').read_text()},
  stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True)
PY
# The normal tests have no implicit DB; this feature suite requires the
# explicit, generated fixture environment below. No database URL/secret argv.
MANIFEST=$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/../Cargo.toml")
DISKFORGE_PG_FIXTURE=1 DISKFORGE_PG_FIXTURE_PORT="$PORT" \
DISKFORGE_PG_FIXTURE_PASSWORD="$(cat "$RUN/fixture.secret")" \
cargo test --release --locked --offline --manifest-path "$MANIFEST" \
  --features postgres-metadata,loopback-server,loopback-client
