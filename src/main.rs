//! How much of this week's Claude limit is used, and when it runs out at the current pace.
//! The same for the 5-hour limit, on plans that have one.
//! In a terminal it stays open and updates every 3 seconds (Ctrl+C ends it); piped, it prints once.
//! `-n` prints numbers only, once: percent used, minutes until full, minutes until the reset.
//! `-f` adds Fable's own weekly limit, which takes a few seconds: Claude Code has to be asked for it.
//! Without those files (another status line, or none) it asks Claude Code for everything.
//! Reads the files claude-statusline keeps in Claude Code's config folder, weekly-usage.txt (since
//! 1.1.0) and five-hour-usage.txt (since 1.2.0): one line per change, with the time of the reply, percent used and reset time.

use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread::sleep;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDateTime, TimeZone};

struct Limit {
    name: &'static str,
    /// How its line in `/usage` starts
    usage: &'static str,
    length: i64,
    /// The current pace is measured over this long
    recent: i64,
}

const WEEK: Limit = Limit {
    name: "Claude week",
    usage: "Current week (all models): ",
    length: 7 * 24 * 3600,
    recent: 6 * 3600,
};
const FIVE_HOURS: Limit = Limit {
    name: "Claude 5 hours",
    usage: "Current session: ",
    length: 5 * 3600,
    recent: 3600,
};
const FABLE: Limit = Limit {
    name: "Claude Fable week",
    usage: "Current week (Fable): ",
    ..WEEK
};
const WIDTH: usize = 28;
const REFRESH: Duration = Duration::from_secs(3);
/// Seconds between two `/usage` questions while the view stays open
const ASK_REFRESH: i64 = 600;

#[derive(Debug, PartialEq)]
struct Reading {
    at: i64,
    used: f64,
    resets_at: i64,
}

fn parse(line: &str) -> Option<Reading> {
    let mut fields = line.split(' ');
    Some(Reading {
        at: fields.next()?.parse().ok()?,
        used: fields.next()?.parse().ok()?,
        resets_at: fields.next()?.parse().ok()?,
    })
}

/// Seconds until 100%, or None if the limit resets first. Uses the recent pace, or the average
/// since the last reset until the readings cover that long or show a rise of 3 points (they
/// are whole percents, so a smaller rise says little).
/// shortcut: that average is too low right after Anthropic lowers the usage mid-week; use the
/// time of the drop if that ever matters.
fn full_in(limit: &Limit, readings: &[Reading], now: i64) -> Option<i64> {
    let last = readings.last()?;
    if last.used >= 100.0 {
        return Some(0);
    }
    // Usage only falls when Anthropic lowers it. Small dips are sessions reporting out of order.
    let drop = readings
        .windows(2)
        .rposition(|r| r[1].used < r[0].used - 5.0);
    let readings = &readings[drop.map_or(0, |i| i + 1)..];
    let start = readings.iter().rfind(|r| r.at <= now - limit.recent);
    let start = start.unwrap_or(&readings[0]);
    let left = last.resets_at - now;
    let measured = (now - start.at).min(limit.recent);
    let rise = (last.used - start.used).max(0.0);
    let per_sec = if measured == limit.recent || rise >= 3.0 {
        rise / measured.max(1) as f64
    } else {
        last.used / (limit.length - left).max(1) as f64
    };
    let secs = (100.0 - last.used) / per_sec;
    (secs < left as f64).then_some(secs.round() as i64)
}

fn duration(secs: i64) -> String {
    match secs / 60 {
        ..1 => "<1m".into(),
        mins @ 1..60 => format!("{mins}m"),
        mins @ 60..1440 => format!("{}h {:02}m", mins / 60, mins % 60),
        mins => format!("{}d {}h", mins / 1440, mins % 1440 / 60),
    }
}

fn clock(timestamp: i64) -> String {
    let time = Local.timestamp_opt(timestamp, 0).single();
    time.map_or("?".into(), |t| t.format("%a %H:%M").to_string())
}

fn report(limit: &Limit, readings: &[Reading], now: i64, color: bool) -> Option<String> {
    let last = readings.last()?;
    if last.resets_at <= now {
        let when = clock(last.resets_at);
        return Some(format!(
            "Your week reset at {when}.\nThe new number comes with\nyour next Claude Code reply."
        ));
    }
    let full = full_in(limit, readings, now);
    let (paint, plain) = match (color, full) {
        (false, _) => ("", ""),
        (true, Some(_)) => ("\x1b[31m", "\x1b[0m"),
        (true, None) => ("\x1b[32m", "\x1b[0m"),
    };
    let filled = (last.used / 100.0 * WIDTH as f64)
        .round()
        .clamp(0.0, WIDTH as f64) as usize;
    let bar = "█".repeat(filled) + &"░".repeat(WIDTH - filled);
    let percent = format!("{:.0}%", last.used);
    let full = match full {
        Some(0) => "now".into(),
        Some(secs) => format!("~{} ({})", duration(secs), clock(now + secs)),
        None => "lasts until the reset".into(),
    };
    let resets = format!(
        "{} ({})",
        duration(last.resets_at - now),
        clock(last.resets_at)
    );
    let age = duration(now - last.at);
    Some(format!(
        "{:<24}{paint}{percent:>4}\n{bar}{plain}\n\
         Full in    {full}\nResets in  {resets}\nChanged    {age} ago",
        limit.name
    ))
}

/// The short form for Claude to read. "-" is no number: the week resets before it is full,
/// or it has reset and the new percent isn't known yet.
fn numbers(limit: &Limit, readings: &[Reading], now: i64) -> Option<String> {
    let last = readings.last()?;
    if last.resets_at <= now {
        return Some("- - 0".into());
    }
    let full = full_in(limit, readings, now).map_or("-".into(), |secs| (secs / 60).to_string());
    let resets = (last.resets_at - now) / 60;
    Some(format!("{:.0} {full} {resets}", last.used))
}

/// The week, then the 5-hour limit if one is running. Not every plan has it, and after a reset
/// the next one only starts with your next message. Fable comes last, if it was asked for.
fn show(
    week: &[Reading],
    hours: &[Reading],
    fable: Option<&[Reading]>,
    now: i64,
    short: bool,
    color: bool,
) -> Option<String> {
    let view = |limit, readings| match short {
        true => numbers(limit, readings, now),
        false => report(limit, readings, now, color),
    };
    let mut parts = vec![view(&WEEK, week)?];
    if hours.last().is_some_and(|last| last.resets_at > now) {
        parts.extend(view(&FIVE_HOURS, hours));
    }
    if let Some(fable) = fable {
        let none = match short {
            true => "- - -",
            false => "Claude Code shows no separate Fable limit.",
        };
        parts.push(view(&FABLE, fable).unwrap_or(none.into()));
    }
    Some(parts.join(if short { " " } else { "\n\n" }))
}

/// `/usage` prints every limit without using tokens, also Fable's, which Claude Code doesn't give
/// to status lines. Hooks and MCP servers would only slow it down.
fn ask_usage() -> Option<String> {
    let home = std::env::home_dir()?;
    // On Windows, npm installs claude.cmd
    let mut claude = ["claude", "claude.cmd"].iter().find_map(|name| {
        Command::new(name)
            .args(["-p", "/usage", "--strict-mcp-config"])
            .args(["--no-session-persistence", "--settings"])
            .arg(r#"{"disableAllHooks":true}"#)
            // not in whatever project this runs in: that could bring its own settings
            .current_dir(&home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    })?;
    // About 2 KB of output, so it fits in the pipe while this waits up to 30 seconds
    for _ in 0..300 {
        if claude.try_wait().ok()?.is_some() {
            let mut text = String::new();
            claude.stdout.take()?.read_to_string(&mut text).ok()?;
            return Some(text);
        }
        sleep(Duration::from_millis(100));
    }
    let _ = claude.kill();
    None
}

fn parse_usage(text: &str, limit: &Limit, now: i64) -> Option<Reading> {
    let mut lines = text.lines();
    let line = lines.find_map(|line| line.strip_prefix(limit.usage))?;
    let (used, rest) = line.split_once("% used")?;
    Some(Reading {
        at: now,
        used: used.parse().ok()?,
        resets_at: reset_time(rest.split_once("resets ")?.1, now)?,
    })
}

/// "Dec 25, 6am (Europe/Budapest)", with minutes and a year only when they're needed
fn reset_time(text: &str, now: i64) -> Option<i64> {
    let (date, time) = text.split(" (").next()?.rsplit_once(", ")?;
    let time = match time.contains(':') {
        true => time.into(),
        false => time.replace("am", ":00am").replace("pm", ":00pm"),
    };
    let year = Local.timestamp_opt(now, 0).single()?.year();
    let dates = [
        date.into(),
        format!("{date}, {year}"),
        format!("{date}, {}", year + 1),
    ];
    dates.iter().find_map(|date| {
        let local =
            NaiveDateTime::parse_from_str(&format!("{date}, {time}"), "%b %d, %Y, %I:%M%P").ok()?;
        let resets_at = Local.from_local_datetime(&local).earliest()?.timestamp();
        (resets_at > now).then_some(resets_at)
    })
}

fn read(path: &Path) -> Vec<Reading> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().filter_map(parse).collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag| args.iter().any(|arg| arg == flag);
    let (short, with_fable) = (has("-n"), has("-f"));
    let config = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty());
    let config = config
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".claude")));
    let config = config.unwrap_or_default();
    let week = config.join("weekly-usage.txt");
    let hours = config.join("five-hour-usage.txt");
    let mut has_files = false;
    let mut usage: [Vec<Reading>; 3] = Default::default();
    let mut asked_at = 0;
    let live = !short && std::io::stdout().is_terminal();
    let mut shown = String::new();
    loop {
        let now = Local::now().timestamp();
        let files = (read(&week), read(&hours));
        // Once there was a reading, an empty file is just being rewritten
        has_files |= !files.0.is_empty();
        // The view that stays open shows what's in the files first
        let ask = !has_files || with_fable && (!live || !shown.is_empty());
        if ask && now - asked_at >= ASK_REFRESH {
            asked_at = now;
            let text = ask_usage().unwrap_or_default();
            for (old, limit) in usage.iter_mut().zip([WEEK, FIVE_HOURS, FABLE]) {
                // No answer now but one before: keep that one
                if let Some(new) = parse_usage(&text, &limit, now) {
                    *old = vec![new];
                }
            }
        }
        let [asked_week, asked_hours, fable] = &usage;
        let (week_now, hours_now) = match has_files {
            true => (&files.0, &files.1),
            false => (asked_week, asked_hours),
        };
        let fable = (with_fable && asked_at > 0).then_some(fable.as_slice());
        let new = show(week_now, hours_now, fable, now, short, live);
        if new.is_none() && shown.is_empty() {
            eprintln!(
                "No weekly number: {} has none, and Claude Code didn't give one either. If your week \
                 just reset, it comes with your next reply. If not, check that `claude` is on your \
                 PATH and that `claude -p \"/usage\"` shows your weekly limit.",
                week.display()
            );
            return ExitCode::FAILURE;
        }
        if let Some(new) = new.filter(|new| *new != shown) {
            let erase = match shown.lines().count() {
                0 => String::new(),
                lines => format!("\x1b[{lines}A\x1b[J"),
            };
            println!("{erase}{new}");
            shown = new;
        }
        if !live {
            return ExitCode::SUCCESS;
        }
        sleep(REFRESH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 3600;
    const NOW: i64 = 1_790_424_000;

    fn at(hours_ago: i64, used: f64, resets_in: i64) -> Reading {
        Reading {
            at: NOW - hours_ago * H,
            used,
            resets_at: NOW + resets_in * H,
        }
    }

    #[test]
    fn week_average_until_there_is_history() {
        // 80% in 5 of 7 days: the other 20% lasts 30 hours
        assert_eq!(full_in(&WEEK, &[at(1, 80.0, 48)], NOW), Some(30 * H));
        // 1% in 2 hours is too little to go by
        assert_eq!(
            full_in(&WEEK, &[at(2, 79.0, 48), at(0, 80.0, 48)], NOW),
            Some(30 * H)
        );
        // 50% in 5 days: the reset comes first
        assert_eq!(full_in(&WEEK, &[at(1, 50.0, 48)], NOW), None);
    }

    #[test]
    fn recent_pace_once_there_is_history() {
        // 12% in the last 6 hours, 6% to go
        let busy = [at(20, 60.0, 48), at(7, 82.0, 48), at(1, 94.0, 48)];
        assert_eq!(full_in(&WEEK, &busy, NOW), Some(3 * H));
        // only 2 hours of readings: 10% in 2 hours, 20% to go
        assert_eq!(
            full_in(&WEEK, &[at(2, 70.0, 48), at(0, 80.0, 48)], NOW),
            Some(4 * H)
        );
        // no rise for 7 hours
        assert_eq!(
            full_in(&WEEK, &[at(20, 60.0, 48), at(7, 94.0, 48)], NOW),
            None
        );
    }

    #[test]
    fn pace_restarts_when_usage_is_lowered() {
        // lowered from 98% to 20% 4 hours ago, 40% since then
        let lowered = [
            at(9, 90.0, 48),
            at(5, 98.0, 48),
            at(4, 20.0, 48),
            at(0, 60.0, 48),
        ];
        assert_eq!(full_in(&WEEK, &lowered, NOW), Some(4 * H));
        // a session reporting late isn't a drop: 8% in 4 hours, 80% to go
        let late = [at(4, 12.0, 48), at(2, 21.0, 48), at(1, 20.0, 48)];
        assert_eq!(full_in(&WEEK, &late, NOW), Some(40 * H));
    }

    #[test]
    fn full_empty_and_past_the_reset() {
        assert_eq!(full_in(&WEEK, &[at(8, 100.0, 48)], NOW), Some(0));
        assert_eq!(full_in(&WEEK, &[at(0, 0.0, 168)], NOW), None);
        assert_eq!(report(&WEEK, &[], NOW, false), None);
        let past = report(&WEEK, &[at(30, 97.0, -1)], NOW, false).unwrap();
        assert!(past.starts_with("Your week reset at "), "{past}");
    }

    #[test]
    fn reads_what_the_status_line_writes() {
        assert_eq!(parse("1790424000 98.5 1790596800"), Some(at(0, 98.5, 48)));
        assert_eq!(parse("half a li"), None);
    }

    #[test]
    fn numbers_only() {
        let short = |reading| numbers(&WEEK, &[reading], NOW).unwrap();
        assert_eq!(short(at(1, 80.0, 48)), "80 1800 2880");
        assert_eq!(short(at(1, 50.0, 48)), "50 - 2880");
        assert_eq!(short(at(30, 97.0, -1)), "- - 0");
        assert_eq!(numbers(&WEEK, &[], NOW), None);
    }

    #[test]
    fn five_hour_limit_only_while_it_runs() {
        let min = |ago: i64, used, resets_in: i64| Reading {
            at: NOW - ago * 60,
            used,
            resets_at: NOW + resets_in * 60,
        };
        let week = [at(1, 50.0, 48)];
        let both = |hours: &[Reading]| show(&week, hours, None, NOW, true, false).unwrap();
        // 40% in the first 2 of 5 hours: the other 60% lasts 3 hours, just too long
        assert_eq!(both(&[min(5, 40.0, 180)]), "50 - 2880 40 - 180");
        // 30% in the last hour, 20% to go
        let busy = [min(70, 50.0, 100), min(5, 80.0, 100)];
        assert_eq!(both(&busy), "50 - 2880 80 40 100");
        // the plan has none, or it has reset
        assert_eq!(both(&[]), "50 - 2880");
        assert_eq!(both(&[min(90, 80.0, -1)]), "50 - 2880");
        let text = show(&week, &busy, None, NOW, false, false).unwrap();
        let line = text.lines().nth(6).unwrap();
        assert_eq!(line, "Claude 5 hours           80%", "{text}");
    }

    #[test]
    fn limits_from_the_usage_command() {
        let local = |y, mo, d, h, mi| {
            let time = Local.with_ymd_and_hms(y, mo, d, h, mi, 0);
            time.unwrap().timestamp()
        };
        let now = local(2026, 12, 24, 14, 24);
        let text = "Current session: 4% used · resets Dec 24, 6:10pm (Europe/Budapest)\n\
                    Current week (all models): 96% used · day 7 of 7 · resets Dec 25, 6am (Europe/Budapest)\n\
                    Current week (Fable): 12% used · resets Dec 25, 6am (Europe/Budapest)\n";
        let reading = |used, resets_at| {
            Some(Reading {
                at: now,
                used,
                resets_at,
            })
        };
        let week_end = local(2026, 12, 25, 6, 0);
        assert_eq!(parse_usage(text, &WEEK, now), reading(96.0, week_end));
        assert_eq!(parse_usage(text, &FABLE, now), reading(12.0, week_end));
        assert_eq!(
            parse_usage(text, &FIVE_HOURS, now),
            reading(4.0, local(2026, 12, 24, 18, 10))
        );
        // no reset time until the first message of a new week, and not every plan has every limit
        let new_week = "Current week (all models): 0% used";
        assert_eq!(parse_usage(new_week, &WEEK, now), None);
        assert_eq!(parse_usage(new_week, &FIVE_HOURS, now), None);

        let next = local(2027, 1, 2, 18, 30);
        assert_eq!(reset_time("Jan 2, 6:30pm (UTC)", now), Some(next));
        assert_eq!(reset_time("Jan 2, 2027, 6:30pm (UTC)", now), Some(next));
        assert_eq!(reset_time("soon", now), None);

        // always the last three numbers, also when there's no answer
        let week = [at(1, 50.0, 48)];
        let short = |fable: Option<&[Reading]>| show(&week, &[], fable, NOW, true, false).unwrap();
        assert_eq!(short(Some(&[at(0, 0.0, 48)])), "50 - 2880 0 - 2880");
        assert_eq!(short(Some(&[])), "50 - 2880 - - -");
        assert_eq!(short(None), "50 - 2880");
    }

    #[test]
    fn shows_the_lines() {
        let text = report(&WEEK, &[at(1, 80.0, 48)], NOW, false).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Claude week              80%");
        assert_eq!(lines[1], "██████████████████████░░░░░░");
        assert!(lines[2].starts_with("Full in    ~1d 6h ("), "{text}");
        assert!(lines[3].starts_with("Resets in  2d 0h ("), "{text}");
        assert_eq!(lines[4], "Changed    1h 00m ago");
    }
}
