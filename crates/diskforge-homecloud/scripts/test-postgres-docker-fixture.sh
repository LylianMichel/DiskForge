#!/usr/bin/env bash
# Explicit Linux CI-only disposable PostgreSQL fixture. No user DB/DSN/volume.
# Host network is necessary for the adapter's strict inet_server_addr/port
# checks. No Docker port publishing; explicit PostgreSQL 127.0.0.1 bind.
set -euo pipefail
[[ $# == 0 ]] || { echo 'No arguments or external database configuration accepted.' >&2; exit 1; }
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_OS:-}" == Linux && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]] || { echo 'Docker fixture is only for the isolated Linux CI runner; use the local PostgreSQL script elsewhere.' >&2; exit 1; }
command -v docker >/dev/null
unset DOCKER_HOST DOCKER_CONTEXT
DOCKER=(docker --host unix:///var/run/docker.sock)
[[ "$("${DOCKER[@]}" info --format '{{.OSType}}')" == linux ]] || exit 1
command -v python3 >/dev/null
command -v cargo >/dev/null
command -v openssl >/dev/null

# Official manifest verified against Docker-Content-Digest and SHA256 body.
IMAGE='postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8'
unset PGHOST PGHOSTADDR PGPORT PGDATABASE PGUSER PGPASSWORD PGOPTIONS PGSERVICE PGSERVICEFILE PGSSLMODE PGPASSFILE PGAPPNAME PGCONNECT_TIMEOUT PGDATA
umask 077
RUN=$(mktemp -d "${TMPDIR:-/tmp}/diskforge-pg-docker-fixture.XXXXXXXX")
chmod 700 "$RUN"
CID=''
cleanup(){
  local previous=$? cleanup_failed=0 remaining=''
  if [[ "$CID" =~ ^[a-f0-9]{64}$ ]]; then
    # Stop only this uniquely created --rm fixture. If auto-remove already
    # happened, an exact filtered list may confirm absence without inspect.
    if ! "${DOCKER[@]}" stop --time 10 "$CID" >/dev/null 2>&1; then
      if ! "${DOCKER[@]}" rm -f "$CID" >/dev/null 2>&1; then
        if ! remaining=$("${DOCKER[@]}" ps -a --no-trunc --filter "id=$CID" --format '{{.ID}}' 2>/dev/null) || [[ -n "$remaining" ]]; then
          echo 'Fixture container stop could not be confirmed.' >&2
          cleanup_failed=1
        fi
      fi
    fi
  fi
  # Generated local secret files are deleted even if container cleanup
  # failed. CI must fail on an unconfirmed stop; no silent green result.
  rm -rf -- "$RUN" || cleanup_failed=1
  trap - EXIT
  if [[ "$cleanup_failed" != 0 ]]; then exit 1; fi
  exit "$previous"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
PORT=$(python3 - <<'PY'
import socket
with socket.socket() as sock:
    sock.bind(('127.0.0.1',0))
    print(sock.getsockname()[1])
PY
)
[[ "$PORT" =~ ^[0-9]+$ && "$PORT" -gt 1023 && "$PORT" -le 65535 && "$PORT" -ne 5432 ]] || exit 1
python3 - "$RUN" "$PORT" <<'PY'
import os,secrets,sys
from pathlib import Path
root=Path(sys.argv[1]); port=int(sys.argv[2])
admin=secrets.token_hex(24)
files={'admin.env':f'POSTGRES_USER=fixture_admin\nPOSTGRES_PASSWORD={admin}\nPOSTGRES_INITDB_ARGS=--auth-local=scram-sha-256 --auth-host=scram-sha-256\nPOSTGRES_HOST_AUTH_METHOD=scram-sha-256\nPGPORT={port}\n',
       'fixture.secret':secrets.token_hex(24)}
for name,data in files.items():
    fd=os.open(root/name,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'w') as stream: stream.write(data)
PY
# Env-file path only in argv. No host directory or daemon socket is
# mounted in the container; no published Docker port. The verified official
# image receives the exact local port/listen address checked by PG adapter.
CID=$("${DOCKER[@]}" run --rm --detach --env-file "$RUN/admin.env" \
  --network host \
  --tmpfs /var/lib/postgresql/data:rw,nosuid,nodev,size=256m \
  --security-opt no-new-privileges \
  "$IMAGE" -h 127.0.0.1 -p "$PORT" -c max_connections=12 -c shared_buffers=16MB \
  -c fsync=on -c synchronous_commit=on -c log_statement=none)
[[ "$CID" =~ ^[a-f0-9]{64}$ ]] || { echo 'Invalid fixture container ID.' >&2; exit 1; }
# Temporary entrypoint init has no TCP listener; wait for final instance.
ready=0
for _ in $(seq 1 60); do
  if "${DOCKER[@]}" exec "$CID" pg_isready -h 127.0.0.1 -p "$PORT" -U fixture_admin -d postgres >/dev/null 2>&1; then ready=1; break; fi
  sleep 1
done
[[ "$ready" == 1 ]] || { echo 'PostgreSQL fixture readiness timed out.' >&2; exit 1; }
# Query actual listener settings, no Docker inspect and no secret echoed.
settings=$("${DOCKER[@]}" exec "$CID" sh -c 'PGPASSWORD="$POSTGRES_PASSWORD" exec psql -X -h 127.0.0.1 -p "$PGPORT" -U fixture_admin -d postgres -At -c "SHOW listen_addresses" -c "SHOW port"')
[[ "$settings" == $'127.0.0.1\n'"$PORT" ]] || { echo 'Fixture listener not exclusively loopback/exact port.' >&2; exit 1; }
python3 - "$CID" "$RUN" <<'PY'
from pathlib import Path
import subprocess,sys
cid,root=sys.argv[1:]
pw=Path(root,'fixture.secret').read_text()
assert len(pw)==48 and all(c in '0123456789abcdef' for c in pw)
sql=f"CREATE ROLE df_homecloud_fixture LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '{pw}';\nCREATE DATABASE df_homecloud_fixture OWNER df_homecloud_fixture;\n"
subprocess.run(['docker','--host','unix:///var/run/docker.sock','exec','-i',cid,'sh','-c',
    'PGPASSWORD="$POSTGRES_PASSWORD" exec psql -X -h 127.0.0.1 -p "$PGPORT" -U fixture_admin -d postgres -q -v ON_ERROR_STOP=1'],
    input=sql,text=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True)
PY
MANIFEST=$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/../Cargo.toml")
# CI fetches this exact lockfile before the fixture step.
DISKFORGE_PG_FIXTURE=1 DISKFORGE_PG_FIXTURE_PORT="$PORT" \
DISKFORGE_PG_FIXTURE_PASSWORD="$(cat "$RUN/fixture.secret")" \
cargo +stable test --release --locked --offline --manifest-path "$MANIFEST" \
  --features postgres-metadata,loopback-server,loopback-client
