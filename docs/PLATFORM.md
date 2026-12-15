# Platform and Integration Notes

## 1. Initial target

The initial supported development target is:

- Arch Linux.
- SwayFX.
- Wayland.
- Firefox.
- A local user session with the required desktop services.

This is a focused first target, not a claim of compatibility with every Linux distribution or compositor.

## 2. Linux and SwayFX

### Sway IPC

Sway IPC is the initial interface for querying window state and performing supported window-management operations.

Planned uses include:

- List windows/containers.
- Inspect window metadata.
- Focus a window.
- Query workspace and output state.
- Perform supported resize or window actions.

The implementation must handle compositor availability and IPC errors rather than assuming a Sway session is always active.

### Wayland input protocols

Global pointer and keyboard control is not a universal Wayland capability. The planned integration investigates compositor-supported protocols such as:

- zwlr_virtual_pointer_v1.
- zwp_virtual_keyboard_v1.

These protocol interfaces must be detected and verified on the actual SwayFX build. Their availability, permissions, and behavior must not be assumed from the fact that the session uses Wayland.

If a required protocol is unavailable, the associated tool should report that input control is unavailable. The project should not silently fall back to an unrelated mechanism with different semantics.

### Screen capture

The planned screen-capture path uses PipeWire and the ScreenCast portal, with xdg-desktop-portal-wlr as a relevant portal implementation in the initial Sway-oriented environment.

Important constraints:

- The portal may require an interactive user selection or grant.
- A desktop session must be available.
- Capture may be scoped to a selected output or window.
- Reusing a capture session and requesting a fresh capture are different lifecycle choices.
- Capture failure should not affect unrelated tools.

The first milestone should prove a reliable single screenshot before attempting continuous or live screen streaming.

### Accessibility

The implemented AT-SPI2 engine connects to the active session accessibility bus and supports bounded tree traversal, element inspection, named Action invocation, Component focus requests, Text reads and EditableText updates. The daemon detects bus availability and omits semantic tools from MCP discovery when the bus is unavailable. Tree traversal is bounded by a 30-second deadline, maximum depth 8 and maximum 500 nodes.

AT-SPI2 is not a replacement for pointer/keyboard control. Not every application exposes complete or actionable accessibility information, and protected controls may restrict data. Element IDs are session/object references and may become stale when an application rebuilds its UI. Live validation is still required on the target SwayFX session and applications.

## 3. Firefox integration

The intended design uses:

- A dedicated Firefox WebExtension.
- A Native Messaging host installed on the local machine.
- A Rust-side host component that connects extension messages to the Core.

The extension should interact with the user's existing Firefox profile and browser session. The implementation must define supported extension permissions and document installation, update, and troubleshooting behavior.

Expected browser capability areas:

- Extension and native-host connection status.
- Tabs and active-tab state.
- Navigation.
- Page text and metadata extraction.
- DOM element discovery and interaction.
- Form filling.
- Browser-side error reporting.

The browser integration must distinguish an installed extension from a connected native host and from an active browser session.

## 4. Tauri and Linux dependencies

Tauri 2 is the planned desktop shell. The exact Linux package dependencies and WebKitGTK requirements must be verified against the selected Tauri version and target Arch packages during implementation.

Do not add an assumption about GTK/WebKit package availability to the release instructions until it has been tested on the target environment.

## 5. System integration

System and service tools should begin with information available to the current user session. User services and system-wide services may have different visibility and control requirements.

The implementation must document which operations are supported without elevated privileges and which operations may be unavailable in the initial release.

## 6. Capability detection

The Core should detect relevant integrations at startup or when an engine is initialized.

Examples:

- Is the current session Wayland?
- Is Sway IPC available?
- Is a supported virtual input protocol available?
- Is the ScreenCast portal available?
- Is PipeWire capture usable?
- Is AT-SPI available?
- Is Firefox installed?
- Is the extension/native host connected?

Capability state should be queryable by the CLI and dashboard. Tools must fail with a clear capability error rather than advertising universal support.

## 7. Future platform expansion

Potential future targets include other Wayland compositors, X11 environments, other Linux distributions, and other operating systems.

Each new platform should have a dedicated engine backend or adapter. Avoid adding platform-specific assumptions directly to the shared Tool Registry or MCP transport.
