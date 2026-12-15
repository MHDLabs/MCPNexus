# MCPNexus — Technical References

This page records primary upstream documentation used to shape the architecture. These links are references, not proof that the corresponding integration has already been implemented or tested.

## Model Context Protocol

- [MCP specification](https://modelcontextprotocol.io/specification)
- [MCP specification source repository](https://github.com/modelcontextprotocol/modelcontextprotocol)
- [Streamable HTTP transport — 2026-07-28 revision](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/docs/specification/2026-07-28/basic/transports/streamable-http.mdx)
- [2026-07-28 specification release notes](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/blog/content/posts/2026-07-28-spec-ga/index.md)

### Streamable HTTP compatibility note

The 2026-07-28 specification revision changes Streamable HTTP behavior compared with the earlier 2025 revisions. New implementations should not assume the former standalone GET event stream or protocol-level session lifecycle. The endpoint uses POST for client messages, and an SSE response (when used) is scoped to the corresponding request. Request metadata and protocol-version handling are part of the transport contract.

At the start of the MCP implementation milestone, verify the currently published stable specification, pin the protocol version and SDK, and build tests against that version. Do not combine examples from different specification generations without an explicit compatibility layer.

## Cloudflare

- [Durable Objects documentation](https://developers.cloudflare.com/durable-objects/)
- [Use WebSockets with Durable Objects](https://developers.cloudflare.com/durable-objects/best-practices/websockets/)
- [WebSocket Hibernation server example](https://developers.cloudflare.com/durable-objects/examples/websocket-hibernation-server/)
- [Cloudflare Workers documentation](https://developers.cloudflare.com/workers/)
- [Cloudflare API documentation](https://developers.cloudflare.com/api/)

### WebSocket direction

The local MCPNexus bridge is the WebSocket client and initiates the outbound connection. The Durable Object accepts that connection and acts as the WebSocket server. Cloudflare's WebSocket Hibernation API is relevant to the Durable Object's accepted server-side connection; it is not a feature for an outgoing WebSocket created by the Durable Object.

## Tauri

- [Tauri 2 system tray](https://v2.tauri.app/learn/system-tray/)
- [Tauri 2 documentation](https://v2.tauri.app/)

### Linux tray note

Tauri documents Linux-specific limitations for tray events. In particular, some pointer events are not emitted on Linux even when the icon and context menu are available. The initial SwayFX/Wayland target must be tested with a compatible StatusNotifier/AppIndicator host, likely Waybar. Essential actions must not depend solely on an unsupported tray event.

## Firefox

- [MDN: Native Messaging](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging)
- [MDN: WebExtensions](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions)

## Linux desktop integration

- [Sway IPC manual](https://man.archlinux.org/man/sway-ipc.7.en)
- [XDG Desktop Portal documentation](https://flatpak.github.io/xdg-desktop-portal/)
- [PipeWire documentation](https://docs.pipewire.org/)
- [AT-SPI2 documentation](https://gnome.pages.gitlab.gnome.org/at-spi2-core/)

## Reference policy

- Prefer official specifications and upstream documentation.
- Recheck version-sensitive references when each implementation milestone begins.
- Pin exact protocol and library versions in the implementation.
- Treat third-party tutorials and examples as supporting material rather than normative specifications.
