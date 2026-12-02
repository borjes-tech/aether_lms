#!/usr/bin/env bash
# Makes the throwaway instance lms_e2e.py talks to: a configuration, the core database, an organization "lms_org" with an
# administrator (owner), an author (ann), a moderator (mia) and two learners with no role (bob, cy), the base plugins and
# the learning plugin. Then start the server: ./serve.sh
#
#   DB_PORT=8000 ./setup.sh        # SurrealDB must be running there (user root, password root)
#
# It is meant for an empty database. The aether binary is the one built in ../../../aether (AETHER_BIN overrides).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin="${AETHER_BIN:-$here/../../../aether/target/debug/aether}"
port="${DB_PORT:-8000}"
cat > "$here/aether.toml" <<TOML
app_dir = "$here/app_dir"
[core]
instance_name = "LMS e2e"
[server]
host = "127.0.0.1"
port = 17893
[configuration]
is_development_mode = true
is_development_with_assets = false
[database]
host = "127.0.0.1"
port = $port
user = "root"
password = "root"
namespace = "lms_e2e"
[cache]
backend = "moka"
default_ttl_secs = 300
max_entries = 10000
max_value_bytes = 1048576
[media]
backend = "local"
# Visitors (the public catalog) say which organization they mean with a header.
[tenancy]
org_resolution = "header"
TOML
cd "$here"
a() { "$bin" -c "$here/aether.toml" "$@"; }
a --init --admin-username admin --admin-email admin@test.local --admin-password Test-pass-123 >/dev/null
a --create-org "Lms Org" --org-db-name lms_org --username owner --email owner@test.local --password Test-pass-123 >/dev/null
a --load-plugins "$here/../../base" >/dev/null
for plugin in base_ui currency country party company calendar number_sequence; do
  a --install-plugin "$plugin" --org lms_org >/dev/null
done
(cd "$here/../lms" && make >/dev/null)
a --sync-models "$here/../lms" >/dev/null
a --load-plugins "$here/../lms" >/dev/null
a --install-plugin lms --org lms_org >/dev/null
(cd "$here/../lms_assess" && make >/dev/null)
a --sync-models "$here/../lms_assess" >/dev/null
a --load-plugins "$here/../lms_assess" >/dev/null
a --install-plugin lms_assess --org lms_org >/dev/null
for user in ann mia bob cy; do
  a --create-user --username "$user" --email "$user@test.local" --password Test-pass-123 --org-db-name lms_org >/dev/null
done
a --grant-role lms.lms_author --username ann --org lms_org >/dev/null
a --grant-role lms.lms_moderator --username mia --org lms_org >/dev/null
a --seed >/dev/null
echo "Ready. Start the server with ./serve.sh, then run lms_e2e.py."
