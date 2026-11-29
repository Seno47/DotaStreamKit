//! Styling and progress for the configurable streamer MMR goal.
use super::streamer::{View, Widget};
use super::{Reference, Result, Value, number, visible};

use dota_browser_ui::goal::{formatted_mmr, label, percent, style};
pub(super) fn render(w: &mut Widget, view: &View<'_>, reference: Reference) -> Result<()> {
    let s = view.settings;
    let goal = &view.stats["mmrGoal"];
    let phase_key = if view.live {
        "showStreamerMmrGoalInGame"
    } else if view.draft {
        "showStreamerMmrGoalDuringDraft"
    } else {
        "showStreamerMmrGoalInMenu"
    };
    if !view.available
        || s["showStreamerMmrGoal"] != true
        || goal.is_null()
        || s[phase_key] == false
    {
        return visible(&w.root, false);
    }
    w.prepare()?;
    let (width, height) = style(&w.root, s)?;
    let progress = number(goal.get("progress"), 0.0).clamp(0.0, 100.0);
    let enabled = |part: &str| s[format!("showStreamerMmrGoal{part}")] != false;
    let metric = |key: &str| number(goal.get(key), 0.0).max(0.0).trunc();
    let remaining = metric("remainingMmr");
    let wins = metric("wins");
    let losses = metric("losses");
    w.line(
        "Percent",
        &format!("{}%", percent(progress)),
        enabled("Progress"),
    )?;
    w.part("Progress")?.set_hidden(!enabled("Progress"));
    w.part("Fill")?
        .style()
        .set_property("width", &format!("{progress}%"))?;
    for (part, key, show) in [
        ("Current", "currentMmr", enabled("Current")),
        ("Start", "startMmr", s["showStreamerMmrGoalStart"] == true),
        ("Target", "targetMmr", enabled("Target")),
    ] {
        w.line(part, &label(s, part, &formatted_mmr(metric(key))), show)?;
    }
    w.root.set_attribute(
        "data-background-hidden",
        if enabled("Background") {
            "false"
        } else {
            "true"
        },
    )?;
    let delta = if remaining > 0.0 {
        label(s, "Delta", &formatted_mmr(remaining))
    } else {
        "DONE".to_owned()
    };
    w.line("Delta", &delta, enabled("Delta"))?;
    w.line(
        "Record",
        &format!("W {wins} - L {losses}"),
        enabled("Record"),
    )?;
    let rate = if wins + losses > 0.0 && goal.get("winRate") != Some(&Value::Null) {
        format!("{}% WR", percent(number(goal.get("winRate"), 0.0)))
    } else {
        "- WR".into()
    };
    w.line("WinRate", &rate, enabled("WinRate"))?;
    let eta = if remaining > 0.0 {
        format!("{}W", number(goal.get("requiredWins"), 0.0).max(0.0))
    } else {
        "DONE".into()
    };
    w.line("Eta", &eta, enabled("Eta"))?;
    w.part("Meta")?.set_hidden(
        !enabled("Current")
            && s["showStreamerMmrGoalStart"] != true
            && !enabled("Target")
            && !enabled("Delta"),
    );
    w.part("Kpis")?
        .set_hidden(!enabled("Record") && !enabled("WinRate") && !enabled("Eta"));
    w.root
        .class_list()
        .toggle_with_force("complete", remaining <= 0.0)?;
    let (x, y, key) = if view.live {
        (
            if view.right { 385.0 } else { 1110.0 },
            176.0,
            "streamerMmrGoalGame",
        )
    } else {
        (
            if view.right { 1060.0 } else { 390.0 },
            132.0,
            "streamerMmrGoalMenu",
        )
    };
    let positions = &s["overlayPositions"];
    let offset = positions
        .get(key)
        .filter(|v| !v.is_null())
        .unwrap_or(&positions["streamerMmrGoal"]);
    view.place(
        &w.root,
        reference,
        super::Rect::top(x, y, width, height),
        offset,
    )?;
    visible(&w.root, true)
}
