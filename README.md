# rustic-browser

A small web UI for browsing hosts, snapshots, and file metadata in a `rustic` backup repository. Regular files can be downloaded; restore operations are out of scope.

## Run in Docker

Build the image from the project root:

```sh
docker build -t rustic-browser .
```

Run it on the same Docker network as Caddy. Do not publish the viewer port to the host; protect access with Caddy authentication. Mount the repository and password file read-only:

```sh
docker run -d --name rustic-browser \
  --network proxy \
  --network-alias rustic-browser \
  --mount type=bind,source=/srv/backups,target=/repository,readonly \
  --mount type=bind,source=/run/secrets/rustic-password,target=/run/secrets/rustic-password,readonly \
  -e RUSTIC_REPOSITORY=/repository \
  -e RUSTIC_PASSWORD_FILE=/run/secrets/rustic-password \
  rustic-browser
```

Configure Caddy to proxy to `rustic-browser:8080` and apply the desired authentication there. The application has no built-in authentication. The image listens on `0.0.0.0:8080` inside the container and does not declare or publish a host port.

For hot/cold repositories, set `RUSTIC_REPO_HOT` to the hot repository path and mount that repository read-only as well. Repository credentials can also be supplied with `RUSTIC_PASSWORD_COMMAND`.

## Run locally

Rust 1.91 or newer is required.

```sh
cargo run --release -p rustic-browser-server -- \
  --repository /path/to/repository \
  --password-file /path/to/password \
  --static-dir server/static
```

The local default address is `127.0.0.1:8080`. `RUSTIC_BROWSER_ADDRESS` overrides it.

## Features

- Browse hosts and snapshots; filter, sort, and page results.
- Browse directories with server-side filtering, sorting, and pagination.
- Download regular files from a snapshot.
- Inspect repository configuration and file metadata.

The frontend loads Tailwind CSS and Alpine.js from public CDNs.

## API

- `GET /api/hosts`
- `GET /api/snapshots?host=...&q=...&limit=25&offset=0`
- `GET /api/snapshots/{id}`
- `GET /api/ls/{snapshot_id}?path=/&limit=50&offset=0`
- `GET /api/snapshots/{snapshot_id}/file?path=/path/to/file`
- `GET /api/repoinfo`

Paginated endpoints return `{ "total": ..., "items": [...] }`. Snapshot page size is capped at 250 and directory page size at 500.
