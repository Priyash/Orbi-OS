# SDK

Owns supported developer-facing APIs, client libraries, extension contracts, tooling interfaces and compatibility guarantees for building on Orbi OS and Orbi Fabric.

## Scope
- Public API clients and language bindings.
- Extension/agent package manifests and developer contracts.
- API versioning, compatibility policy and developer examples.
- SDK release and conformance tests.

## Boundary
Do not expose internal trust-runtime details, unrestricted capability minting, private IPC, keystore internals or privileged service implementation APIs. Public APIs must preserve explicit user consent, scoped capabilities and local/cloud inference policy. Internal Rust crate APIs are not automatically public SDK APIs.

Create language-specific packages only when there is a supported API surface and compatibility commitment.
