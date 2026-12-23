#!/usr/bin/env bash

set -euo pipefail

directory="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
env_file="${directory}/.env"

if [[ -f "${env_file}" ]]; then
  set -a
  # shellcheck source=/dev/null
  source "${env_file}"
  set +a
fi

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "DATABASE_URL is not set" >&2
  exit 1
fi

if [[ -z "${MIGRATION_SCHEMA_PATH:-}" ]]; then
  echo "MIGRATION_SCHEMA_PATH is not set" >&2
  exit 1
fi

# Relative paths in .env start from the project folder
cd "${directory}"

echo "Running migrations from ${MIGRATION_SCHEMA_PATH}"
sqlx migrate run --source "${MIGRATION_SCHEMA_PATH}" --database-url "${DATABASE_URL}"