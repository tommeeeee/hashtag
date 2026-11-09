use hastag_api::{
    domain::entities::{NotificationItem, OutboxEvent},
    store::Store,
};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires POSTGRES_TEST_DATABASE_URL pointing to a disposable PostgreSQL database"]
async fn postgres_notifications_handle_existing_and_legacy_users_and_rollback_failures() {
    let url = std::env::var("POSTGRES_TEST_DATABASE_URL").unwrap();
    assert!(url.starts_with("postgres"));
    let store = Store::connect(&url).await.unwrap();
    let user = store
        .create_user_with_phone("+66989999999", "Notification regression")
        .await
        .unwrap();
    let outbox = OutboxEvent::new("interest", Uuid::new_v4(), "interest.created", json!({}));
    let notification = NotificationItem::new(user.id, "Interest", "New interest");
    store
        .save_notification_with_outbox(&notification, &outbox)
        .await
        .unwrap();
    assert_eq!(
        store
            .get_notifications(user.id, None, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    // The conflict path must preserve the actual phone number.
    assert_eq!(
        store.find_user_by_id(user.id).await.unwrap().unwrap().phone,
        user.phone
    );

    let legacy_id = Uuid::new_v4();
    let legacy_notification = NotificationItem::new(legacy_id, "Interest", "Legacy recipient");
    let legacy_outbox = OutboxEvent::new("interest", Uuid::new_v4(), "interest.created", json!({}));
    store
        .save_notification_with_outbox(&legacy_notification, &legacy_outbox)
        .await
        .unwrap();
    let legacy = store.find_user_by_id(legacy_id).await.unwrap().unwrap();
    assert!(legacy.phone.len() <= 32);
    assert_eq!(
        store
            .get_notifications(legacy_id, None, 10)
            .await
            .unwrap()
            .len(),
        1
    );

    // A real persistence error must roll back the placeholder and notification too.
    let rollback_id = Uuid::new_v4();
    let rollback_notification = NotificationItem::new(rollback_id, "Interest", "Must roll back");
    assert!(store
        .save_notification_with_outbox(&rollback_notification, &outbox)
        .await
        .is_err());
    assert!(store.find_user_by_id(rollback_id).await.unwrap().is_none());
    assert!(store
        .get_notifications(rollback_id, None, 10)
        .await
        .unwrap()
        .is_empty());
}
