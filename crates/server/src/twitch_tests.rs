//! End-to-end OAuth and prediction tests use a loopback Helix fixture and disposable credentials.
use super::*;
use axum::{
    Form,
    extract::{Query, State},
    routing::patch,
};
use reqwest::{Client, Method};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
};
#[derive(Clone, Default)]
struct Fixture {
    item: Arc<Mutex<Value>>,
    creates: Arc<AtomicUsize>,
    renewals: Arc<AtomicUsize>,
    markers: Arc<AtomicUsize>,
    messages: Arc<AtomicUsize>,
}
async fn exchange(State(f): State<Fixture>, Form(p): Form<HashMap<String, String>>) -> Json<Value> {
    assert_eq!(p["client_id"], "fixture-client");
    assert_eq!(p["client_secret"], "test-private");
    if p["grant_type"] == "refresh_token" {
        assert_eq!(p["refresh_token"], "mock-refresh");
        f.renewals.fetch_add(1, Ordering::SeqCst);
    } else {
        assert_eq!(p["code"], "fixture-code");
    }
    Json(
        json!({"access_token":"mock-access","refresh_token":"mock-refresh","expires_in":3600,"scope":["channel:manage:predictions","user:write:chat"]}),
    )
}
async fn list(State(f): State<Fixture>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    assert_eq!(q["broadcaster_id"], "42");
    let item = f.item.lock().await;
    Json(json!({"data":if item.is_null(){vec![]}else{vec![item.clone()]}}))
}
async fn create(State(f): State<Fixture>, Json(v): Json<Value>) -> Json<Value> {
    f.creates.fetch_add(1, Ordering::SeqCst);
    assert_eq!(v["broadcaster_id"], "42");
    let mut outcomes = v["outcomes"].clone();
    for (i, outcome) in outcomes.as_array_mut().unwrap().iter_mut().enumerate() {
        outcome["id"] = json!(format!("answer-{i}"));
        outcome["channel_points"] = json!(10);
    }
    let item = json!({"id":"predict-1","title":v["title"],"outcomes":outcomes,"prediction_window":v["prediction_window"],"status":"ACTIVE","created_at":now()});
    *f.item.lock().await = item.clone();
    Json(json!({"data":[item]}))
}
async fn finish(State(f): State<Fixture>, Json(q): Json<Value>) -> Json<Value> {
    assert_eq!(q["id"], "predict-1");
    assert_eq!(q["broadcaster_id"], "42");
    assert_eq!(
        q.get("winning_outcome_id").is_some(),
        q["status"] == "RESOLVED"
    );
    let mut item = f.item.lock().await;
    item["status"] = json!(q["status"]);
    if q["status"] == "RESOLVED" {
        assert_eq!(q["winning_outcome_id"], "answer-0");
    }
    Json(json!({"data":[item.clone()]}))
}
async fn server(routes: Router) -> (String, tokio::task::JoinHandle<()>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(l, routes).await.unwrap() });
    (base, task)
}
async fn check_broadcast_tools(app: &App, f: &Fixture) {
    app.change(|m| {
        m.config["broadcast"]=json!({"highlights":true,"twitchMarkers":true,"spoilerFree":true,"delaySeconds":120,"markerDelaySeconds":60});
        twitch_auth::hydrate(m);
        assert_eq!(m.state["twitch"]["missingScopes"],json!([twitch_auth::MARKER_SCOPE]));
        m.token["scopes"].as_array_mut().unwrap().push(json!(twitch_auth::MARKER_SCOPE));
        twitch_auth::hydrate(m);
        for (clock,kills) in [(100,5),(105,6),(112,7),(112,7),(125,8)] {
            m.ingest(&json!({"map":{"matchid":"101","clock_time":clock,"game_state":"GAME_IN_PROGRESS"},
                "player":{"activity":"playing","team_name":"radiant","kills":kills},"hero":{"id":14}}));
        }
        assert_eq!(m.state["highlights"].as_array().unwrap().len(),1);
        assert_eq!(m.state["highlights"][0]["kills"],3);
        assert_eq!(m.state["highlights"][0]["delivery"],"pending");
        let payload=json!({"broadcaster_id":"42","sender_id":"42","message":"fixture ping"});
        publications::queue_chat(m,payload,120)?;
        Ok(())
    }).await.unwrap();
    highlights::send_next(app).await.unwrap();
    assert_eq!(f.markers.load(Ordering::SeqCst), 0);
    app.model.lock().await.state["highlights"][0]["markerDue"] =
        json!(chrono::Utc::now().timestamp());
    highlights::send_next(app).await.unwrap();
    highlights::send_next(app).await.unwrap();
    assert_eq!(f.markers.load(Ordering::SeqCst), 1);
    assert_eq!(
        app.model.lock().await.state["highlights"][0]["vodSeconds"],
        1234
    );
    publications::deliver_chat(app).await.unwrap();
    assert_eq!(f.messages.load(Ordering::SeqCst), 1);
    app.change(|m| {
        m.state["delayedChat"][0]["dueAt"] = json!(chrono::Utc::now().timestamp_millis() - 1);
        m.config["broadcast"]["spoilerFree"] = json!(false);
        Ok(())
    })
    .await
    .unwrap();
    publications::deliver_chat(app).await.unwrap();
    publications::deliver_chat(app).await.unwrap();
    assert_eq!(f.messages.load(Ordering::SeqCst), 2);
}
#[tokio::test]
async fn sign_in_refresh_chat_prediction_and_logout() {
    let f = Fixture::default();
    let svc=Router::new().route("/oauth2/token",post(exchange))
        .route("/oauth2/validate",get(|headers:axum::http::HeaderMap|async move{
            assert_eq!(headers["authorization"],"OAuth mock-access");
            Json(json!({"client_id":"fixture-client","user_id":"42","login":"caster","expires_in":3600,"scopes":twitch_auth::SCOPES}))
        }))
        .route("/matches/125", get(|| async {Json(json!({"match_id":125,"start_time":1700000000,"duration":212,"radiant_win":true}))}))
        .route("/helix/predictions",get(list).post(create).merge(patch(finish)))
        .route("/helix/streams/markers",post(|State(f): State<Fixture>,Json(v):Json<Value>|async move{
            assert_eq!(v["user_id"],"42");
            assert!(v["description"].as_str().unwrap().contains("Multi-kill"));
            f.markers.fetch_add(1,Ordering::SeqCst);
            Json(json!({"data":[{"id":"marker-1","position_seconds":1234}]}))
        }))
        .route("/helix/chat/messages",post(|State(f): State<Fixture>,Json(v):Json<Value>|async move{
            f.messages.fetch_add(1,Ordering::SeqCst);
            assert_eq!(v,json!({"message":"fixture ping","sender_id":"42","broadcaster_id":"42"}));Json(json!({"data":[{"is_sent":true}]}))
        }))
        .route("/helix/streams",get(||async{Json(json!({"data":[{"type":"live","user_id":"42","id":"stream1","title":"Fixture","game_name":"Dota 2"}]}))}))
        .with_state(f.clone());
    let (fake, upstream) = server(svc).await;
    let dir = tempfile::tempdir().unwrap();
    let mut m = Model::load(dir.path(), 37273, false).unwrap();
    m.config["twitch"]["clientId"] = json!("fixture-client");
    m.config["twitch"]["clientSecret"] = json!("test-private");
    let (events, _) = watch::channel(Arc::from(m.snapshot().to_string()));
    let app = App {
        port: 37273,
        assets: Arc::new(Mutex::new(())),
        picker: Arc::new(Mutex::new(())),
        rank_work: Arc::new(tokio::sync::Notify::new()),
        prediction_work: Arc::new(tokio::sync::Notify::new()),
        public: dir.path().into(),
        model: Arc::new(Mutex::new(m)),
        events,
        updates: Arc::new(updates::Updates::new().unwrap()),
        auth: Arc::new(twitch_auth::Auth::new(
            twitch_http::Twitch::at(&format!("{fake}/oauth2"), &format!("{fake}/helix")).unwrap(),
        )),
    };
    let routes = Router::new()
        .route("/auth", get(twitch_auth::start))
        .route("/callback", get(twitch_auth::callback))
        .route("/chat", post(twitch_routes::chat))
        .route(
            "/predictions",
            get(twitch_routes::predictions).post(twitch_predictions::create),
        )
        .route("/predictions/{id}/{action}", post(twitch_predictions::end))
        .route("/logout", post(twitch_auth::logout))
        .with_state(app.clone());
    let (base, host) = server(routes).await;
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let call = |method: Method, path: &str| client.request(method, format!("{base}{path}"));
    assert_eq!(
        call(Method::GET, "/callback?state=missing&code=fixture-code")
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    let start = call(Method::GET, "/auth?force=1").send().await.unwrap();
    let link = Url::parse(start.headers()["location"].to_str().unwrap()).unwrap();
    let params: HashMap<_, _> = link.query_pairs().into_owned().collect();
    assert_eq!(params["force_verify"], "true");
    assert_eq!(params["scope"], twitch_auth::SCOPES.join(" "));
    let cb = format!("/callback?state={}&code=fixture-code", params["state"]);
    assert!(
        call(Method::GET, &cb)
            .send()
            .await
            .unwrap()
            .status()
            .is_redirection()
    );
    assert_eq!(call(Method::GET, &cb).send().await.unwrap().status(), 400);
    assert_eq!(
        app.model.lock().await.state["twitch"]["authenticated"],
        true
    );
    assert!(
        !app.model
            .lock()
            .await
            .snapshot()
            .to_string()
            .contains("mock-access")
    );
    app.model.lock().await.token["expiresAt"] = json!("2000-01-01T00:00:00Z");
    assert_eq!(
        call(Method::POST, "/chat")
            .json(&json!({"message":"fixture ping"}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(f.renewals.load(Ordering::SeqCst), 1);
    twitch_routes::refresh_stream(&app).await.unwrap();
    assert_eq!(app.model.lock().await.state["twitch"]["isLive"], true);
    check_broadcast_tools(&app, &f).await;
    let body = json!({"title":"Fixture?","winTitle":"Yes","loseTitle":"No"});
    let v = call(Method::POST, "/predictions")
        .json(&body)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(v["status"], "ACTIVE", "{v}");
    assert_eq!(v["outcomes"][0]["kind"], "yes");
    assert_eq!(
        call(Method::POST, "/predictions")
            .json(&body)
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    assert_eq!(f.creates.load(Ordering::SeqCst), 1);
    assert_eq!(
        call(Method::POST, "/logout")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    assert_eq!(
        call(Method::POST, "/predictions/predict-1/lock")
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        app.model.lock().await.state["activePrediction"]["status"],
        "LOCKED"
    );
    app.model.lock().await.config["broadcast"]["spoilerFree"] = json!(true);
    assert_eq!(
        call(Method::POST, "/predictions/predict-1/resolve")
            .json(&json!({"winningOutcomeId":"answer-0"}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(f.item.lock().await["status"], "LOCKED");
    assert_eq!(
        app.model.lock().await.state["activePredictionMeta"]["publication"]["manual"],
        true
    );
    app.change(|m| {
        m.state["activePredictionMeta"]["publication"]["dueAt"] = json!(0);
        m.config["broadcast"]["spoilerFree"] = json!(false);
        Ok(())
    })
    .await
    .unwrap();
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert!(app.model.lock().await.state["activePrediction"].is_null());
    let mut attempts = HashMap::new();
    app.change(|m|{
        let cfg=&mut m.config["predictions"];
        cfg["autoCreate"]=json!(true);cfg["forceStreamOnline"]=json!(true);cfg["autoResolve"]=json!(true);cfg["autoLockAtGameSeconds"]=json!(45);
        cfg["cancelUncontestedPrediction"]=json!(true);cfg["selectedType"]=json!("win_loss");cfg["selectionMode"]=json!("selected");
        m.state["gsi"]=json!({"connected":true,"gameState":"PRE_GAME","playerActivity":"playing","playerHeroPicked":true,"ownPickPhaseEnded":true,"playerTeam":"radiant","activeMatchId":"123","clockTime":0});
        Ok(())
    }).await.unwrap();
    prediction_worker::tick(&app, &mut attempts).await.unwrap();
    assert_eq!(f.creates.load(Ordering::SeqCst), 2);
    assert_eq!(
        app.model.lock().await.state["activePredictionMeta"]["creationMode"],
        "automatic"
    );
    app.change(|m| {
        m.state["gsi"]["clockTime"] = json!(50);
        Ok(())
    })
    .await
    .unwrap();
    prediction_worker::tick(&app, &mut attempts).await.unwrap();
    assert_eq!(
        app.model.lock().await.state["activePrediction"]["status"],
        "LOCKED"
    );
    app.change(|m| {
        m.config["broadcast"]["spoilerFree"]=json!(true);
        publications::queue_result(m,"answer-0",true)?;
        m.ingest(&json!({"map":{"game_state":"POST_GAME","win_team":"radiant","matchid":"123","clock_time":50,"match_outcome":65},
            "player":{"activity":"playing","team_name":"radiant"}}));
        assert!(m.state["activePredictionMeta"]["publication"].is_null());
        m.config["broadcast"]["spoilerFree"]=json!(false);
        Ok(())
    })
    .await
    .unwrap();
    prediction_worker::tick(&app, &mut attempts).await.unwrap();
    assert_eq!(
        f.item.lock().await["status"],
        "CANCELED",
        "a 50-second match must refund both sides"
    );
    assert!(app.model.lock().await.state["activePrediction"].is_null());
    // The next match's early milestone is remembered, but both sides can still be refunded.
    app.change(|m| {
        let cfg = &mut m.config["predictions"];
        cfg["selectedType"] = json!("streamer_kills");
        m.ingest(
            &json!({"map":{"game_state":"GAME_IN_PROGRESS","matchid":"124","clock_time":60},
            "player":{"activity":"playing","team_name":"radiant","kills":0},"hero":{"id":14}}),
        );
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        call(Method::POST, "/predictions")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    app.change(|m| {
        m.ingest(
            &json!({"map":{"game_state":"GAME_IN_PROGRESS","matchid":"124","clock_time":120},
            "player":{"activity":"playing","team_name":"radiant","kills":99},"hero":{"id":14}}),
        );
        Ok(())
    })
    .await
    .unwrap();
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert_eq!(
        app.model.lock().await.state["activePredictionMeta"]["latchedResult"],
        "yes"
    );
    assert_eq!(f.item.lock().await["status"], "ACTIVE");
    app.change(|m| {
        m.ingest(
            &json!({"map":{"game_state":"GAME_IN_PROGRESS","matchid":"124","clock_time":300},
            "player":{"activity":"playing","team_name":"radiant","kills":99},"hero":{"id":14}}),
        );
        Ok(())
    })
    .await
    .unwrap();
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert_eq!(f.item.lock().await["status"], "RESOLVED");

    // A history-confirmed 3:32 win overrides the misleading scoreboard, even after leaving.
    app.change(|m| {
        m.config["predictions"]["selectedType"] = json!("win_loss");
        m.ingest(
            &json!({"map":{"game_state":"GAME_IN_PROGRESS","matchid":"125","clock_time":90},
            "player":{"activity":"playing","team_name":"radiant"},"hero":{"id":14}}),
        );
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        call(Method::POST, "/predictions")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    app.change(|m| {
        m.ingest(&json!({"map":{"game_state":"POST_GAME","matchid":"125","clock_time":212,"win_team":"dire"},
            "player":{"activity":"playing","team_name":"radiant"}}));
        m.ingest(&json!({"map":{"game_state":"INIT"},"player":{"activity":"menu"}}));
        Ok(())
    }).await.unwrap();
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert_eq!(f.item.lock().await["status"], "LOCKED");
    assert_eq!(
        app.model.lock().await.state["activePredictionMeta"]["historyStatus"],
        "pending"
    );
    app.change(|m| {
        m.config["broadcast"]["spoilerFree"] = json!(true);
        Ok(())
    })
    .await
    .unwrap();
    match_history::check(&app, &client, &fake, 125, 1_000).await;
    assert_eq!(
        app.model.lock().await.state["activePredictionMeta"]["historyStatus"],
        "confirmed"
    );
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert_eq!(f.item.lock().await["status"], "LOCKED");
    let mut restored = Model::load(dir.path(), 37273, false).unwrap();
    let pending = &restored.state["activePredictionMeta"]["publication"];
    assert_eq!(pending["winner"], "answer-0");
    assert!(pending["dueAt"].as_i64().unwrap() > chrono::Utc::now().timestamp_millis());
    restored.state["activePredictionMeta"]["publication"]["dueAt"] = json!(0);
    *app.model.lock().await = restored;
    prediction_worker::tick(&app, &mut HashMap::new())
        .await
        .unwrap();
    assert_eq!(f.item.lock().await["status"], "RESOLVED");

    *f.item.lock().await = json!({"id":"external","status":"ACTIVE"});
    app.change(|m|{
        let cfg=&mut m.config["spectatorPredictions"];cfg["autoCreate"]=json!(true);cfg["forceStreamOnline"]=json!(true);
        m.state["gsi"]=json!({"gameState":"GAME_IN_PROGRESS","playerActivity":"spectating","activeMatchId":"456","connected":true,"clockTime":100});
        Ok(())
    }).await.unwrap();
    prediction_worker::tick(&app, &mut attempts).await.unwrap();
    assert_eq!(f.creates.load(Ordering::SeqCst), 4);
    assert_eq!(
        app.model.lock().await.state["autoPredictionSuppressedKey"],
        "spectator:match:456"
    );
    assert_eq!(f.item.lock().await["id"], "external");
    assert_eq!(
        call(Method::POST, "/logout")
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    for f in [
        "state.json",
        "state.json.bak",
        "twitch-token.json",
        "twitch-token.json.bak",
    ] {
        assert!(
            !std::fs::read_to_string(dir.path().join(f))
                .unwrap()
                .contains("mock-access")
        );
    }
    host.abort();
    upstream.abort();
}
