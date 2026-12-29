# Versioned Schemas and Contracts

Owns machine-readable contracts shared across independently developed or deployed components.

## Scope
- IPC and message envelopes.
- Fabric peer, enrollment, lease, checkpoint and handoff protocols.
- Agent, extension, runtime and device manifests.
- Stable ABI/API data structures and compatibility metadata.
- Versioned event and audit record formats.

## Rules
- Every contract has an owner, explicit version and compatibility policy.
- Prefer additive evolution; breaking changes require a new version and migration plan.
- Include validation fixtures and compatibility tests.
- Never encode secrets, bearer authority or implicit permission grants in portable manifests.
- Generated bindings are derived artifacts; the schema is the source of truth.

Do not copy Rust structs here merely to mirror internal types. Promote a contract when it is genuinely shared across domain boundaries.
