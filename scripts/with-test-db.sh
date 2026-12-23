#!/bin/sh
# with-test-db.sh COMMAND...: runs it with EQLS_TEST_DATABASE_URL naming a throwaway Postgres.
set -eu
name=eqls-test-pg-$$
trap 'docker rm -fv "$name" >/dev/null 2>&1' EXIT
trap 'exit 130' INT TERM
docker run -d --name "$name" -e POSTGRES_USER=eql -e POSTGRES_PASSWORD=eql -p 127.0.0.1::5432 \
	--tmpfs /var/lib/postgresql postgres:18-alpine -c fsync=off -c max_connections=300 >/dev/null
port=$(docker port "$name" 5432/tcp | head -1 | sed 's/.*://')
for _ in $(seq 60); do
	docker exec "$name" pg_isready -h 127.0.0.1 -U eql >/dev/null 2>&1 && break
	sleep 0.5
done
docker exec "$name" pg_isready -h 127.0.0.1 -U eql >/dev/null
EQLS_TEST_DATABASE_URL="postgres://eql:eql@127.0.0.1:$port/eql" "$@"
