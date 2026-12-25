---
name: claude-meter
description: Read the user's real Claude usage (weekly, 5-hour if their plan has it, and Fable's own limit), when it runs out at the current pace, and when it resets. Use when the user asks about their usage, limits or quota, or whether a big job still fits in it. Never estimate these numbers yourself.
allowed-tools: Bash(claude-meter -n) Bash(claude-meter -n -f) PowerShell(claude-meter -n) PowerShell(claude-meter -n -f)
---

Run `claude-meter -n`. If the command isn't found, use its full path: `~/.local/bin/claude-meter -n`, or `& "$HOME\.local\bin\claude-meter.exe" -n` in PowerShell. Always pass `-n`: without it you get the view for people, which costs more tokens.

It prints one line, such as `62 1848 4310`:

1. percent of the weekly limit used
2. minutes until 100% at the current pace, or `-` if the week resets first
3. minutes until the weekly reset

If it takes a few seconds, there are no numbers saved by a status line and it's asking Claude Code. That uses no tokens.

`- - 0` means the week has reset and the new percent comes with the next reply.

Six numbers, such as `62 1848 4310 40 - 180`: the last three are the same for the 5-hour limit. Three numbers mean the plan has none, or none is running right now.

Only when Fable's separate weekly limit matters, run `claude-meter -n -f`. It takes a few seconds and uses no tokens. The last three numbers are then Fable's, or `- - -` if the plan has none or it couldn't be read.

- The percent is what Claude Code last reported. The second number is an estimate, so say that when you pass it on.
- If it prints "No weekly number", say so and don't guess. Either the week just reset and the number comes with the next reply, or `claude` isn't on the PATH.
