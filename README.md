# open-agent2mind

A desktop app and Rust core for [agent2mind](https://github.com/mindtalk69/agent2mind), a system that
coordinates a fleet of command-line coding agents. One orchestrator plans the work, gives each task to
the agent whose lane fits it, and checks every change before it merges.

> **This is a research project.** The repository is public for a while so its CI can run. It is not
> open to contributions yet: please don't open issues or pull requests. That will change when the
> project is ready for it.

## Background

agent2mind coordinates a fleet of command-line coding agents through a Node service and a web
dashboard. It plans the work, gives each task to the agent whose track record fits it, and requires
an independent review before anything merges. open-agent2mind is its successor, and the place where
we research how to make that coordination dependable.

## Purpose

The plan has four goals. The desktop app comes first; the others follow in phases.

- A desktop app on the operator's workstation, so the fleet can be watched and steered without a
  browser. This is the part being built now.
- Every task an agent runs will happen inside an isolated sandbox
  ([OpenShell](https://github.com/ai-openshell/openshell)), so agents never hold credentials directly.
- The Node service's parts will move to the Rust core one at a time, and Node stays the source of
  truth until each part is proven.
- The same core will also run inside other tools as plugins, starting with Orca and then VS Code, so
  the fleet can be followed from the editor or workspace you already use.

## Platform

The desktop app is built with Tauri 2: WebView2 on Windows, WebKit on macOS and Linux. It connects to
an agent2mind server running on Linux, directly or through an SSH tunnel.

## What's here

| Folder | What it holds |
|---|---|
| `tauri/` | The desktop app: a Tauri 2 shell that connects to an agent2mind server, directly or through SSH, and opens its dashboard. |
| `crates/` | The Rust core: the API types and client, the connection and credential store, and the fleet model. |
| `app/` | An earlier native client built with gpui-kit. It is frozen and no longer extended. |
| `docs/` | Specifications, design notes and the research map. |
| `prototypes/` | Throwaway design prototypes. |

## Status

Early and changing. The desktop app builds for Windows and for Macs with an Intel chip, and CI also
compiles and tests it on Linux. The Rust core runs next to the existing agent2mind Node service, and that service
remains the source of truth for now.

## License

[MIT](LICENSE)
