#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
set -a
source "${script_dir}/../../.env"
set +a

export GH_APP_ID="${THARHOSTING_GITHUB_APP_ID}"
export GH_PEM_PATH="${THARHOSTING_GITHUB_APP_KEY_PATH}"

b64url() {
  openssl base64 -A | tr '+/' '-_' | tr -d '='
}

# Build and sign JWT claims
now="$(date +%s)"
header="$(printf '{"alg":"RS256","typ":"JWT"}' | b64url)"
payload="$(printf '{"iat":%d,"exp":%d,"iss":"%s"}' "$((now - 60))" "$((now + 540))" "${GH_APP_ID}" | b64url)"
sig="$(printf '%s.%s' "${header}" "${payload}" | openssl dgst -sha256 -sign "${GH_PEM_PATH}" | b64url)"
jwt="${header}.${payload}.${sig}"

# List app installations
echo "==> App installations"
installations_json="$(
  curl -fsS \
    -H "Authorization: Bearer ${jwt}" \
    -H "Accept: application/vnd.github+json" \
    https://api.github.com/app/installations
)"
printf '%s\n' "${installations_json}" | jq '.[] | {id, account: .account.login}'
id="$(printf '%s' "${installations_json}" | jq -r '.[0].id')"

export GH_INSTALL_ID="${id}"

# Retrieve installation token
echo "==> Retrieving installation token for ID ${GH_INSTALL_ID}"
install_token="$(
  curl -fsS -X POST \
    -H "Authorization: Bearer ${jwt}" \
    -H "Accept: application/vnd.github+json" \
    "https://api.github.com/app/installations/${GH_INSTALL_ID}/access_tokens" |
    jq -r '.token'
)"

# List repositories accessible with the installation token
echo "==> Accessible repositories"
curl -fsS \
  -H "Authorization: Bearer ${install_token}" \
  -H "Accept: application/vnd.github+json" \
  https://api.github.com/installation/repositories |
  jq -r '.repositories[].full_name'

# Testing permissions for read and patch
curl -L -X PATCH \
  -H "Authorization: Bearer ${install_token}" \
  -H "Accept: application/vnd.github+json" \
  -H "Content-Type: application/json"\
  https://api.github.com/repos/tharcissentirandekura/hello-tharhosting \
  -d '{
      "homepage":"testing.tharhosting.app"
  }'

