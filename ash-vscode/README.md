# Ash — VS Code Extension

Syntax highlighting, check, and run commands for Ash v0 (`.ash`) scripts.

## VS Code Extension

Language support for Ash v0 `.ash` scripts: syntax highlighting, checking, and running.

The extension provides language tooling only — the Ash runtime is a separate CLI. Install it via npm or download it from GitHub Releases:

```sh
npm i -g @ash-lang/cli
```

### Features

- Syntax highlighting for Ash v0 — types and interfaces, regex field rules, agent declarations, tasks, flows, contracts, bounded loops, handlers, interpolation, file references and durations
- Check script — runs `ash check <file> --json` and reports diagnostics inline
- Run script — runs `ash run <file>` and streams stdout/stderr to the output panel
- Stop script — terminates the running script

### Commands

| Command | Title | Description |
|---------|-------|-------------|
| `ash.runScript` | Ash: Run Script | Run the active `.ash` file |
| `ash.checkScript` | Ash: Check Script | Statically check the active `.ash` file |
| `ash.stopScript` | Ash: Stop Script | Stop a running script |

Run from the Command Palette (`Ctrl+Shift+P`) or right-click an `.ash` file in the editor.