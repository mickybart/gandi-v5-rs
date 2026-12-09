# gandi-external-dns-provider

An [external-dns](https://github.com/kubernetes-sigs/external-dns) webhook
provider backed by the [Gandi LiveDNS v5 API](https://api.gandi.net/docs/livedns/).

The service implements the external-dns webhook API (negotiate, listing,
update) and translates DNS record changes into calls against Gandi zones
declared in its filters.

## Features

- Negotiate: reports the configured domain filters to external-dns.
- Listing: reads all records from every filtered Gandi zone.
- Update: creates, updates and deletes records in the matching zone. The zone
  is resolved by longest-domain-suffix match against the record fqdn.
- Dry-run: when enabled, record changes are only logged, never sent to Gandi.
- Health endpoint: `GET /healthz` on a dedicated listener for probes.
- Graceful shutdown on `SIGINT`/`SIGTERM` for both listeners.

## Limitations

- **Relative CNAME targets are not supported.** external-dns normalizes
  fqdn targets without a trailing dot, and the Gandi API requires CNAME
  targets to end with one, so this provider always appends a final dot to
  CNAME targets before sending them to Gandi. A target relative to the zone
  (e.g. `www` instead of `www.example.org`) would therefore be sent as
  `www.` and fail. Always use absolute fqdns for CNAME targets.

## Build

```sh
cargo build -p gandi-external-dns-provider
```

## Configuration

The service reads a YAML file given on the command line (`--config`, required):

```sh
gandi-external-dns-provider --config config.yaml
# or short form
gandi-external-dns-provider -c config.yaml
```

| Key             | Required | Default           | Description                                              |
| --------------- | -------- | ----------------- | -------------------------------------------------------- |
| `listen`        | no       | `0.0.0.0:8888`    | Address of the external-dns webhook API.                 |
| `health_listen` | no       | `0.0.0.0:8080`    | Address of the health endpoint.                          |
| `filters`       | yes      | -                 | List of Gandi zones (domains) managed by this provider.   |
| `pat`           | yes      | -                 | Gandi Personal Access Token used for the LiveDNS API.     |
| `dry_run`       | no       | `false`           | When `true`, log changes instead of applying them.        |

Example `config.yaml`:

```yaml
listen: 127.0.0.1:8888
health_listen: 0.0.0.0:8080
filters:
  - pygoscelis.org
pat: <your personal access token>
dry_run: false
```

Log verbosity follows `RUST_LOG` when set (default: `info`; the tower-http
tracing layer is also at `info`).

## Deploy with external-dns on Kubernetes

The provider ships as a container image (`mickybart/gandi-external-dns-provider`)
and runs alongside external-dns using its
[webhook provider](https://kubernetes-sigs.github.io/external-dns/latest/guides/webhook-provider/)
mode.

**1. Minimal `config.yaml`** — declare the Gandi zones to manage and the
Personal Access Token (this file also supports the optional keys described in
the configuration table above):

```yaml
filters:
  - domain.tld
pat: <your personal access token>
```

**2. Create the secret in the cluster**:

```bash
kubectl -n external-dns create secret generic gandi-config --from-file=config.yaml
```

**3. Prepare a `values-gandi.yaml`** for the external-dns Helm chart:

```yaml
provider:
  name: webhook
  webhook:
    image:
      repository: mickybart/gandi-external-dns-provider
      tag: latest
    extraVolumeMounts:
      - name: gandi
        mountPath: /etc/gandi-external-dns-provider/
        readOnly: true
    # env:
    #   - name: RUST_LOG
    #     value: debug

extraVolumes:
  - name: gandi
    secret:
      secretName: gandi-config

domainFilters:
  - domain.tld
```

The secret is mounted at `/etc/gandi-external-dns-provider/`, which is the
directory the image passes to the provider by default
(`--config /etc/gandi-external-dns-provider/config.yaml`). Un-comment the
`env` block to raise the log level for troubleshooting.

**4. Install or upgrade the chart**:

```bash
helm repo add external-dns https://kubernetes-sigs.github.io/external-dns/

helm upgrade \
    --install \
    --create-namespace \
    --namespace external-dns \
    external-dns external-dns/external-dns \
    --version 1.24.0 \
    -f values-gandi.yaml
```

## Container image

A `Containerfile` builds a fully static binary (musl, via the `rust:1-alpine`
build stage) and ships it in a `FROM scratch` image running as `nobody`.
Build it from the repository root so the workspace is in the build context:

```sh
podman build -f gandi-external-dns-provider/Containerfile -t gandi-external-dns-provider .
```

The image expects its configuration at
`/etc/gandi-external-dns-provider/config.yaml`; mount it read-only:

```sh
podman run --rm -d -p 8888:8888 -p 8080:8080 \
  -v ./config.yaml:/etc/gandi-external-dns-provider/config.yaml:ro \
  gandi-external-dns-provider
```

The container runs unprivileged (`USER 65534:65534`, i.e. `nobody`): make
sure the configured listen addresses use a port >= 1024. The image contains
only the binary and the CA certificates needed for TLS to the Gandi API — no
shell, no package manager.

## Regenerating the server code

The API server under `src/generated` is generated from the
[external-dns webhook OpenAPI spec](https://kubernetes-sigs.github.io/external-dns/latest/api/webhook.yaml)
with [openapi-to-rust](https://crates.io/crates/openapi-to-rust). Do not edit
these files manually.

Install the generator:

```sh
cargo install openapi-to-rust --version 0.24.0
```

Regenerate in place — with no source argument, the tool reads the
`openapi-to-rust.toml` configuration file at the root of this crate:

```sh
cd gandi-external-dns-provider
openapi-to-rust generate
```

The configuration controls the output:

- `spec_path`: the OpenAPI document to generate from.
- `output_dir`: where the code is written (`src/generated`).
- `module_name`: label used in the generated module preamble.
- `features.enable_async_client`: disabled, only the server side is used.
- `server.framework = "axum"` with `operations` selecting the external-dns
  operation tags (`initialization`, `listing`, `update`).
- `prune_models`: drops model types not referenced by the selected operations.

You can verify the generated code is up to date (useful in CI) with:

```sh
openapi-to-rust generate --check
```

After a regeneration, compare `src/generated/REQUIRED_DEPS.toml` with the
crate's `Cargo.toml`: that file lists the direct dependencies required by the
generated code and must be reflected in the crate dependencies.
