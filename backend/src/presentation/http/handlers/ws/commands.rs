//! Socket command adapter. Authorization and durable writes stay in application use cases.
use crate::application::usecases::social::{conversation_read, message_create, MessageBody};
use crate::domain::error::{AppError, ErrorKind};
use crate::presentation::http::AppState;
use serde_json::json;
use uuid::Uuid;

pub(super) async fn process_command(
    service: &AppState,
    credential: &str,
    command: serde_json::Value,
) -> serde_json::Value {
    let request_id = command["request_id"].as_str().unwrap_or("");
    let conversation_id = command["conversation_id"].as_str().unwrap_or("");
    let kind = command["type"].as_str().unwrap_or("");
    let result = if Uuid::parse_str(request_id).is_err()
        || conversation_id.is_empty()
        || conversation_id.len() > 128
    {
        Err(AppError(
            ErrorKind::Invalid,
            "Valid request_id and conversation_id are required".into(),
        ))
    } else {
        match kind {
            "message.send" => {
                message_create(
                    service,
                    Some(credential),
                    conversation_id.to_owned(),
                    MessageBody {
                        body: command["body"].as_str().unwrap_or("").to_owned(),
                        client_message_id: Some(request_id.to_owned()),
                    },
                )
                .await
            }
            "conversation.read" => {
                conversation_read(service, Some(credential), conversation_id.to_owned()).await
            }
            _ => Err(AppError(
                ErrorKind::Invalid,
                "Unsupported socket command".into(),
            )),
        }
    };
    match result {
        Ok(data) => {
            if kind == "message.send" {
                json!({"type":"message.ack", "request_id":request_id, "message":data})
            } else {
                json!({"type":"conversation.read.ack", "request_id":request_id, "data":data})
            }
        }
        Err(error) => {
            let code = match error.0 {
                ErrorKind::Unauthorized => "unauthorized",
                ErrorKind::Forbidden => "forbidden",
                ErrorKind::Conflict => "conflict",
                ErrorKind::NotFound => "not_found",
                ErrorKind::Invalid => "invalid",
                _ => "unavailable",
            };
            let message = if code == "unavailable" {
                "Unable to process message"
            } else {
                &error.1
            };
            json!({"type":"command.error", "request_id":request_id, "code":code, "error":message})
        }
    }
}
