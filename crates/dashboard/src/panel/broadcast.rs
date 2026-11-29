//! Broadcast delay settings and the local highlight timeline.
use super::*;

const SWITCHES: [(&str, &str); 3] = [
    ("spoilerFree", "spoilerFree"),
    ("autoHighlights", "highlights"),
    ("twitchMarkers", "twitchMarkers"),
];
pub(super) fn bind() {
    for (id, key) in SWITCHES.into_iter().chain([
        ("broadcastDelay", "delaySeconds"),
        ("markerDelay", "markerDelaySeconds"),
    ]) {
        control(id).invoke(
            "addEventListener",
            &[
                v("change"),
                callback0(move || {
                    let input = control(id);
                    let setting = if input.prop("type") == v("number") {
                        if !input.invoke("reportValidity", &[]).is_truthy()
                            || input.prop("value").as_string().is_none_or(|s| s.is_empty())
                        {
                            return NONE;
                        }
                        input.prop("valueAsNumber")
                    } else {
                        input.prop("checked")
                    };
                    api(
                        v("/api/config"),
                        record([("broadcast", record([(key, setting)]))]),
                        NONE,
                    )
                    .alert_on_error()
                }),
            ],
        );
    }
}
fn stamp(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
pub(super) fn render(config: &Value, state: &Value) {
    let lang = read!(current_lang);
    let list = control("highlightsList");
    if list.prop("dataset").prop("lang") != lang {
        builtin("document")
            .invoke("querySelectorAll", &[v("[data-broadcast-label]")])
            .each(|el, _| {
                el.put("textContent", t(el.prop("dataset").prop("broadcastLabel")));
                NONE
            });
        list.prop("dataset").put("lang", lang.clone());
    }
    for (id, key) in SWITCHES {
        control(id).put("checked", v(config.prop(key) == v(true)));
    }
    set_input_value(
        control("broadcastDelay"),
        config.prop("delaySeconds").coalesce(|| v(120)),
    );
    control("broadcastDelayWrap").put("hidden", v(!config.prop("spoilerFree").is_truthy()));
    control("twitchMarkers").put("disabled", v(!config.prop("highlights").is_truthy()));
    set_input_value(
        control("markerDelay"),
        config.prop("markerDelaySeconds").coalesce(|| v(0)),
    );
    let markers = config.prop("highlights").is_truthy() && config.prop("twitchMarkers").is_truthy();
    for id in ["markerHelp", "markerDelayWrap"] {
        control(id).put("hidden", v(!markers));
    }
    let due = state
        .prop("activePredictionMeta")
        .prop("publication")
        .prop("dueAt");
    let pending = control("pendingTwitchResult");
    pending.put("hidden", v(!due.is_truthy()));
    if due.is_truthy() {
        let time =
            construct("Date", &[due]).invoke("toLocaleTimeString", std::slice::from_ref(&lang));
        pending.put(
            "textContent",
            v(format!(
                "{} · {}",
                web::text(t(v("delayedResult"))),
                web::text(time)
            )),
        );
    }
    let rows = state.prop("highlights").coalesce(|| web::list(&[]));
    let signature = v(format!(
        "{}{}",
        web::text(lang.clone()),
        web::text(builtin("JSON").invoke("stringify", std::slice::from_ref(&rows)))
    ));
    if list.prop("dataset").prop("items") == signature {
        return;
    }
    list.prop("dataset").put("items", signature);
    list.invoke("replaceChildren", &[]);
    let rows = web::items(&rows);
    control("highlightsEmpty").put("hidden", v(!rows.is_empty()));
    for row in rows {
        let clock = |field| row.prop(field).as_f64().unwrap_or(0.) as u64;
        let title = if row.prop("kind") == v("kills") {
            format!("{} ×{}", web::text(t(v("momentKills"))), clock("kills"))
        } else {
            web::text(t(v("momentRoshan")))
        };
        let status = match row.prop("delivery").as_string().as_deref() {
            Some("sent") => format!("Twitch VOD {}", stamp(clock("vodSeconds"))),
            Some("pending") => web::text(t(v("momentPending"))),
            Some("unconfirmed") => web::text(t(v("momentUnknown"))),
            _ => web::text(t(v("momentLocal"))),
        };
        let at = construct("Date", &[row.prop("at")])
            .invoke("toLocaleString", std::slice::from_ref(&lang));
        let li = builtin("document").invoke("createElement", &[v("li")]);
        li.put(
            "textContent",
            v(format!(
                "{title} · {} · {} {} · {} · {status}",
                stamp(clock("clock")),
                web::text(t(v("momentMatch"))),
                web::text(row.prop("matchId")),
                web::text(at)
            )),
        );
        list.invoke("append", &[li]);
    }
}
