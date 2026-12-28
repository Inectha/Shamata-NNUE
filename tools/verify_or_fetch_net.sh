#!/usr/bin/env bash
set -euo pipefail

NET_FILE="${1:-nets/gen13_v2.nnue}"
SHA_FILE="${2:-nets/gen13_v2.nnue.sha256}"
DOWNLOAD_URL="${3:-}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
NET_PATH="${REPO_ROOT}/${NET_FILE}"
SHA_PATH="${REPO_ROOT}/${SHA_FILE}"

if [ ! -f "${SHA_PATH}" ]; then
  echo "ERROR: Missing checksum sidecar: ${SHA_PATH}" >&2
  exit 1
fi

EXPECTED="$(awk '{print tolower($1)}' "${SHA_PATH}" | head -n1)"
if [[ ! "${EXPECTED}" =~ ^[0-9a-f]{64}$ ]]; then
  echo "ERROR: Invalid SHA-256 format in ${SHA_PATH}: ${EXPECTED}" >&2
  exit 1
fi

if [ ! -f "${NET_PATH}" ]; then
  FILE_NAME="$(basename "${NET_PATH}")"
  if [ -n "${SHAMATA_NET_CACHE:-}" ] && [ -f "${SHAMATA_NET_CACHE}/${FILE_NAME}" ]; then
    mkdir -p "$(dirname "${NET_PATH}")"
    cp "${SHAMATA_NET_CACHE}/${FILE_NAME}" "${NET_PATH}"
    echo "Copied ${FILE_NAME} from SHAMATA_NET_CACHE"
  elif [ -n "${DOWNLOAD_URL}" ]; then
    mkdir -p "$(dirname "${NET_PATH}")"
    echo "Downloading ${FILE_NAME} from ${DOWNLOAD_URL} ..."
    curl -fsSL "${DOWNLOAD_URL}" -o "${NET_PATH}"
  else
    echo "ERROR: Network file not found: ${NET_PATH} (set SHAMATA_NET_CACHE or pass download URL)" >&2
    exit 1
  fi
fi

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "${NET_PATH}" | awk '{print tolower($1)}')"
else
  ACTUAL="$(shasum -a 256 "${NET_PATH}" | awk '{print tolower($1)}')"
fi

if [ "${ACTUAL}" != "${EXPECTED}" ]; then
  echo "ERROR: SHA-256 mismatch for ${NET_FILE}! Expected=${EXPECTED} Actual=${ACTUAL}" >&2
  exit 1
fi

echo "Verified ${NET_FILE} (SHA-256: ${ACTUAL})"
