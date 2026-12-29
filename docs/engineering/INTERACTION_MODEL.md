# Orbi OS — Native Interaction Model 2.2

## 1. Intent Horizon

The Intent Horizon is the system's native entry surface. It is not a launcher, app grid, notification feed or analytics dashboard. It organises attention around:

- **Focus:** the current Space and the next meaningful action.
- **In motion:** active outcomes and agents, grouped by user intent.
- **Awaiting you:** precise approvals, clarifications and decisions.
- **On the horizon:** commitments and scheduled events that have a clear reason to surface.

The surface stays sparse. A single action composer accepts voice, text, selected visual context or explicit events. It behaves like a live horizon of commitments and outcomes, not a fixed dashboard: the foreground shifts as intent changes, while the underlying Spaces remain continuous. Details expand only when the user needs to inspect or change them.

## 2. Spaces

A Space opens around an Intent. It is a persistent environment with:

- an intent header and success criteria;
- a visual dependency map when the work is complex;
- one or more artifacts (document, media, code, comparison, map, plan);
- an agent rail showing current delegated work, permissions and budgets;
- an event/timeline view showing progress and evidence;
- a trust inspector for context sources, execution node, external egress and capabilities.

A simple intent may produce a single clean artifact with no visible task graph. A complex intent may expose the graph progressively. The user should not see implementation complexity unless it changes a decision.

## 3. Interaction state machine

`IDLE -> CAPTURING -> UNDERSTANDING -> PROPOSAL -> APPROVAL (when needed) -> EXECUTING -> RESULT -> CONTINUITY`.

- Capturing is explicit and visibly indicated for microphone/camera use.
- Understanding can ask a single focused clarification if the objective cannot be safely resolved.
- Proposal shows the intended outcome, relevant context and meaningful side effects.
- Approval binds to an exact payload and destination, not a generic "allow agent" permission.
- Executing shows what is working, what is blocked and which agent is responsible without exposing noisy telemetry.
- Result presents the artifact first; provenance and execution details are inspectable.
- Continuity lets the user resume the Space on another surface with freshly scoped capabilities.

The user can interrupt speech or execution. Cancellation is cooperative for safe work and capability revocation is immediate at privileged boundaries.

## 4. Adaptive workspace grammar

The compositor chooses from a small set of composable primitives rather than a fixed set of apps:

- canvas (freeform visual work);
- document (structured writing and review);
- timeline (dependencies, schedules and events);
- table/comparison (choices and evidence);
- map/spatial view (location-aware work);
- code/technical workbench;
- media surface (audio/video/image generation or editing);
- approval sheet (high-impact operation review).

A workspace can combine these primitives and reshape itself as the task changes. The compositor derives surfaces from artifact types and interaction contracts, not app-specific navigation stacks. Every rendered control refers to a typed artifact or an explicit capability request. UI components cannot directly invoke privileged operating-system actions.

## 5. Trust interaction

A trust inspector answers four plain-language questions:

1. **What data is being used?** Sources and fields, not vague access labels.
2. **Where is the work running?** This device, an enrolled peer or a named approved provider/region.
3. **What can the agent do?** Exact operations, objects, expiry and budget.
4. **What will happen next?** Exact action/payload/recipient and whether approval is required.

The inspector is available on demand and appears automatically before sensitive data egress or consequential side effects.

## 6. Visual language

The UI should feel like a coherent computing environment, not a set of cloned mobile app screens. Use clear spatial hierarchy, deliberate transitions and depth only when it explains continuity or state. Avoid gratuitous 3D, dashboard clutter, tiny telemetry, badge noise and decorative animation that competes with the task.

The experience must scale from handheld to desktop-class display, voice-only contexts and assistive technology. Voice cannot be the sole interaction path. Reduced motion, screen reader semantics, dynamic type, captions and reachable touch targets are core requirements.


## Intent-native interaction boundary

There is no persistent application grid, fixed app launcher, or requirement to enter a named app before starting work. The Intent Horizon is a compositional field of current priorities, ongoing Spaces, pending decisions and artifacts. A user can begin with speech, text, touch, pointing or an event. Orbi instantiates a Space and generates the task-specific surface from the artifact and approval contracts. Navigation is primarily movement between a user's active intents and their persistent Spaces, not movement between app containers.

Compatibility guests may expose legacy applications when required, but they are isolated tools within a Space. They do not own the Space, its data, its memory or its authority.
