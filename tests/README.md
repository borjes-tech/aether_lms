# Learning end-to-end checks

`lms_e2e.py` drives the `lms` plugin, and `assess_e2e.py` the `lms_assess` plugin, over HTTP against a throwaway instance.

```sh
DB_PORT=8000 ./setup.sh     # SurrealDB running there (user root, password root); builds and installs the plugin
./serve.sh                  # the server on 127.0.0.1:17893; leave it running
AETHER_URL=http://127.0.0.1:17893 python3 lms_e2e.py
AETHER_URL=http://127.0.0.1:17893 python3 assess_e2e.py
```

People: `owner` (organization administrator), `ann` (`lms_author`), `mia` (`lms_moderator`), `bob` and `cy` (learners with no
role). All use the password `Test-pass-123`. After changing the plugin: bump its version, `make`, `--load-plugins` it again and
`--upgrade-plugin lms --org lms_org`; restart the server after changing roles.

**Status:** both scripts pass against a fresh instance (`setup.sh` is meant for an empty database, so reset SurrealDB between runs).
The skipping check in `lms_e2e.py` cannot read the player position without an uploaded video.

`app_dir/` and `aether.toml` are throwaway; do not commit them.
