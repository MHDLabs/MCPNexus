# Contributing to MCPNexus

Thanks for your interest in MCPNexus. The project is currently in its documentation and architecture planning stage. Contributions should respect the product boundaries and decisions recorded in the documentation.

## Current status

The repository currently describes a planned application. A documented feature is not necessarily implemented. Do not describe planned behavior as working functionality, and do not add placeholder code merely to make the repository look active.

## Before proposing a change

1. Read the [project overview](docs/OVERVIEW.md), [architecture](docs/ARCHITECTURE.md), and [roadmap](docs/ROADMAP.md).
2. Check [architecture decisions](docs/DECISIONS.md) for existing decisions and unresolved questions.
3. Keep changes focused. A documentation correction should not silently change the product scope.
4. For a meaningful architecture change, explain the trade-off and update the decision log.

## Product boundaries

- MCPNexus is a local computer-control runtime, not an AI model or autonomous agent.
- AI reasoning is expected to happen in a cloud provider or MCP client.
- Tool execution belongs on the user's own computer.
- The initial target is Arch Linux with SwayFX on Wayland.
- The cloud relay is provisioned in the user's own Cloudflare account.
- The Tauri dashboard and CLI must use the same Rust core and must not implement separate business logic.
- Headless operation is a first-class requirement.
- Advanced hardening is not a prerequisite for implementing the MVP's core workflows.

## Documentation standards

- Use clear, direct English for technical documents.
- Keep README.md and README-fa.md aligned when project scope or major behavior changes.
- Mark functionality as planned, in progress, implemented, or deferred. Never imply that a planned feature is already available.
- Prefer concrete acceptance criteria over vague claims such as “fully supported”.
- Record platform limitations and unverified integration assumptions.
- Keep examples consistent with the CLI and architecture specifications.
- Do not add a license statement unless a project license has actually been selected and committed.

## Implementation standards for future contributions

When implementation begins:

- Keep the core independent from Tauri and the webview.
- Keep provider-specific behavior out of the MCP and tool layers.
- Keep desktop, Firefox, and system integrations behind clear engine boundaries.
- Prefer small dependencies and a lightweight runtime.
- Avoid duplicating state or business logic between GUI and CLI.
- Validate capabilities at runtime where desktop/compositor support may vary.
- Add tests at the boundaries between the relay, MCP layer, tool registry, and local engines.
- Document behavior and limitations alongside the relevant feature.

## Pull requests

A good pull request should:

- Explain the problem and the intended result.
- Identify affected documentation, components, and roadmap items.
- State what was tested and what could not be tested.
- Include screenshots for meaningful dashboard UI changes.
- Avoid unrelated formatting or generated-file churn.

Do not bundle source-code changes into a documentation-only change unless the pull request explicitly covers both and explains why.

## Scope and discussion

Large features should be discussed before implementation. If a capability cannot be supported reliably on the initial platform, document the limitation and propose a fallback rather than pretending it is universally available.
