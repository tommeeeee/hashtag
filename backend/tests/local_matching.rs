//! Isolated process so a live API key or demo fixture cannot mask a local-mode regression.
mod common;
use axum::http::StatusCode;
use common::{create_session, request_json, setup_app_and_store};
use serde_json::json;

#[tokio::test]
async fn local_search_and_chat_need_no_network_and_chart_opt_out_is_immediate() {
    std::env::set_var("PERSONA_AI_MODE", "local");
    std::env::set_var("REAL_EMBEDDINGS", "true");
    std::env::set_var("AI_BASE_URL", "http://127.0.0.1:1");
    let (app, store) = match std::env::var("LOCAL_MATCHING_TEST_DATABASE_URL") {
        Ok(url) => {
            let store = hastag_api::store::Store::connect(&url).await.unwrap();
            (hastag_api::app(store.clone()).await, store)
        }
        Err(_) => setup_app_and_store().await,
    };
    let (a, _) = create_session(&store).await;
    let (b, bid) = create_session(&store).await;
    for (token, about) in [(&a, "ชื่อ Mali ผู้หญิง อายุ29"), (&b, "ชื่อ Joe ผู้ชาย อายุ31")]
    {
        let (status, draft) = request_json(
            &app,
            "POST",
            "/v2/persona/extract",
            token,
            Some(json!({"self_prompt":about,"partner_prompt":"","adult_confirmed":true})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{draft}");
        assert_eq!(draft["mode"], "local");
        let (status, saved) = request_json(
            &app,
            "POST",
            "/v2/persona/confirm",
            token,
            Some(json!({"draft_id":draft["draft_id"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        let (status, consent) = request_json(
            &app,
            "PUT",
            "/v1/profile/details",
            token,
            Some(json!({
                "birth_date": "1995-01-01",
                "birth_date_precision": "exact",
                "astrology_consent": true,
                "birth_chart_matching_consent": true
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{consent}");
        assert_eq!(consent["details"]["birth_chart_matching_consent"], true);
        let (status, chart) = request_json(
            &app,
            "POST",
            "/v2/persona/chart",
            token,
            Some(json!({"signs":["Leo","เมษ","Pisces","Libra","Gemini"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{chart}");
    }
    let (status, _) = request_json(
        &app,
        "POST",
        "/v2/persona/facts",
        &b,
        Some(json!({"university":"จุฬา","monthly_thb":72619,"interests":["แมว"],"look":"ตี๋"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let prompt = "หนุ่มตี๋จบจุฬา ดวงเข้ากัน เงินเดือน 50k ขึ้นไป ชอบแมว";
    let (status, chat) = request_json(
        &app,
        "POST",
        "/v2/agent/chat",
        &a,
        Some(json!({"message":prompt,"history":[]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{chat}");
    assert_eq!(chat["people"][0]["profile"]["id"], bid, "{chat}");
    assert!(!chat.to_string().contains("72619"));
    let (status, _) = request_json(&app, "DELETE", "/v2/persona/chart", &b, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, result) = request_json(&app, "POST", "/v2/matches", &a, None).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["matches"], json!([]));
    assert_eq!(result["also_like"], json!([]));
}
