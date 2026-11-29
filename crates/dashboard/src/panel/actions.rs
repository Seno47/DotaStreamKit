//! Actions in the local dashboard.
use super::*;
pub(super) fn detect_dota() -> Value {
    promise(async move {
        let result = wait(api(v("/api/dota/detect"), NULL, v("GET"))).await?;
        control("dotaPath").put("value", result.prop("dotaPath").or_value(|| v("")));
        builtin("alert").call(&[v(format!(
            "{}\n{}",
            web::text(t(v("dotaFound"))),
            web::text(result.prop("dotaPath"))
        ))]);
        Ok(NONE)
    })
}

/// The Linux and macOS archives are installed by extracting a published release.
pub(super) fn uses_release_download() -> bool {
    matches!(
        read!(snapshot).prop("platform").as_string().as_deref(),
        Some("linux" | "darwin")
    )
}

pub(super) fn save_update_settings() -> Value {
    promise(async move {
        wait(api(
            v("/api/config"),
            record([(
                "updates",
                record([
                    ("autoCheck", v(true)),
                    ("autoInstall", control("autoInstallUpdates").prop("checked")),
                ]),
            )]),
            NONE,
        ))
        .await?;
        Ok(NONE)
    })
}

pub(super) fn check_updates(manual: Value) -> Value {
    promise(async move {
        let manual = manual.default_arg(|| v(false));
        control("updateStatus")
            .prop("dataset")
            .put("custom", v("true"));
        control("updateStatus").put("textContent", t(v("updateChecking")));
        let status = wait(api(v("/api/updates/check"), NULL, v("GET"))).await?;
        write!(latest_update_status, status.clone());
        control("installUpdate").put(
            "disabled",
            v(!((status.prop("updateAvailable")).is_truthy())),
        );
        render_update_status_text(status.clone());
        if ((status.prop("updateAvailable")).is_truthy()
            && (control("autoInstallUpdates").prop("checked")).is_truthy())
            && !uses_release_download()
            && !(manual.is_truthy())
        {
            wait(install_update()).await?;
        }
        Ok(status.clone())
    })
}

pub(super) fn install_update() -> Value {
    promise(async move {
        if !((read!(latest_update_status)).is_truthy()) {
            wait(check_updates(v(true))).await?;
        }
        if !((read!(latest_update_status).prop("updateAvailable")).is_truthy()) {
            return Ok(NONE);
        }
        if uses_release_download() {
            builtin("window").prop("location").invoke(
                "assign",
                &[v("https://github.com/Seno47/DotaStreamKit/releases/latest")],
            );
            return Ok(NONE);
        }
        let result = wait(api(
            v("/api/updates/install"),
            record([("release", read!(latest_update_status))]),
            NONE,
        ))
        .await?;
        control("updateStatus").put(
            "textContent",
            result.prop("message").or_value(|| t(v("updateStarted"))),
        );
        control("installUpdate").put("disabled", v(true));
        builtin("document")
            .invoke("querySelectorAll", &[v("[data-install-update-inline]")])
            .each(|button, _| {
                button.put("disabled", v(true));
                NONE
            });
        Ok(NONE)
    })
}

pub(super) fn with_prediction(fn_: Value) -> Value {
    let prediction = read!(snapshot).prop("state").prop("activePrediction");
    if !(prediction.is_truthy()) {
        return builtin("alert").call(&[t(v("noActivePredictionAlert"))]);
    }
    fn_.call(std::slice::from_ref(&prediction))
}

pub(super) fn resolve_kind(kind: Value) -> Value {
    with_prediction({
        let kind = kind.clone();
        callback1(move |prediction| {
            let wanted = if kind == v("win") {
                v("yes")
            } else {
                if kind == v("lose") {
                    v("no")
                } else {
                    kind.clone()
                }
            };
            let outcome = prediction.prop("outcomes").find_item(|item, _| {
                v(item.prop("kind") == wanted).or_value(|| v(item.prop("kind") == kind))
            });
            if !(outcome.is_truthy()) {
                return builtin("alert").call(&[t(v("noOutcomeAlert"))]);
            }
            api(
                v(format!(
                    "/api/twitch/predictions/{}/resolve",
                    web::text(prediction.prop("id"))
                )),
                record([("winningOutcomeId", outcome.prop("id"))]),
                NONE,
            )
            .alert_on_error()
        })
    })
}
