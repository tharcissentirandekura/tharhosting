#!/bin/bash
set -euo pipefail

# Load token (and the rest) from .env
set -a; source "$(dirname "$0")/.env"; set +a
# testing script for api requests
API=http://127.0.0.1:8900/api
AUTH="Authorization: Bearer $THARHOSTING_TOKEN"

curl -fsS "$API/deployments/{deployment_id}/logs" -H "$AUTH" 