//! Social HTTP handlers: interests, conversations, messages, blocks, legacy alerts.

use super::super::{token, ApiResult, AppState};
use crate::application::ports::MessageCursor;
use crate::application::usecases::notifications::notifications as notifications_usecase;
use crate::application::usecases::social::{
    block as block_usecase, conversation_read as conversation_read_usecase,
    conversations as conversations_usecase, interest_create as interest_create_usecase,
    interest_respond as interest_respond_usecase, interests as interests_usecase,
    message_create as message_create_usecase, messages as messages_usecase, Block, MessageBody,
    MessagePageRequest, Recipient, Respond,
};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;

pub(crate) async fn interests(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(interests_usecase(&service, token(&headers)).await?))
}

pub(crate) async fn conversations(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    Ok(Json(
        conversations_usecase(&service, token(&headers)).await?,
    ))
}

pub(crate) async fn notifications(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<NotificationsQuery>,
) -> ApiResult {
    Ok(Json(
        notifications_usecase(
            &service,
            token(&headers),
            query.since.as_deref(),
            query.limit,
        )
        .await?,
    ))
}

#[derive(Deserialize, Default)]
pub(crate) struct NotificationsQuery {
    since: Option<String>,
    limit: Option<usize>,
}

pub(crate) async fn interest_create(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Recipient>,
) -> ApiResult {
    Ok(Json(
        interest_create_usecase(&service, token(&headers), input).await?,
    ))
}

pub(crate) async fn block(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Block>,
) -> ApiResult {
    Ok(Json(block_usecase(&service, token(&headers), input).await?))
}

#[derive(Deserialize)]
pub(crate) struct MessagesQuery {
    limit: Option<usize>,
    before: Option<String>,
    after: Option<String>,
}

pub(crate) async fn messages(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
    Query(query): Query<MessagesQuery>,
) -> ApiResult {
    let after = query.after.as_deref().and_then(MessageCursor::decode);
    let page = MessagePageRequest {
        limit: query.limit.unwrap_or(50),
        before: if after.is_some() {
            None
        } else {
            query.before.as_deref().and_then(MessageCursor::decode)
        },
        after,
    };
    Ok(Json(
        messages_usecase(&service, token(&headers), iid, page).await?,
    ))
}

pub(crate) async fn interest_respond(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
    Json(input): Json<Respond>,
) -> ApiResult {
    Ok(Json(
        interest_respond_usecase(&service, token(&headers), iid, input).await?,
    ))
}

pub(crate) async fn conversation_read(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
) -> ApiResult {
    Ok(Json(
        conversation_read_usecase(&service, token(&headers), iid).await?,
    ))
}

pub(crate) async fn message_create(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
    Json(input): Json<MessageBody>,
) -> ApiResult {
    Ok(Json(
        message_create_usecase(&service, token(&headers), iid, input).await?,
    ))
}
