//! How much of this week's Claude limit is used, and when it runs out at the current pace.
//! In a terminal it stays open and updates every 3 seconds (Ctrl+C ends it); piped, it prints once.
//! `-n` prints numbers only, once: percent used, minutes until full, minutes until the reset.
//! Reads weekly-usage.txt, which claude-statusline 1.1.0+ keeps in Claude Code's config folder:
//! one line per change, with the time of the reply, percent used and reset time.

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use chrono::{Local, TimeZone};

const WEEK: i64 = 7 * 24 * 3600;
/// The current pace is measured over this long
const RECENT: i64 = 6 * 3600;
const WIDTH: usize = 28;
const REFRESH: Duration = Duration::from_secs(3);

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

/// Seconds until 100%, or None if the week resets first. Uses the pace of the last few hours,
/// or the week's average until the readings cover that long or show a rise of 3 points (they
/// are whole percents, so a smaller rise says little).
/// shortcut: that average is too low right after Anthropic lowers the usage mid-week; use the
/// time of the drop if that ever matters.
fn full_in(readings: &[Reading], now: i64) -> Option<i64> {
    let last = readings.last()?;
    if last.used >= 100.0 {
        return Some(0);
    }
    // Usage only falls when Anthropic lowers it. Small dips are sessions reporting out of order.
    let drop = readings
        .windows(2)
        .rposition(|r| r[1].used < r[0].used - 5.0);
    let readings = &readings[drop.map_or(0, |i| i + 1)..];
    let start = readings.iter().rfind(|r| r.at <= now - RECENT);
    let start = start.unwrap_or(&readings[0]);
    let left = last.resets_at - now;
    let measured = (now - start.at).min(RECENT);
    let rise = (last.used - start.used).max(0.0);
    let per_sec = if measured == RECENT || rise >= 3.0 {
        rise / measured.max(1) as f64
    } else {
        last.used / (WEEK - left).max(1) as f64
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

fn report(readings: &[Reading], now: i64, color: bool) -> Option<String> {
    let last = readings.last()?;
    if last.resets_at <= now {
        let when = clock(last.resets_at);
        return Some(format!(
            "Your week reset at {when}.\nThe new number comes with\nyour next Claude Code reply."
        ));
    }
    let full = full_in(readings, now);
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
        "Claude week"
    ))
}

/// The short form for Claude to read. "-" is no number: the week resets before it is full,
/// or it has reset and the new percent isn't known yet.
fn numbers(readings: &[Reading], now: i64) -> Option<String> {
    let last = readings.last()?;
    if last.resets_at <= now {
        return Some("- - 0".into());
    }
    let full = full_in(readings, now).map_or("-".into(), |secs| (secs / 60).to_string());
    let resets = (last.resets_at - now) / 60;
    Some(format!("{:.0} {full} {resets}", last.used))
}

fn main() -> ExitCode {
    let short = std::env::args().nth(1).as_deref() == Some("-n");
    let config = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|dir| !dir.is_empty());
    let config = config
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".claude")));
    let path = config.unwrap_or_default().join("weekly-usage.txt");
    let live = !short && std::io::stdout().is_terminal();
    let mut shown = String::new();
    loop {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let readings: Vec<Reading> = text.lines().filter_map(parse).collect();
        let now = Local::now().timestamp();
        let new = if short {
            numbers(&readings, now)
        } else {
            report(&readings, now, live)
        };
        // No reading now but one before: the status line is just rewriting the file
        if new.is_none() && shown.is_empty() {
            eprintln!(
                "No weekly number in {} yet. It comes with your next reply in Claude Code, \
                 if claude-statusline 1.1.0 or newer is your status line.",
                path.display()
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
        assert_eq!(full_in(&[at(1, 80.0, 48)], NOW), Some(30 * H));
        // 1% in 2 hours is too little to go by
        assert_eq!(
            full_in(&[at(2, 79.0, 48), at(0, 80.0, 48)], NOW),
            Some(30 * H)
        );
        // 50% in 5 days: the reset comes first
        assert_eq!(full_in(&[at(1, 50.0, 48)], NOW), None);
    }

    #[test]
    fn recent_pace_once_there_is_history() {
        // 12% in the last 6 hours, 6% to go
        let busy = [at(20, 60.0, 48), at(7, 82.0, 48), at(1, 94.0, 48)];
        assert_eq!(full_in(&busy, NOW), Some(3 * H));
        // only 2 hours of readings: 10% in 2 hours, 20% to go
        assert_eq!(
            full_in(&[at(2, 70.0, 48), at(0, 80.0, 48)], NOW),
            Some(4 * H)
        );
        // no rise for 7 hours
        assert_eq!(full_in(&[at(20, 60.0, 48), at(7, 94.0, 48)], NOW), None);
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
        assert_eq!(full_in(&lowered, NOW), Some(4 * H));
        // a session reporting late isn't a drop: 8% in 4 hours, 80% to go
        let late = [at(4, 12.0, 48), at(2, 21.0, 48), at(1, 20.0, 48)];
        assert_eq!(full_in(&late, NOW), Some(40 * H));
    }

    #[test]
    fn full_empty_and_past_the_reset() {
        assert_eq!(full_in(&[at(8, 100.0, 48)], NOW), Some(0));
        assert_eq!(full_in(&[at(0, 0.0, 168)], NOW), None);
        assert_eq!(report(&[], NOW, false), None);
        let past = report(&[at(30, 97.0, -1)], NOW, false).unwrap();
        assert!(past.starts_with("Your week reset at "), "{past}");
    }

    #[test]
    fn reads_what_the_status_line_writes() {
        assert_eq!(parse("1790424000 98.5 1790596800"), Some(at(0, 98.5, 48)));
        assert_eq!(parse("half a li"), None);
    }

    #[test]
    fn numbers_only() {
        let short = |reading| numbers(&[reading], NOW).unwrap();
        assert_eq!(short(at(1, 80.0, 48)), "80 1800 2880");
        assert_eq!(short(at(1, 50.0, 48)), "50 - 2880");
        assert_eq!(short(at(30, 97.0, -1)), "- - 0");
        assert_eq!(numbers(&[], NOW), None);
    }

    #[test]
    fn shows_the_lines() {
        let text = report(&[at(1, 80.0, 48)], NOW, false).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Claude week              80%");
        assert_eq!(lines[1], "██████████████████████░░░░░░");
        assert!(lines[2].starts_with("Full in    ~1d 6h ("), "{text}");
        assert!(lines[3].starts_with("Resets in  2d 0h ("), "{text}");
        assert_eq!(lines[4], "Changed    1h 00m ago");
    }
}
