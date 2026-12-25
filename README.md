# claude-meter

Shows how much of your weekly Claude limit is used, when it runs out at your current pace, and when it resets. It has two views: one for you, and a short one for Claude.

Claude Code can't see your usage by itself, so when you ask about it, it guesses. With this and the skill that comes with it, Claude reads the real number.

**For you:** `claude-meter` stays open and updates every 3 seconds (Ctrl+C closes it).

```text
Claude week              62%
█████████████████░░░░░░░░░░░
Full in    ~1d 6h (Fri 20:48)
Resets in  2d 23h (Sun 13:50)
Changed    12m ago
```

The bar is green if the week lasts until the reset, and red if you're on track to run out before it. If your plan has a 5-hour limit, that one shows below the week in the same way.

**For Claude:** `claude-meter -n` prints numbers only, once, so reading it costs very few tokens.

```text
62 1848 4310
```

That's the percent used, the minutes until it's full, and the minutes until the reset. The second one is `-` if the week resets first. `- - 0` means the week has reset and the new percent comes with your next reply.

If your plan has a 5-hour limit, the same three numbers for that one follow on the same line: `62 1848 4310 40 - 180`.

**Fable's own weekly limit:** some plans have one. Add `-f` to either view to see it too, as in `claude-meter -f` or `claude-meter -n -f`. Its three numbers always come last, or `- - -` if there are none. This takes a few seconds, because Claude Code has to be asked for it, but it uses no tokens.

Already using it? See [Update](#update).

## Install

Paste this into Claude Code. It installs the program and the skill:

```text
Install claude-meter from https://github.com/TheDyXer/claude-meter for me. If CLAUDE_CONFIG_DIR is set, use that folder wherever this says ~/.claude (which is %USERPROFILE%\.claude on Windows).

1. claude-meter reads my usage from files that a status line saves, so check "statusLine" in ~/.claude/settings.json first:
   - It runs claude-statusline, or my own script that does: run claude-statusline with "update".
   - It runs statusline.py or statusline.ps1 from claude-statusline: follow the update prompt for the scripts in https://raw.githubusercontent.com/TheDyXer/claude-statusline/main/README.md
   - It runs something else, or there is no status line: give me the link https://github.com/TheDyXer/claude-statusline, ask me "Do you want to use claude-statusline from TheDyXer as your status line?" and let me choose from these two, with these descriptions:
     - Yes: "Shows your model, context and limits, and saves your usage for claude-meter. Replaces the status line you have now"
     - No: "Keeps your own. If it's a script, I add a line that runs claude-statusline in the background, only to save your usage"
   If I say yes, follow the install prompt in that same README.
   If I say no and my status line is a script, make it save my usage too. Download the claude-statusline program as in step 2 of that install prompt, but leave "statusLine" in settings.json as it is. Then make my script pass the JSON it gets on stdin to that program too, after printing its own line, and throw away what the program prints. What my status line shows stays the same, also if that program fails. Back up the script and show me the change before saving it. Then test it with CLAUDE_CONFIG_DIR set to an empty temporary folder, so the test numbers don't end up in my real files: pipe in {"rate_limits":{"seven_day":{"used_percentage":12,"resets_at":<unix time in 3 days>}},"prompt_cache":{"ttl":"1h","expires_at":<unix time in 1 hour>}} and check that claude-meter -n (from step 2) starts with 12 there.
   If I say no and there is no status line, or it's a program you can't edit, change nothing. claude-meter then asks Claude Code for my usage each time, which takes a few seconds and uses no tokens.
2. Download the file for this machine from https://github.com/TheDyXer/claude-meter/releases/latest/download/ into ~/.local/bin (%USERPROFILE%\.local\bin on Windows). Save it as claude-meter (claude-meter.exe on Windows), and make it executable on macOS and Linux.
   - Windows: claude-meter-windows-x86_64.exe
   - macOS: claude-meter-macos-aarch64 (Apple silicon) or claude-meter-macos-x86_64 (Intel)
   - Linux: claude-meter-linux-x86_64 or claude-meter-linux-aarch64
3. Install the skill, so you read my usage instead of guessing it: download https://raw.githubusercontent.com/TheDyXer/claude-meter/main/skills/claude-meter/SKILL.md and save it as ~/.claude/skills/claude-meter/SKILL.md. Read it before saving: it should only tell you to run claude-meter and what its numbers mean.
4. If that bin folder isn't on my PATH, ask me before adding it.
5. Run claude-meter -n by its full path and tell me what the numbers mean. If it says "No weekly number", my week may have just reset (the number comes with my next message), or claude isn't on my PATH.
6. Tell me if my plan has a 5-hour limit. Run claude -p "/usage" to find out, which uses no tokens (in Git Bash on Windows, put MSYS_NO_PATHCONV=1 in front of it). A "Current session" line means it has one, only "Current week" lines mean it doesn't. If it shows neither, ask me "Which Claude plan are you on? It decides if you have a 5-hour limit." and let me choose from these three, with these descriptions:
   - Pro: "Has a 5-hour limit and a weekly limit"
   - Max: "Has a 5-hour limit and a weekly limit"
   - Ultra: "No 5-hour limit on verified accounts, only a weekly limit"
   Then tell me what to expect from claude-meter -n: six numbers from a later reply on, or three for good. Don't take the plan from "claude auth status", because it can be wrong. My answer changes no settings: claude-meter shows the 5-hour limit by itself when there is one.
```

Then ask Claude something like "how much of my week is left?", or open `claude-meter` in a second terminal.

<details>
<summary>Install by hand instead</summary>

Set up [claude-statusline](https://github.com/TheDyXer/claude-statusline#install) first if you want it as your status line (claude-meter [also works without it](#good-to-know)), then:

**macOS / Linux**

```sh
os=$(uname -s | sed 's/Darwin/macos/; s/Linux/linux/')
arch=$(uname -m | sed 's/arm64/aarch64/')
mkdir -p ~/.local/bin ~/.claude/skills/claude-meter
curl -fsSL "https://github.com/TheDyXer/claude-meter/releases/latest/download/claude-meter-$os-$arch" -o ~/.local/bin/claude-meter
chmod +x ~/.local/bin/claude-meter
curl -fsSL https://raw.githubusercontent.com/TheDyXer/claude-meter/main/skills/claude-meter/SKILL.md -o ~/.claude/skills/claude-meter/SKILL.md
```

**Windows** (PowerShell)

```powershell
mkdir -Force "$HOME\.local\bin", "$HOME\.claude\skills\claude-meter" | Out-Null
curl.exe -fsSL https://github.com/TheDyXer/claude-meter/releases/latest/download/claude-meter-windows-x86_64.exe -o "$HOME\.local\bin\claude-meter.exe"
curl.exe -fsSL https://raw.githubusercontent.com/TheDyXer/claude-meter/main/skills/claude-meter/SKILL.md -o "$HOME\.claude\skills\claude-meter\SKILL.md"
```

**From source:** with [Rust](https://rustup.rs) installed, `cargo install --locked --git https://github.com/TheDyXer/claude-meter` puts the program in `~/.cargo/bin`. The skill is a separate download, as above.

</details>

## Update

Paste this into Claude Code. It updates the program and the skill:

```text
Update claude-meter from https://github.com/TheDyXer/claude-meter for me. If CLAUDE_CONFIG_DIR is set, use that folder wherever this says ~/.claude (which is %USERPROFILE%\.claude on Windows).

1. Find my copy: look on my PATH, then in ~/.local/bin. If there is none, stop and tell me to use the install prompt.
2. Download the latest file for this machine from https://github.com/TheDyXer/claude-meter/releases/latest/download/ into a temporary folder, and make it executable on macOS and Linux.
   - Windows: claude-meter-windows-x86_64.exe
   - macOS: claude-meter-macos-aarch64 (Apple silicon) or claude-meter-macos-x86_64 (Intel)
   - Linux: claude-meter-linux-x86_64 or claude-meter-linux-aarch64
3. If it's identical to my copy, the program is up to date. Otherwise run the new file with -n to check that it starts (numbers or "No weekly number" are both fine). Then rename my copy to claude-meter.old (claude-meter.old.exe on Windows), which also works while it's open, and put the new file in its place.
4. Download https://raw.githubusercontent.com/TheDyXer/claude-meter/main/skills/claude-meter/SKILL.md and compare it with ~/.claude/skills/claude-meter/SKILL.md. If they differ, tell me what changed. If my copy has edits of my own, ask me first. Then replace it, or add it if it's missing.
5. If "statusLine" in ~/.claude/settings.json runs claude-statusline, or my own script that does, run claude-statusline with "update" too: the 5-hour limit needs 1.2.0 or newer.
6. Run claude-meter -n and tell me what was updated.
```

## Good to know

- **The 5-hour limit is optional.** It shows up by itself if Claude Code reports one for your plan, and only while one is running: after a reset, the next one starts with your next message. Pro and Max plans have it, [verified Ultra accounts don't](https://support.claude.com/en/articles/11647753-how-do-usage-and-length-limits-work).
- **The percent comes from Claude Code**, with each reply in a terminal session on this computer. What you use elsewhere shows up with your next reply here.
- **It also works without claude-statusline.** If there are no saved numbers, it asks Claude Code with `claude -p "/usage"`. That takes a few seconds and uses no tokens, but there's no history, so "Full in" only knows your average since the reset, and "Changed" is when it last asked.
- **"Full in" is an estimate.** It uses your pace over the last 6 hours (1 hour for the 5-hour limit), or the average since the reset while there's too little history for that.
- **Nothing leaves your computer.** It only reads `weekly-usage.txt` and `five-hour-usage.txt` in `~/.claude` (or the folder in `CLAUDE_CONFIG_DIR`) and has no network code. With `-f`, or if there are no saved numbers, it also runs `claude -p "/usage"`, and Claude Code then asks Anthropic for your usage, the same as when you type `/usage`. While `claude-meter` stays open like that, it does so every 10 minutes.

## Requirements

- A Claude plan with a weekly limit (Pro, Max or Ultra), and an up-to-date Claude Code.
- Best with [claude-statusline](https://github.com/TheDyXer/claude-statusline) 1.1.0 or newer as your status line, or 1.2.0 for the 5-hour limit.
- Without it, and for `-f`: `claude` on your PATH.
- Windows, macOS or Linux, on a 64-bit Intel/AMD or ARM processor. The view for you needs a terminal with ANSI colors, such as Windows Terminal.

## Releasing

Change `version` in `Cargo.toml`, then push a tag with the same number, like `v1.0.1`. GitHub Actions tests and builds it for every system.

## License

[MIT](LICENSE). This is not affiliated with Anthropic.
