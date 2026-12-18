#!/usr/bin/env bash

set -euo pipefail

directory="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
env_file="${directory}"

if [[ -f "${env_file}" ]]; then
  set -a
  source "${env_file}"
  #run the migration
  sqlx migrate run --source "${MIGRATION_SCHEMA_PATH}" --database-url "${DATABASE_URL}"
  set +a
fi
