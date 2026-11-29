//! Settings in the local dashboard.
use super::*;
pub(super) fn save_ui_config() -> Value {
    promise(async move {
        wait(api(
            v("/api/config"),
            record([(
                "ui",
                record([("language", control("languageSelect").prop("value"))]),
            )]),
            NONE,
        ))
        .await?;
        Ok(NONE)
    })
}

pub(super) fn save_twitch_app_config() -> Value {
    promise(async move {
        let previous_mode = read!(snapshot)
            .prop("config")
            .prop("deployment")
            .prop("mode")
            .or_value(|| v("local"));
        let next_mode = control("deploymentMode").prop("value");
        wait(api(
            v("/api/config"),
            record([
                (
                    "deployment",
                    record([
                        ("mode", next_mode.clone()),
                        (
                            "publicBaseUrl",
                            control("publicBaseUrl").prop("value").invoke("trim", &[]),
                        ),
                    ]),
                ),
                (
                    "twitch",
                    record([
                        (
                            "clientId",
                            control("clientId").prop("value").invoke("trim", &[]),
                        ),
                        (
                            "clientSecret",
                            control("clientSecret")
                                .prop("value")
                                .invoke("trim", &[])
                                .or_value(|| v("********")),
                        ),
                        ("channelMode", control("twitchChannelMode").prop("value")),
                        (
                            "targetChannelLogin",
                            control("targetChannelLogin")
                                .prop("value")
                                .invoke("trim", &[]),
                        ),
                    ]),
                ),
            ]),
            NONE,
        ))
        .await?;
        if previous_mode != next_mode {
            builtin("alert").call(&[t(v("deploymentRestartRequired"))]);
        }
        Ok(NONE)
    })
}

pub(super) fn save_dota_config() -> Value {
    promise(async move {
        wait(api(
            v("/api/config"),
            record([(
                "dota",
                record([(
                    "installPath",
                    control("dotaPath").prop("value").invoke("trim", &[]),
                )]),
            )]),
            NONE,
        ))
        .await?;
        Ok(NONE)
    })
}

pub(super) fn bind_settings() {
    control("logoutTwitch").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || api(v("/api/twitch/logout"), NONE, NONE).alert_on_error())
        }],
    );
    control("resolveTwitchChannel").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                api(
                    v("/api/twitch/resolve-channel"),
                    record([(
                        "login",
                        control("targetChannelLogin")
                            .prop("value")
                            .invoke("trim", &[]),
                    )]),
                    NONE,
                )
                .invoke(
                    "then",
                    &[{
                        callback1(move |result| {
                            control("targetChannelLogin")
                                .put("value", result.prop("user").prop("login"));
                            builtin("alert").call(&[v(format!(
                                "{} {} ({})",
                                web::text(t(v("channelFound"))),
                                web::text(result.prop("user").prop("displayName")),
                                web::text(result.prop("user").prop("id"))
                            ))]);
                            NONE
                        })
                    }],
                )
                .alert_on_error()
            })
        }],
    );
    for profile in web::items(&prediction_profiles()) {
        {
            let ctx = prediction_editor(profile.clone());
            ctx.prop("form").invoke(
                "addEventListener",
                &[v("submit"), {
                    let profile = profile.clone();
                    callback1(move |event| {
                        let profile = profile.clone();
                        promise(async move {
                            event.invoke("preventDefault", &[]);
                            wait(save_prediction_config(profile.clone()).alert_on_error()).await?;
                            Ok(NONE)
                        })
                    })
                }],
            );
            ctx.prop("typeForm").invoke(
                "addEventListener",
                &[v("submit"), {
                    let profile = profile.clone();
                    callback1(move |event| {
                        let profile = profile.clone();
                        promise(async move {
                            event.invoke("preventDefault", &[]);
                            wait(save_prediction_config(profile.clone()).alert_on_error()).await?;
                            Ok(NONE)
                        })
                    })
                }],
            );
            ctx.prop("customForm").invoke(
                "addEventListener",
                &[v("submit"), {
                    let ctx = ctx.clone();
                    let profile = profile.clone();
                    callback1(move |event| {
                        let ctx = ctx.clone();
                        let profile = profile.clone();
                        promise(async move {
                            event.invoke("preventDefault", &[]);
                            if let Err(error) = (async {
                                let template = custom_template_from_builder(profile.clone());
                                let config = prediction_config_from_form(profile.clone());
                                config.put("customTemplates", {
                                    let mut entries = Vec::new();
                                    entries.extend(web::items(&config.prop("customTemplates")));
                                    entries.push(template.clone());
                                    list(&entries)
                                });
                                config.put("selectedType", template.prop("id"));
                                config.put("selectionMode", v("selected"));
                                wait(api(
                                    v("/api/config"),
                                    object().with(ctx.prop("configKey"), config.clone()),
                                    NONE,
                                ))
                                .await?;
                                reset_custom_builder(profile.clone());
                                builtin("alert").call(&[t(v("customTemplateSaved"))]);
                                Ok(NONE)
                            })
                            .await
                                as Result<Value, Value>
                            {
                                builtin("alert").call(std::slice::from_ref(&error));
                            }
                            Ok(NONE)
                        })
                    })
                }],
            );
        }
    }
}
