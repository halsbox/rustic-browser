# rustic-browser

A small web UI for browsing hosts, snapshots, and file metadata in a `rustic` backup repository. Regular files can be downloaded; restore operations are out of scope.

## Run in Docker

Build the image from the project root:

```sh
docker build -t rustic-browser .
```

The [compose.yml](compose.yml) example runs it on the Docker network shared with Caddy and does not publish a host port. Copy `.env.example` to `.env`, configure the repository and credentials, then start it:

```sh
cp .env.example .env
docker compose up -d --build
```

Configure Caddy to proxy to `rustic-browser:8080` and apply the desired authentication there. Create the external network first if needed (`docker network create proxy`). The application has no built-in authentication. The image listens on `0.0.0.0:8080` inside the container and does not publish a host port.

### S3 repository

Set these values in `.env`:

```dotenv
RUSTIC_REPOSITORY=opendal:s3
RUSTIC_S3_BUCKET=my-backup-bucket
RUSTIC_S3_ROOT=/rustic
RUSTIC_PASSWORD=your-rustic-repository-password
AWS_REGION=us-east-1
AWS_ACCESS_KEY_ID=your-access-key
AWS_SECRET_ACCESS_KEY=your-secret-key
```

For temporary AWS credentials also set `AWS_SESSION_TOKEN`. For S3-compatible storage, set `RUSTIC_S3_ENDPOINT=https://s3.example.com`; `AWS_REGION` should match the provider's required signing region. The app passes the bucket, root, and endpoint to rustic's OpenDAL S3 backend, which reads AWS credentials and region from the standard environment variables. The local repository bind mount in Compose is unused in S3 mode.

The server maps these S3 settings directly; it does not load arbitrary Rustic TOML configuration files.

For hot/cold repositories, set `RUSTIC_REPO_HOT` and mount the hot repository read-only as well. Repository passwords can also be supplied with `RUSTIC_PASSWORD_FILE` or `RUSTIC_PASSWORD_COMMAND`.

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
