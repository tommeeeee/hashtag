//! Bounded chat-history reads: keyset message pages, per-conversation last message, and
//! unread counts. These replace the old "load every message" scans so inbox and history
//! cost stays flat as conversations grow. Ordering key is `(created_at, id)` backed by
//! `records_kind_owner_created_id`; the same keyset SQL runs on Postgres and SQLite.
use super::{notification, record, Store};
use crate::application::ports::MessageCursor;
use chrono::{DateTime, Utc};
use sea_orm::{
    sea_query::Expr, ColumnTrait, ConnectionTrait, DatabaseBackend, DbErr, EntityTrait,
    QueryFilter, Statement,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

fn decode_row(data: &str) -> Result<Value, DbErr> {
    serde_json::from_str(data)
        .map_err(|error| DbErr::Custom(format!("invalid stored JSON: {error}")))
}

fn bind_cursor_time(_backend: DatabaseBackend, created_at: DateTime<Utc>) -> sea_orm::Value {
    created_at.into()
}

impl Store {
    /// Newest-first keyset page returned ascending. `after` walks forward (delta) and wins
    /// when both cursors are set; `before` walks up (older); with neither, returns the
    /// latest page. Fetches up to `limit` rows.
    pub async fn list_messages_page(
        &self,
        conversation_id: &str,
        before: Option<&MessageCursor>,
        after: Option<&MessageCursor>,
        limit: usize,
    ) -> Result<Vec<Value>, DbErr> {
        let backend = self.db.get_database_backend();
        let before = if after.is_some() { None } else { before };
        let mut sql =
            String::from("SELECT data FROM records WHERE kind = 'message' AND owner = $1");
        let mut values: Vec<sea_orm::Value> = vec![conversation_id.into()];
        let mut idx = 2;
        if let Some(after) = after {
            sql.push_str(&format!(" AND (created_at, id) > (${}, ${})", idx, idx + 1));
            values.push(bind_cursor_time(backend, after.created_at));
            values.push(after.id.clone().into());
            idx += 2;
        }
        if let Some(before) = before {
            sql.push_str(&format!(" AND (created_at, id) < (${}, ${})", idx, idx + 1));
            values.push(bind_cursor_time(backend, before.created_at));
            values.push(before.id.clone().into());
            idx += 2;
        }
        // Forward deltas read ascending; latest/scroll-up read descending then reverse so
        // the response is always chronological.
        let ascending = after.is_some();
        let dir = if ascending { "ASC" } else { "DESC" };
        sql.push_str(&format!(
            " ORDER BY created_at {dir}, id {dir} LIMIT ${idx}"
        ));
        values.push((limit.max(1) as i64).into());

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let data: String = row.try_get("", "data")?;
            out.push(decode_row(&data)?);
        }
        if !ascending {
            out.reverse();
        }
        Ok(out)
    }

    /// Latest message per conversation via one index-backed pass.
    pub async fn conversation_last_messages(
        &self,
        conversation_ids: &[String],
    ) -> Result<HashMap<String, Value>, DbErr> {
        if conversation_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let backend = self.db.get_database_backend();
        let placeholders = (1..=conversation_ids.len())
            .map(|i| format!("${i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = if backend == DatabaseBackend::Postgres {
            format!(
                "SELECT DISTINCT ON (owner) owner, data FROM records \
                 WHERE kind = 'message' AND owner IN ({placeholders}) \
                 ORDER BY owner, created_at DESC, id DESC"
            )
        } else {
            format!(
                "SELECT owner, data FROM ( \
                   SELECT owner, data, \
                          ROW_NUMBER() OVER (PARTITION BY owner ORDER BY created_at DESC, id DESC) AS rn \
                   FROM records WHERE kind = 'message' AND owner IN ({placeholders}) \
                 ) ranked WHERE rn = 1"
            )
        };
        let values = conversation_ids
            .iter()
            .map(|id| id.clone().into())
            .collect::<Vec<sea_orm::Value>>();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await?;
        let mut out = HashMap::with_capacity(rows.len());
        for row in rows {
            let owner: String = row.try_get("", "owner")?;
            let data: String = row.try_get("", "data")?;
            out.insert(owner, decode_row(&data)?);
        }
        Ok(out)
    }

    /// Unread count per conversation in one grouped range scan. `peer` holds the sender id,
    /// so `peer <> $1` excludes the user's own messages; conversations without a read marker
    /// count every incoming message. Pair list is a VALUES table, not an OR of ranges.
    pub async fn conversation_unread_counts(
        &self,
        conversation_ids: &[String],
        user_id: &str,
        read_at_by_conv: &HashMap<String, String>,
    ) -> Result<HashMap<String, usize>, DbErr> {
        if conversation_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let backend = self.db.get_database_backend();
        let postgres = backend == DatabaseBackend::Postgres;
        let mut values: Vec<sea_orm::Value> = vec![user_id.into()];
        let mut idx = 2;
        let mut tuples = Vec::with_capacity(conversation_ids.len());
        for conv in conversation_ids {
            let owner_ph = format!("${idx}");
            values.push(conv.clone().into());
            idx += 1;
            let read_ph = format!("${idx}");
            idx += 1;
            if postgres {
                tuples.push(format!("({owner_ph}::text, {read_ph}::timestamptz)"));
                if let Some(dt) = read_at_by_conv
                    .get(conv)
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                {
                    values.push(dt.with_timezone(&Utc).into());
                } else {
                    values.push(sea_orm::Value::ChronoDateTimeUtc(None));
                }
            } else {
                tuples.push(format!("({owner_ph}, {read_ph})"));
                if let Some(s) = read_at_by_conv.get(conv) {
                    values.push(s.clone().into());
                } else {
                    values.push(sea_orm::Value::String(None));
                }
            }
        }
        let sql = format!(
            "WITH convs(owner, read_at) AS (VALUES {}) \
             SELECT r.owner, COUNT(*) AS cnt FROM records r \
             INNER JOIN convs c ON c.owner = r.owner \
             WHERE r.kind = 'message' AND r.peer <> $1 \
               AND (c.read_at IS NULL OR r.created_at > c.read_at) \
             GROUP BY r.owner",
            tuples.join(", ")
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await?;
        let mut out = HashMap::with_capacity(rows.len());
        for row in rows {
            let owner: String = row.try_get("", "owner")?;
            let count = row
                .try_get::<i64>("", "cnt")
                .or_else(|_| row.try_get::<i32>("", "cnt").map(|v| v as i64))
                .unwrap_or(0);
            out.insert(owner, count.max(0) as usize);
        }
        Ok(out)
    }

    /// Newest-first notification page for catch-up and the inbox list.
    pub async fn list_notifications_page(
        &self,
        user_id: &str,
        since: Option<DateTime<Utc>>,
        limit: usize,
    ) -> Result<Vec<Value>, DbErr> {
        let backend = self.db.get_database_backend();
        let mut sql =
            String::from("SELECT data FROM records WHERE kind = 'notification' AND owner = $1");
        let mut values: Vec<sea_orm::Value> = vec![user_id.into()];
        let mut idx = 2;
        if let Some(since) = since {
            sql.push_str(&format!(" AND created_at > ${idx}"));
            values.push(bind_cursor_time(backend, since));
            idx += 1;
        }
        sql.push_str(&format!(" ORDER BY created_at DESC, id DESC LIMIT ${idx}"));
        values.push((limit.max(1) as i64).into());
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let data: String = row.try_get("", "data")?;
            out.push(decode_row(&data)?);
        }

        // Unify with relational `notifications` table (FCM / Outbox push readiness)
        if let Ok(uid_uuid) = Uuid::parse_str(user_id) {
            use sea_orm::{QueryOrder, QuerySelect};
            let mut query =
                notification::Entity::find().filter(notification::Column::UserId.eq(uid_uuid));
            if let Some(since_dt) = since {
                query = query.filter(notification::Column::CreatedAt.gt(since_dt));
            }
            if let Ok(relational_rows) = query
                .order_by_desc(notification::Column::CreatedAt)
                .limit(limit.max(1) as u64)
                .all(&self.db)
                .await
            {
                for nr in relational_rows {
                    let nr_id = nr.id.to_string();
                    let title_lower = nr.title.to_lowercase();
                    let body_lower = nr.body.to_lowercase();
                    let kind = if title_lower.contains("interest")
                        || body_lower.contains("interest")
                        || body_lower.contains("noticed")
                    {
                        "interest"
                    } else if title_lower.contains("match") || body_lower.contains("connected") {
                        "accepted"
                    } else if title_lower.contains("message") || body_lower.contains("message") {
                        "message"
                    } else {
                        "activity"
                    };

                    let existing_idx = out.iter().position(|item| {
                        if item.get("id").and_then(|v| v.as_str()) == Some(&nr_id) {
                            return true;
                        }
                        if item.get("kind").and_then(|v| v.as_str()) == Some(kind) {
                            if let Some(actor_id) = item.get("actor_id").and_then(|v| v.as_str()) {
                                if !actor_id.is_empty()
                                    && (nr.body.contains(actor_id) || nr.title.contains(actor_id))
                                {
                                    return true;
                                }
                            }
                            if let Some(actor_name) =
                                item.get("actor_name").and_then(|v| v.as_str())
                            {
                                if !actor_name.is_empty()
                                    && (nr.body.contains(actor_name)
                                        || nr.title.contains(actor_name))
                                {
                                    return true;
                                }
                            }
                        }
                        false
                    });

                    if let Some(pos) = existing_idx {
                        if let Some(obj) = out[pos].as_object_mut() {
                            if !obj.contains_key("title") {
                                obj.insert("title".into(), json!(nr.title));
                            }
                            if !obj.contains_key("body") {
                                obj.insert("body".into(), json!(nr.body));
                            }
                            if let Some(read_dt) = nr.read_at {
                                obj.insert("read_at".into(), json!(read_dt.to_rfc3339()));
                                obj.insert("read".into(), json!(true));
                            }
                        }
                    } else {
                        out.push(json!({
                            "id": nr_id,
                            "kind": kind,
                            "type": kind,
                            "title": nr.title,
                            "body": nr.body,
                            "read_at": nr.read_at.map(|dt| dt.to_rfc3339()),
                            "read": nr.read_at.is_some(),
                            "created_at": nr.created_at.to_rfc3339(),
                        }));
                    }
                }
            }
        }

        out.sort_by(|a, b| {
            let ta = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
            let tb = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
            tb.cmp(ta)
        });
        out.truncate(limit);

        Ok(out)
    }

    /// SQLite-only backfill of the ordering column for pre-existing chat rows. Written via
    /// the entity so the text encoding matches new inserts exactly (uniform keyset order);
    /// guarded by `IS NULL` so later startups find nothing to do.
    pub(crate) async fn backfill_chat_ordering_sqlite(&self) -> Result<(), DbErr> {
        let rows = record::Entity::find()
            .filter(record::Column::Kind.is_in(["message", "notification"]))
            .filter(record::Column::CreatedAt.is_null())
            .all(&self.db)
            .await?;
        for row in rows {
            let Ok(value) = serde_json::from_str::<Value>(&row.data) else {
                continue;
            };
            let Some(created_at) = value["created_at"]
                .as_str()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc))
            else {
                continue;
            };
            record::Entity::update_many()
                .col_expr(record::Column::CreatedAt, Expr::value(created_at))
                .filter(record::Column::Kind.eq(row.kind.clone()))
                .filter(record::Column::Id.eq(row.id.clone()))
                .exec(&self.db)
                .await?;
        }
        Ok(())
    }
}
