//! Action events in the local dashboard.
use super::*;
pub(super) fn bind_action_events() {
    control("createPrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                promise(async move {
                    if let Err(error) = (async {
                        wait(save_prediction_config(v("own"))).await?;
                        wait(api(v("/api/twitch/predictions"), object(), NONE)).await?;
                        Ok(NONE)
                    })
                    .await as Result<Value, Value>
                    {
                        builtin("alert").call(std::slice::from_ref(&error));
                    }
                    Ok(NONE)
                })
            })
        }],
    );
    control("spectatorCreatePrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                promise(async move {
                    if let Err(error) = (async {
                        wait(save_prediction_config(v("spectator"))).await?;
                        wait(api(
                            v("/api/twitch/predictions"),
                            record([("profile", v("spectator"))]),
                            NONE,
                        ))
                        .await?;
                        Ok(NONE)
                    })
                    .await as Result<Value, Value>
                    {
                        builtin("alert").call(std::slice::from_ref(&error));
                    }
                    Ok(NONE)
                })
            })
        }],
    );
    control("lockPrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                with_prediction({
                    callback1(move |p| {
                        api(
                            v(format!(
                                "/api/twitch/predictions/{}/lock",
                                web::text(p.prop("id"))
                            )),
                            NONE,
                            NONE,
                        )
                        .alert_on_error()
                    })
                })
            })
        }],
    );
    control("cancelPrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                with_prediction({
                    callback1(move |p| {
                        api(
                            v(format!(
                                "/api/twitch/predictions/{}/cancel",
                                web::text(p.prop("id"))
                            )),
                            NONE,
                            NONE,
                        )
                        .alert_on_error()
                    })
                })
            })
        }],
    );
    control("resolveWin").invoke(
        "addEventListener",
        &[v("click"), { callback0(move || resolve_kind(v("win"))) }],
    );
    control("resolveLose").invoke(
        "addEventListener",
        &[v("click"), { callback0(move || resolve_kind(v("lose"))) }],
    );
    control("spectatorLockPrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                with_prediction({
                    callback1(move |p| {
                        api(
                            v(format!(
                                "/api/twitch/predictions/{}/lock",
                                web::text(p.prop("id"))
                            )),
                            NONE,
                            NONE,
                        )
                        .alert_on_error()
                    })
                })
            })
        }],
    );
    control("spectatorCancelPrediction").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                with_prediction({
                    callback1(move |p| {
                        api(
                            v(format!(
                                "/api/twitch/predictions/{}/cancel",
                                web::text(p.prop("id"))
                            )),
                            NONE,
                            NONE,
                        )
                        .alert_on_error()
                    })
                })
            })
        }],
    );
    control("spectatorResolveWin").invoke(
        "addEventListener",
        &[v("click"), { callback0(move || resolve_kind(v("win"))) }],
    );
    control("spectatorResolveLose").invoke(
        "addEventListener",
        &[v("click"), { callback0(move || resolve_kind(v("lose"))) }],
    );
    control("detectDota").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || detect_dota().alert_on_error())
        }],
    );
    control("installGsi").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                api(
                    v("/api/install-gsi"),
                    record([(
                        "dotaPath",
                        control("dotaPath").prop("value").invoke("trim", &[]),
                    )]),
                    NONE,
                )
                .invoke(
                    "then",
                    &[{
                        callback1(move |result| {
                            control("dotaPath").put(
                                "value",
                                result
                                    .prop("dotaPath")
                                    .or_value(|| control("dotaPath").prop("value")),
                            );
                            builtin("alert").call(&[v(format!(
                                "{}\n{}\n\n{}",
                                web::text(t(v("gsiInstalled"))),
                                web::text(result.prop("cfgPath")),
                                web::text(t(v("restartDota")))
                            ))]);
                            NONE
                        })
                    }],
                )
                .alert_on_error()
            })
        }],
    );
    control("autoInstallUpdates").invoke(
        "addEventListener",
        &[v("change"), callback0(save_update_settings)],
    );
    control("checkUpdates").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || check_updates(v(true)).alert_on_error())
        }],
    );
    control("installUpdate").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || install_update().alert_on_error())
        }],
    );
    control("appVersion").invoke(
        "addEventListener",
        &[v("click"), {
            callback1(move |event| {
                if (event
                    .prop("target")
                    .invoke("closest", &[v("[data-install-update-inline]")]))
                .is_truthy()
                {
                    install_update().alert_on_error();
                }
                NONE
            })
        }],
    );
    control("updateStatus").invoke(
        "addEventListener",
        &[v("click"), {
            callback1(move |event| {
                if (event
                    .prop("target")
                    .invoke("closest", &[v("[data-install-update-inline]")]))
                .is_truthy()
                {
                    install_update().alert_on_error();
                }
                NONE
            })
        }],
    );
    control("backupAll").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || bindings::backup_checks(v(true)))
        }],
    );
    control("backupSections").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || bindings::backup_checks(v(false)))
        }],
    );
    control("exportBackup").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || bindings::export_backup().alert_on_error())
        }],
    );
    control("importBackupFile").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || bindings::import_backup().alert_on_error())
        }],
    );
    control("draftScreenshotAsset").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                bindings::upload_asset(
                    v("draft-screenshot.png"),
                    control("draftScreenshotAsset").prop("files").prop(v(0)),
                )
                .alert_on_error()
            })
        }],
    );
    control("queueScreenshotAsset").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                bindings::upload_asset(
                    v("queue-screenshot.png"),
                    control("queueScreenshotAsset").prop("files").prop(v(0)),
                )
                .alert_on_error()
            })
        }],
    );
}
