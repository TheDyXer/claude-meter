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

`- - 0` means the week has reset and the new percent comes with the next reply.

Six numbers, such as `62 1848 4310 40 - 180`: the last three are the same for the 5-hour limit. Three numbers mean the plan has none, or none is running right now.

Only when Fable's separate weekly limit matters, run `claude-meter -n -f`. It takes a few seconds and uses no tokens. The last three numbers are then Fable's, or `- - -` if the plan has none or it couldn't be read.

- The percent is what Claude Code last reported. The second number is an estimate, so say that when you pass it on.
- If it prints "No weekly number", say so and don't guess. It needs [claude-statusline](https://github.com/TheDyXer/claude-statusline) 1.1.0 or newer as the status line, and a reply since that was set up.
