//! Ocr in the local dashboard.
use super::*;
pub(super) fn update_menu_mmr_ocr_ui(
    match_intel: Value,
    ocr_state: Value,
    support: Value,
) -> Value {
    let is_supported = v(support.prop("supported") != v(false));
    if (control("streamerOcrControls")).is_truthy() {
        control("streamerOcrControls").put("hidden", v(!(is_supported.is_truthy())));
    }
    let manual_picker = v(support.prop("picker") == v("manual"));
    if (control("pickMenuMmrOcrRegion")).is_truthy() {
        control("pickMenuMmrOcrRegion").put("hidden", manual_picker.clone());
    }
    if (control("menuMmrOcrManualRegion")).is_truthy() {
        control("menuMmrOcrManualRegion").put(
            "hidden",
            v(!(is_supported.is_truthy())).or_value(|| v(!(manual_picker.is_truthy()))),
        );
    }
    if !((control("menuMmrOcrRegionStatus")).is_truthy()) {
        return NONE;
    }
    let region = match_intel.prop("menuMmrOcrRegion");
    let mut status = t(v("menuMmrOcrRegionUnset"));
    if (region.is_truthy()
        && (builtin("Number").invoke("isFinite", &[v(region.prop("width").unchecked_into_f64())]))
            .is_truthy())
        && (builtin("Number").invoke("isFinite", &[v(region.prop("height").unchecked_into_f64())]))
            .is_truthy()
    {
        status = t(v("menuMmrOcrRegionSet"))
            .invoke(
                "replace",
                &[v("{width}"), v(web::text(region.prop("width")))],
            )
            .invoke(
                "replace",
                &[v("{height}"), v(web::text(region.prop("height")))],
            )
            .invoke("replace", &[v("{x}"), v(web::text(region.prop("x")))])
            .invoke("replace", &[v("{y}"), v(web::text(region.prop("y")))]);
        if (control("menuMmrOcrRegionX")).is_truthy() {
            set_input_value(control("menuMmrOcrRegionX"), region.prop("x"));
        }
        if (control("menuMmrOcrRegionY")).is_truthy() {
            set_input_value(control("menuMmrOcrRegionY"), region.prop("y"));
        }
        if (control("menuMmrOcrRegionWidth")).is_truthy() {
            set_input_value(control("menuMmrOcrRegionWidth"), region.prop("width"));
        }
        if (control("menuMmrOcrRegionHeight")).is_truthy() {
            set_input_value(control("menuMmrOcrRegionHeight"), region.prop("height"));
        }
    }
    if manual_picker.is_truthy() && is_supported.is_truthy() {
        status = status.clone() + v(format!(" · {}", web::text(t(v("menuMmrOcrManualHint")))));
    }
    if (ocr_state.prop("lastMmr")).is_truthy() {
        status = status.clone()
            + v(format!(
                " · {}",
                web::text(t(v("menuMmrOcrLastRun")).invoke(
                    "replace",
                    &[v("{mmr}"), v(web::text(ocr_state.prop("lastMmr")))]
                ))
            ));
    }
    if (ocr_state.prop("lastError")).is_truthy() {
        status = status.clone() + v(format!(" · {}", web::text(ocr_state.prop("lastError"))));
    }
    if !(is_supported.is_truthy()) && (support.prop("reason")).is_truthy() {
        status = support.prop("reason");
    }
    control("menuMmrOcrRegionStatus").put("textContent", status.clone());
    NONE
}

pub(super) fn save_menu_mmr_ocr_region() -> Value {
    promise(async move {
        let region = record([
            (
                "x",
                v(control("menuMmrOcrRegionX")
                    .prop("value")
                    .unchecked_into_f64()),
            ),
            (
                "y",
                v(control("menuMmrOcrRegionY")
                    .prop("value")
                    .unchecked_into_f64()),
            ),
            (
                "width",
                v(control("menuMmrOcrRegionWidth")
                    .prop("value")
                    .unchecked_into_f64()),
            ),
            (
                "height",
                v(control("menuMmrOcrRegionHeight")
                    .prop("value")
                    .unchecked_into_f64()),
            ),
        ]);
        if let Err(error) = (async {
            wait(api(v("/api/menu-mmr-ocr/set-region"), region.clone(), NONE)).await?;
            let next = wait(
                builtin("fetch")
                    .call(&[v("/api/state")])
                    .invoke("then", &[{ callback1(move |res| res.invoke("json", &[])) }]),
            )
            .await?;
            write!(snapshot, next.clone());
            render(read!(snapshot));
            builtin("alert").call(&[t(v("menuMmrOcrRegionSaved"))]);
            Ok(NONE)
        })
        .await as Result<Value, Value>
        {
            builtin("alert").call(&[error
                .prop("message")
                .or_value(|| t(v("menuMmrOcrPickFailed")))]);
        }
        Ok(NONE)
    })
}

pub(super) fn clear_menu_mmr_ocr_region() -> Value {
    promise(async move {
        if let Err(error) = (async {
            wait(api(v("/api/menu-mmr-ocr/clear-region"), NONE, NONE)).await?;
            let next = wait(
                builtin("fetch")
                    .call(&[v("/api/state")])
                    .invoke("then", &[{ callback1(move |res| res.invoke("json", &[])) }]),
            )
            .await?;
            write!(snapshot, next.clone());
            render(read!(snapshot));
            builtin("alert").call(&[t(v("menuMmrOcrRegionCleared"))]);
            Ok(NONE)
        })
        .await as Result<Value, Value>
        {
            builtin("alert").call(&[error
                .prop("message")
                .or_value(|| t(v("menuMmrOcrPickFailed")))]);
        }
        Ok(NONE)
    })
}

pub(super) fn pick_menu_mmr_ocr_region() -> Value {
    promise(async move {
        if !((control("pickMenuMmrOcrRegion")).is_truthy()) {
            return Ok(NONE);
        }
        let button = control("pickMenuMmrOcrRegion");
        let previous_text = button.prop("textContent");
        button.put("disabled", v(true));
        button.put("textContent", v("..."));
        if let Err(error) = (async {
            builtin("alert").call(&[t(v("menuMmrOcrPickHint"))]);
            let response = wait(api(v("/api/menu-mmr-ocr/pick-region"), NONE, NONE)).await?;
            if (response.prop("cancelled")).is_truthy() {
                return Ok(NONE);
            }
            if (response.prop("region")).is_truthy() {
                let next = wait(
                    builtin("fetch")
                        .call(&[v("/api/state")])
                        .invoke("then", &[{ callback1(move |res| res.invoke("json", &[])) }]),
                )
                .await?;
                write!(snapshot, next.clone());
                render(read!(snapshot));
            }
            Ok(NONE)
        })
        .await as Result<Value, Value>
        {
            builtin("alert").call(&[error
                .prop("message")
                .or_value(|| t(v("menuMmrOcrPickFailed")))]);
        }
        {
            button.put("disabled", v(false));
            button.put(
                "textContent",
                previous_text
                    .clone()
                    .or_value(|| t(v("pickMenuMmrOcrRegion"))),
            );
        }
        Ok(NONE)
    })
}
