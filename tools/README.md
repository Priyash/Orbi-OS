# Developer Tools

Owns developer-facing utilities that operate across repository domains.

## Scope
- Reproducible image/firmware packaging and build orchestration.
- Architecture and protocol generators.
- Simulators, local multi-node development harnesses and test fixtures.
- Diagnostics, trace inspection, performance analysis and repository checks.

## Boundary
A tool that validates only one component may remain beside that component (for example, trusted-core validators under `core/scripts/`). Move it here when it is shared across domains. Release/CI infrastructure belongs in `infra/`; GitHub workflow definitions remain in `.github/workflows/`.

Tools must not silently weaken security checks or generate production credentials.
