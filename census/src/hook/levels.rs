// SPDX-License-Identifier: MPL-2.0
//! Decides which context and limit levels the hook has newly crossed and words them.

use super::{Budget, LimitLevels};
use crate::context::ContextUse;
use crate::limits::{
    DailyStatus, Forecast, Full, LimitStatus, MonthStatus, Reading, WindowStatus, when,
};
use capsa_core::census_snapshot::Window;
use std::collections::BTreeSet;

/// The levels already shown in one session.
pub(super) type Shown = BTreeSet<String>;

const CONTEXT_INFO_PCT: f64 = 60.0;
const CONTEXT_HANDOFF_PCT: f64 = 80.0;
/// Below this share after a compaction, the context levels show again.
const CONTEXT_REARM_PCT: f64 = 50.0;
/// A weekly reset this close, with enough unused, is worth telling the user.
const WEEKLY_NEAR_S: u64 = 12 * 3600;
const WEEKLY_LEFT_PCT: f64 = 30.0;
const LIMIT_ADVICE: &str = "Finish the current step, then stop and ask the user whether to \
    continue. Current numbers: `census limits`.";
const BUDGET_ADVICE: &str = "Avoid large parallel agent batches; tell the user.";
/// The five-hour forecast waits until this much of its window has passed.
const FIVE_HOUR_MIN_ELAPSED_S: u64 = 30 * 60;
/// The weekly forecast needs this many weeks of history mapped to weekly windows.
const WEEKLY_BASIS_WEEKS: f64 = 2.0;
/// The budget warns at this share of the budget of the month, then again when it is used up.
const BUDGET_WARN_PCT: f64 = 80.0;
const BUDGET_FULL_PCT: f64 = 100.0;
/// The daily rungs above 100 % continue at each full multiple, up to this many of them.
const DAILY_MULTIPLE_CAP: u32 = 1000;
const DAILY_PREFIX: &str = "day:";
/// A projection is said only after this much of the month, since the first days are noise.
const PROJECTION_MIN_ELAPSED_S: u64 = 3 * 86_400;
/// The status line comes back after this long without a prompt: the main agent's cache TTL.
const STATUS_GAP_S: u64 = 3600;
const PROMPT_KEY: &str = "prompt:";
/// Marks a session that has seen the usage-history hint.
const USAGE_HINT_KEY: &str = "usage:";
/// Points a history question at the report commands instead of the transcripts.
const USAGE_HINT: &str = "census: for usage history (hand-backs, tool use, cost by day or \
role) run `census usage` (`--handbacks`, `--tools`, `--days N`) or `census session` instead of \
reading ~/.claude transcripts for usage stats.";

/// Returns the messages for the levels crossed and not yet in `shown`, and records them there.
/// A context below the re-arm share clears the context levels; when one was shown, the message
/// says the context was compacted, with the tokens before and after when `compacted` gives them.
pub(super) fn decide(
    context: Option<&ContextUse>,
    limits: Option<LimitLevels>,
    budget: Option<&Budget>,
    compacted: Option<(u64, u64)>,
    now: u64,
    shown: &mut Shown,
) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(context.and_then(|c| context_message(c, compacted, shown)));
    if let Some(l) = limits {
        for w in &l.status.windows {
            let thresholds = if w.window == Window::FiveHour {
                l.five_hour
            } else {
                l.weekly
            };
            out.extend(limit_message(w, l.status, thresholds, shown));
            if w.window == Window::SevenDay {
                out.extend(weekly_left_message(w, now, shown));
            }
        }
    }
    let daily = budget.and_then(|b| {
        let d = b.daily.as_ref()?;
        daily_message(d, b.month, b.thresholds, shown)
    });
    let daily_said = daily.is_some();
    out.extend(daily);
    out.extend(budget.and_then(|b| budget_message(b.month, shown, daily_said)));
    out.into_iter().map(|m| stamp(now, m)).collect()
}

/// Puts the local time of `now` after the `census:` of a warning, so that a time it names, such as
/// a forecast's full or reset time, can be placed in the day.
fn stamp(now: u64, message: String) -> String {
    match message.strip_prefix("census: ") {
        Some(body) => format!("census: now {}; {body}", when(now)),
        None => message,
    }
}

/// Words the status line, which starts with the local time of `now` so that a forecast can be
/// placed in the day. The context, then each limit window with a share and its reset, then the
/// budget follow. `None` when none of them is known: the time alone is not a status.
pub(super) fn status_message(
    now: u64,
    c: Option<&ContextUse>,
    limits: Option<&LimitStatus>,
    month: Option<&MonthStatus>,
) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(c) = c {
        parts.push(format!(
            "context {} of {} (compaction at {})",
            tokens(c.tokens),
            tokens(c.threshold.tokens),
            tokens(c.threshold.tokens)
        ));
    }
    for w in limits.iter().flat_map(|l| &l.windows) {
        let Some(used) = w.used else {
            continue;
        };
        let label = if w.window == Window::FiveHour {
            "5h"
        } else {
            "week"
        };
        let reset = w
            .reset_at
            .map_or_else(String::new, |r| format!(" (reset {})", when(r)));
        parts.push(format!("{label} {used:.0}%{reset}"));
    }
    if let Some(m) = month {
        let budget = m
            .budget_usd
            .zip(m.percent)
            .map_or_else(String::new, |(b, p)| format!(" of {} ({p:.0}%)", usd(b)));
        parts.push(format!(
            "budget {}{budget}, month ends near {}, {} days left",
            usd(m.spent_usd),
            usd(m.projected_usd),
            m.days_left
        ));
    }
    if parts.is_empty() {
        return None;
    }
    parts.insert(0, format!("now {}", when(now)));
    Some(format!("census: status: {}.", parts.join("; ")))
}

fn usd(v: f64) -> String {
    format!("${v:.0}")
}

/// The daily rungs reached today: each configured threshold, then each full multiple of 100 % the
/// spend has reached. Each is said once per local day; a call that crosses several says only the
/// highest, and the days before today are forgotten.
fn daily_message(
    d: &DailyStatus,
    m: &MonthStatus,
    thresholds: &[u32],
    shown: &mut Shown,
) -> Option<String> {
    let day = format!("{DAILY_PREFIX}{}:", m.today.start);
    shown.retain(|k| !k.starts_with(DAILY_PREFIX) || k.starts_with(&day));
    let multiples = (d.percent / BUDGET_FULL_PCT)
        .floor()
        .min(f64::from(DAILY_MULTIPLE_CAP)) as u32;
    let mut rungs: Vec<u32> = thresholds.iter().copied().filter(|t| *t > 0).collect();
    rungs.extend((1..=multiples).map(|k| k * 100));
    let fresh: Vec<u32> = rungs
        .into_iter()
        .filter(|r| f64::from(*r) <= d.percent && !shown.contains(&format!("{day}{r}")))
        .collect();
    let top = *fresh.iter().max()?;
    shown.extend(fresh.iter().map(|r| format!("{day}{r}")));
    let today = format!("{} of {} today", usd2(d.usd), usd2(d.limit));
    let projected = usd(m.projected_usd);
    if top >= 100 {
        let of_budget = m
            .budget_usd
            .map(|b| format!(" of {}", usd(b)))
            .unwrap_or_default();
        return Some(format!(
            "census: daily budget reached: {today}; at this pace the month ends near \
             {projected}{of_budget}. Wrap up the current task and tell the user before starting \
             new work."
        ));
    }
    let month = match m.budget_usd {
        Some(budget) => format!("month {} of {}", usd(m.spent_usd), usd(budget)),
        None => format!("month {}", usd(m.spent_usd)),
    };
    Some(format!(
        "census: daily budget {top}%: {today}; {month}, at this pace the month ends near {projected}."
    ))
}

fn usd2(v: f64) -> String {
    format!("${v:.2}")
}

/// The budget rungs and the projection, once per month (its start time). A projection that the
/// daily line of the same call already states is marked as said, not repeated.
fn budget_message(m: &MonthStatus, shown: &mut Shown, daily_said: bool) -> Option<String> {
    let (budget, percent) = (m.budget_usd?, m.percent?);
    let key = |what: &str| format!("bud:{what}:{}", m.start);
    let mut hit = Vec::new();
    let projected =
        percent < BUDGET_FULL_PCT && m.projected_over && m.elapsed_s >= PROJECTION_MIN_ELAPSED_S;
    let said = projected && !daily_said;
    if said {
        hit.push(key("proj"));
    } else if projected {
        shown.insert(key("proj"));
    }
    if percent >= BUDGET_WARN_PCT {
        hit.push(key("80"));
    }
    if percent >= BUDGET_FULL_PCT {
        hit.push(key("100"));
    }
    if hit.is_empty() || hit.iter().all(|k| shown.contains(k)) {
        return None;
    }
    shown.extend(hit);
    let state = if percent >= BUDGET_FULL_PCT {
        "used up".to_owned()
    } else {
        format!("{percent:.0}% used")
    };
    let projection = if said {
        format!(", on course for {} by month end", usd(m.projected_usd))
    } else {
        String::new()
    };
    Some(format!(
        "census: monthly budget {state} ({} of {}, {} days left{projection}). {BUDGET_ADVICE}",
        usd(m.spent_usd),
        usd(budget),
        m.days_left
    ))
}

/// Records a UserPromptSubmit at `now` in `shown` and says whether the status line is due: the
/// first prompt of the session, or one after more than `STATUS_GAP_S` without a prompt.
pub(super) fn prompt_due(shown: &mut Shown, now: u64) -> bool {
    let last = shown
        .iter()
        .find_map(|k| k.strip_prefix(PROMPT_KEY)?.parse::<u64>().ok());
    shown.retain(|k| !k.starts_with(PROMPT_KEY));
    shown.insert(format!("{PROMPT_KEY}{now}"));
    last.is_none_or(|t| now.saturating_sub(t) > STATUS_GAP_S)
}

/// Records the usage-history hint in `shown` and returns it the first time a session sees it.
pub(super) fn usage_hint(shown: &mut Shown) -> Option<String> {
    shown
        .insert(USAGE_HINT_KEY.to_owned())
        .then(|| USAGE_HINT.to_owned())
}

fn tokens(n: u64) -> String {
    format!("{}k", n.saturating_add(500) / 1000)
}

fn context_message(
    c: &ContextUse,
    compacted: Option<(u64, u64)>,
    shown: &mut Shown,
) -> Option<String> {
    if c.percent < CONTEXT_REARM_PCT {
        let info_shown = shown.remove("ctx60");
        let handoff_shown = shown.remove("ctx80");
        return (info_shown || handoff_shown).then(|| rearm_message(c, compacted));
    }
    let handoff = c.percent >= CONTEXT_HANDOFF_PCT;
    if c.percent < CONTEXT_INFO_PCT || shown.contains(if handoff { "ctx80" } else { "ctx60" }) {
        return None;
    }
    shown.insert("ctx60".to_owned());
    let mut text = format!(
        "census: context {} of {} (compaction at {}).",
        tokens(c.tokens),
        tokens(c.threshold.tokens),
        tokens(c.threshold.tokens)
    );
    if handoff {
        shown.insert("ctx80".to_owned());
        text.push_str(
            " At the next task boundary, suggest a handoff to the user (session-handoff skill).",
        );
    }
    Some(text)
}

/// Words the re-arm: the context is small again, so earlier notes that it is full are outdated.
fn rearm_message(c: &ContextUse, compacted: Option<(u64, u64)>) -> String {
    let before_after = compacted.map_or_else(String::new, |(pre, post)| {
        format!(" ({} → {})", tokens(pre), tokens(post))
    });
    format!(
        "census: context was compacted{before_after}; now {} of {} (compaction at {}). \
         Earlier notes that the context is nearly full are outdated.",
        tokens(c.tokens),
        tokens(c.threshold.tokens),
        tokens(c.threshold.tokens)
    )
}

/// Returns the message of one window when it crosses a threshold not yet said in this window
/// instance (its reset time). Several thresholds crossed at once make one message, which carries
/// the projection of the window when one is due.
fn limit_message(
    w: &WindowStatus,
    l: &LimitStatus,
    thresholds: &[u32],
    shown: &mut Shown,
) -> Option<String> {
    let (reset, used) = (w.reset_at?, w.used?);
    let tag = window_tag(w.window);
    let crossed: Vec<u32> = thresholds
        .iter()
        .copied()
        .filter(|pct| used >= f64::from(*pct))
        .collect();
    let keys: Vec<String> = crossed
        .iter()
        .map(|pct| format!("{tag}:{pct}:{reset}"))
        .collect();
    if keys.iter().all(|k| shown.contains(k)) {
        return None;
    }
    shown.extend(keys);
    let advice = crossed
        .iter()
        .max()
        .is_some_and(|top| *top >= stop_pct(w.window) || Some(top) == thresholds.iter().max())
        .then_some(LIMIT_ADVICE);
    Some(limit_text(w, used, reset, projection(w, l), advice))
}

/// The share of the window from which a threshold line recommends stopping; below it the line is
/// a heads-up. The last threshold of a list always recommends stopping, so a custom list that
/// ends under this share still gets advice. The five-hour window recommends stopping at its first
/// threshold.
const fn stop_pct(window: Window) -> u32 {
    match window {
        Window::FiveHour => 0,
        Window::SevenDay => 95,
    }
}

/// Returns the forecast a threshold line may carry: the time the five-hour window is full, once
/// it is `FIVE_HOUR_MIN_ELAPSED_S` old, or the time the week runs out, with two weeks of basis.
fn projection(w: &WindowStatus, l: &LimitStatus) -> Option<(u64, &'static str)> {
    let elapsed = w
        .start
        .is_some_and(|s| l.now.saturating_sub(s) >= FIVE_HOUR_MIN_ELAPSED_S);
    match (w.window, w.full, l.forecast.as_ref()) {
        (Window::FiveHour, Some(Full::At { t }), _) if elapsed => Some((t, "full around")),
        (Window::SevenDay, _, Some(Forecast::RunsOut { t }))
            if l.basis.mapped_weeks >= WEEKLY_BASIS_WEEKS =>
        {
            Some((*t, "runs out around"))
        }
        _ => None,
    }
}

fn limit_text(
    w: &WindowStatus,
    used: f64,
    reset: u64,
    projection: Option<(u64, &'static str)>,
    advice: Option<&'static str>,
) -> String {
    let tag = window_tag(w.window);
    let source = match w.reading {
        Some(Reading::Estimated { .. }) => " (estimated)",
        _ => "",
    };
    let projected =
        projection.map_or_else(String::new, |(t, words)| format!(", {words} {}", when(t)));
    let advice = advice.map_or_else(String::new, |a| format!(" {a}"));
    format!(
        "census: {tag} limit {used:.0}%{source}{projected}, reset {}.{advice}",
        when(reset)
    )
}

fn weekly_left_message(w: &WindowStatus, now: u64, shown: &mut Shown) -> Option<String> {
    let (reset, used) = (w.reset_at?, w.used?);
    let left = 100.0 - used;
    let until = reset.checked_sub(now).filter(|s| *s > 0)?;
    if until > WEEKLY_NEAR_S || left < WEEKLY_LEFT_PCT || !shown.insert(format!("7d:left:{reset}"))
    {
        return None;
    }
    Some(format!(
        "census: weekly limit resets in {} h with {left:.0}% left.",
        (until + 1800) / 3600
    ))
}

fn window_tag(window: Window) -> &'static str {
    match window {
        Window::FiveHour => "5h",
        Window::SevenDay => "7d",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DEFAULT_FIVE_HOUR_THRESHOLDS, DEFAULT_WEEKLY_THRESHOLDS};

    const HOUR: u64 = 3600;

    fn window(window: Window, used: f64, reset: u64, full: Option<Full>) -> WindowStatus {
        WindowStatus {
            window,
            start: Some(0),
            reset_at: Some(reset),
            used: Some(used),
            reading: None,
            calibration: None,
            full,
        }
    }

    use crate::limits::{Basis, Burn, DailySource, FiveHourDay, Pattern, Today};

    fn month(spent: f64, elapsed_days: u64) -> MonthStatus {
        let start = 1_000_000;
        MonthStatus::new(
            spent,
            start,
            start + 30 * 86_400,
            start + elapsed_days * 86_400,
            Some(200.0),
            true,
            Today::default(),
        )
    }

    const RUNGS: [u32; 3] = [50, 80, 100];

    fn daily_status(usd: f64, limit: f64) -> DailyStatus {
        DailyStatus {
            usd,
            limit,
            source: DailySource::Derived,
            percent: 100.0 * usd / limit,
        }
    }

    /// The month of the test, with today starting at `day`.
    fn on_day(mut m: MonthStatus, day: u64) -> MonthStatus {
        m.today.start = day;
        m
    }

    #[test]
    fn the_daily_budget_warns_at_each_threshold_once_then_at_each_full_multiple() {
        let m = on_day(month(100.0, 20), 1_000_000);
        let mut shown = Shown::new();
        let mut said = |usd: f64| daily_message(&daily_status(usd, 8.0), &m, &RUNGS, &mut shown);
        assert_eq!(
            said(4.0).as_deref(),
            Some(
                "census: daily budget 50%: $4.00 of $8.00 today; month $100 of $200, at this pace the month ends near $150."
            )
        );
        assert_eq!(said(4.0), None);
        assert!(
            said(6.4)
                .is_some_and(|s| s.starts_with("census: daily budget 80%: $6.40 of $8.00 today;"))
        );
        assert_eq!(
            said(8.4).as_deref(),
            Some(
                "census: daily budget reached: $8.40 of $8.00 today; at this pace the month ends near $150 of $200. Wrap up the current task and tell the user before starting new work."
            )
        );
        assert_eq!(said(9.0), None);
        assert!(
            said(16.0)
                .is_some_and(|s| s.starts_with("census: daily budget reached: $16.00 of $8.00"))
        );
        assert_eq!(said(16.5), None);
        assert!(said(24.0).is_some_and(|s| s.contains("$24.00 of $8.00")));
    }

    #[test]
    fn a_call_that_crosses_several_rungs_says_only_the_highest() {
        let m = on_day(month(100.0, 20), 1_000_000);
        let mut shown = Shown::new();
        let jump = daily_message(&daily_status(12.0, 8.0), &m, &RUNGS, &mut shown);
        assert!(jump.is_some_and(|s| s.starts_with("census: daily budget reached: ")));
        assert_eq!(
            daily_message(&daily_status(4.0, 8.0), &m, &RUNGS, &mut shown),
            None
        );
    }

    #[test]
    fn a_new_day_shows_the_rungs_again_and_forgets_the_old_day() {
        let mut shown = Shown::new();
        let first = on_day(month(100.0, 20), 1_000_000);
        assert!(daily_message(&daily_status(4.0, 8.0), &first, &RUNGS, &mut shown).is_some());
        let next = on_day(month(100.0, 20), 1_086_400);
        assert!(daily_message(&daily_status(4.0, 8.0), &next, &RUNGS, &mut shown).is_some());
        assert!(!shown.iter().any(|k| k.contains("1000000")));
    }

    #[test]
    fn without_a_monthly_budget_the_daily_line_names_only_the_month() {
        let m = MonthStatus::new(
            100.0,
            1_000_000,
            1_000_000 + 30 * 86_400,
            1_000_000 + 20 * 86_400,
            None,
            true,
            Today {
                start: 1_000_000 + 19 * 86_400,
                usd: 4.0,
                days_left: 10,
            },
        );
        let text = daily_message(&daily_status(4.0, 8.0), &m, &RUNGS, &mut Shown::new());
        assert_eq!(
            text.as_deref(),
            Some(
                "census: daily budget 50%: $4.00 of $8.00 today; month $100, at this pace the month ends near $150."
            )
        );
    }

    #[test]
    fn a_projection_the_daily_line_states_is_not_repeated_in_the_monthly_line() {
        let m = month(90.0, 10);
        let mut stated = Shown::new();
        assert_eq!(budget_message(&m, &mut stated, true), None);
        let mut alone = Shown::new();
        assert!(budget_message(&m, &mut alone, false).is_some_and(|s| s.contains("on course for")));
    }

    #[test]
    fn the_budget_warns_at_eighty_percent_once_and_again_when_used_up() {
        let mut shown = Shown::new();
        assert_eq!(budget_message(&month(100.0, 20), &mut shown, false), None);
        let warn = budget_message(&month(170.0, 20), &mut shown, false).unwrap();
        assert!(warn.starts_with("census: monthly budget 85% used ($170 of $200, 10 days left"));
        assert_eq!(budget_message(&month(175.0, 20), &mut shown, false), None);
        let full = budget_message(&month(205.0, 21), &mut shown, false).unwrap();
        assert!(full.contains("monthly budget used up ($205 of $200"));
    }

    #[test]
    fn a_projection_over_the_budget_is_said_once_after_three_days() {
        let mut shown = Shown::new();
        assert_eq!(budget_message(&month(60.0, 2), &mut shown, false), None);
        let said = budget_message(&month(60.0, 6), &mut shown, false).unwrap();
        assert!(said.contains("on course for $300 by month end"));
        assert_eq!(budget_message(&month(61.0, 6), &mut shown, false), None);
    }

    #[test]
    fn a_new_month_shows_the_budget_levels_again() {
        let mut shown = Shown::new();
        assert!(budget_message(&month(170.0, 20), &mut shown, false).is_some());
        let mut next = month(170.0, 20);
        next.start += 31 * 86_400;
        assert!(budget_message(&next, &mut shown, false).is_some());
    }

    fn limits(
        w: WindowStatus,
        now: u64,
        forecast: Option<Forecast>,
        mapped_weeks: f64,
    ) -> LimitStatus {
        LimitStatus {
            now,
            data: true,
            unpriced: 0,
            windows: vec![w],
            burn: Burn {
                usd_per_hour_15: 0.0,
                usd_per_hour_60: 0.0,
            },
            forecast,
            surge: None,
            five_hour: FiveHourDay {
                weekday: "Wed",
                expected_windows: None,
                started_today: 0,
                typical_peak: None,
                peak_source: None,
            },
            basis: Basis {
                hours: 0,
                weeks: mapped_weeks,
                mapped_weeks,
                pattern: Pattern::NoHistory,
            },
        }
    }

    fn five_hour(used: f64, elapsed: u64) -> Option<String> {
        let full = Some(Full::At { t: elapsed + HOUR });
        let w = window(Window::FiveHour, used, 5 * HOUR, full);
        let l = limits(w.clone(), elapsed, None, 0.0);
        limit_message(&w, &l, &DEFAULT_FIVE_HOUR_THRESHOLDS, &mut Shown::new())
    }

    #[test]
    fn a_threshold_is_said_once_per_window_and_a_higher_one_again() {
        let said = |used: f64, shown: &mut Shown| {
            let w = window(Window::FiveHour, used, 5 * HOUR, None);
            let l = limits(w.clone(), HOUR, None, 0.0);
            limit_message(&w, &l, &DEFAULT_FIVE_HOUR_THRESHOLDS, shown)
        };
        let mut shown = Shown::new();
        assert_eq!(said(89.0, &mut shown), None);
        let line = said(91.0, &mut shown).expect("a threshold line");
        assert!(line.starts_with("census: 5h limit 91%, reset "), "{line}");
        assert_eq!(said(91.5, &mut shown), None);
        let line = said(97.0, &mut shown).expect("a line for the higher threshold");
        assert!(line.starts_with("census: 5h limit 97%, reset "), "{line}");
        assert_eq!(said(97.5, &mut shown), None);
    }

    #[test]
    fn a_threshold_line_carries_the_full_time_once_the_window_is_thirty_minutes_old() {
        assert!(five_hour(91.0, 20 * 60).is_some_and(|s| !s.contains("full around")));
        let said = five_hour(91.0, 40 * 60);
        assert!(said.is_some_and(|s| s.starts_with("census: 5h limit 91%, full around ")));
    }

    #[test]
    fn a_threshold_line_says_to_finish_the_step_and_ask_the_user() {
        assert!(five_hour(91.0, HOUR).is_some_and(|s| s.ends_with(LIMIT_ADVICE)));
    }

    fn weekly(used: f64, thresholds: &[u32]) -> Option<String> {
        let w = window(Window::SevenDay, used, 7 * 24 * HOUR, None);
        let l = limits(w.clone(), HOUR, None, 0.0);
        limit_message(&w, &l, thresholds, &mut Shown::new())
    }

    #[test]
    fn a_weekly_line_is_a_heads_up_below_ninety_five_and_advises_stopping_from_there() {
        let heads_up = weekly(90.0, &DEFAULT_WEEKLY_THRESHOLDS).expect("a line");
        assert!(
            heads_up.starts_with("census: 7d limit 90%, reset "),
            "{heads_up}"
        );
        assert!(!heads_up.contains(LIMIT_ADVICE), "{heads_up}");
        assert!(
            weekly(95.0, &DEFAULT_WEEKLY_THRESHOLDS).is_some_and(|s| s.ends_with(LIMIT_ADVICE))
        );
    }

    #[test]
    fn the_last_threshold_of_a_custom_weekly_list_advises_stopping() {
        assert!(weekly(70.0, &[70, 80]).is_some_and(|s| !s.contains(LIMIT_ADVICE)));
        assert!(weekly(80.0, &[70, 80]).is_some_and(|s| s.ends_with(LIMIT_ADVICE)));
    }

    #[test]
    fn a_weekly_runs_out_forecast_rides_on_a_threshold_line_with_two_weeks_of_basis() {
        let runs = Forecast::RunsOut { t: 3 * 24 * HOUR };
        let said = |used: f64, weeks: f64| {
            let w = window(Window::SevenDay, used, 7 * 24 * HOUR, None);
            let l = limits(w.clone(), HOUR, Some(runs), weeks);
            limit_message(&w, &l, &DEFAULT_WEEKLY_THRESHOLDS, &mut Shown::new())
        };
        assert_eq!(said(84.0, 2.0), None);
        assert!(said(91.0, 1.9).is_some_and(|s| !s.contains("runs out")));
        assert!(said(91.0, 2.0).is_some_and(|s| s.contains("runs out around ")));
    }
}
