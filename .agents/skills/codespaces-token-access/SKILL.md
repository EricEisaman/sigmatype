---
name: codespaces-token-access
description: Manage 【entity-GitHub¦canonical_name=GitHub】 Codespaces tokens and API access. Use when gh returns 403 Resource not accessible by integration, Pages, settings, secrets, or environments APIs fail, Actions token permissions are in question, or a PAT, gh auth login, Codespaces secret, or Actions secret is proposed.
---

# Codespaces Token Access

Push access is not admin access. Classify the token and the operation
before retrying a failed API call.

## Token types

| Token | Use | Boundary |
| --- | --- | --- |
| Codespaces integration token | Default git and gh auth in the Codespace | Can allow push and run inspection while repo admin APIs return 403 |
| Actions GITHUB_TOKEN | One workflow run, scoped by the permissions block | Can deploy Pages after enablement; do not assume it can enable Pages or change settings |
| User-approved PAT or gh auth login | Repeated admin automation only | Least privilege, short expiry, secret storage, never printed or committed |

## Diagnose

Run the token-safe diagnostic first:

    bash scripts/api-access.sh

Interpret the result:

- Pages API 404: Pages site is not enabled.
- 403 Resource not accessible by integration: token boundary. Stop retrying the same admin operation with POST, PUT, or broader workflow permissions.
- 401: auth is missing or expired.
- Rate-limit 403: wait and inspect headers; it is not a permission boundary.

Never run gh auth token, printenv, or env searches that can expose token
values. gh auth status is allowed because it masks the token.

## Decide

- One-off repo setting: use GitHub web settings. For SigmaType Pages, set Settings, Pages, Build and deployment, Source to GitHub Actions.
- Repeated admin automation: ask the user before PAT or gh auth login. Scope to this repo and the exact permission, set expiry, and store it as a secret.
- Dev-only secret: Codespaces secret. CI-only secret: Actions secret. Do not reuse one PAT for both by default.
- CI deploy: keep workflow permissions least-privilege: contents read, pages write, id-token write.

## Observed SigmaType boundary

- Codespace git push and gh run list/view work.
- Codespace POST and PUT to the Pages API returned 403 Resource not accessible by integration.
- Actions configure-pages returned Pages site not found because Pages was not enabled.
- Record new observed boundaries here after diagnosis, without token values.
