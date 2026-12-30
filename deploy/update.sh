#!/bin/sh
# Build the images and restart the service with them. Matches going on are lost.
set -e
cd "$(dirname "$0")/.."
to=${1:-/data/services/hardline}
docker build -q --target server -t hardline-server .
docker build -q --target index -t hardline-index .
cp deploy/docker-compose.yml "$to/"
docker compose -f "$to/docker-compose.yml" up -d
