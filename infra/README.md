# Engineering Infrastructure

Owns reusable development, build and release infrastructure shared by repository domains.

## Scope
- Reproducible build environments and pinned toolchain/container definitions.
- Release orchestration, artifact provenance, signing integration and SBOM generation.
- Build caching, dependency policy and supply-chain verification.
- Shared CI scripts and environment provisioning.

## Boundary
GitHub Actions workflow definitions and repository automation remain under `.github/`. Component-specific build scripts stay with their owning domain unless reused across domains. Signing keys and production credentials must never be committed here.

Infrastructure must make builds reproducible and auditable; a successful CI job is not a substitute for hardware or security validation.
