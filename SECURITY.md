# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `0.2.x` (and active `-rc` builds) | :white_check_mark: |
| `0.1.x` | :x: |

## Reporting a Vulnerability

If you discover a security issue (for example in the Lichess Bot client, UCI parser, `.nnue` loader, or release workflow):

1. Please **do not** open a public issue with exploit details.
2. Open a private **GitHub Security Advisory** on this repository (`Security` → `Report a vulnerability`).
3. Include reproduction steps, engine version/tag, and OS/architecture.

## Lichess Token Safety

When running `shamata_lichess`:
- Provide your Lichess API token via the `LICHESS_TOKEN` environment variable or an untracked `lichess.local.toml`.
- Never commit tokens into `lichess.toml`, issues, pull requests, or logs.
