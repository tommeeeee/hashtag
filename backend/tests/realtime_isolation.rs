use hastag_api::presentation::http::{
    dispatch_realtime_event, register_realtime_client, unregister_realtime_client,
};
use tokio::sync::mpsc;
use uuid::Uuid;

#[tokio::test]
async fn user_topics_reach_only_that_users_sessions_and_never_a_third_party() {
    let a = Uuid::new_v4().to_string();
    let b = Uuid::new_v4().to_string();
    let outsider = Uuid::new_v4().to_string();
    let (ta, mut ra) = mpsc::channel(8);
    let (ta2, mut ra2) = mpsc::channel(8);
    let (tb, mut rb) = mpsc::channel(8);
    let (tc, mut rc) = mpsc::channel(8);
    register_realtime_client(&a, ta);
    register_realtime_client(&a, ta2);
    register_realtime_client(&b, tb);
    register_realtime_client(&outsider, tc);
    dispatch_realtime_event(&format!("user:{a}"), "private A");
    dispatch_realtime_event(&format!("user:{b}"), "private B");
    assert_eq!(ra.try_recv().unwrap(), "private A");
    assert_eq!(ra2.try_recv().unwrap(), "private A");
    assert_eq!(rb.try_recv().unwrap(), "private B");
    assert!(rc.try_recv().is_err());
    for topic in [
        "*".to_string(),
        format!("channel:{outsider}"),
        outsider.clone(),
        "events.chat".into(),
        "user:*".into(),
    ] {
        dispatch_realtime_event(&topic, "must never reach private sockets");
    }
    assert!(ra.try_recv().is_err());
    assert!(rb.try_recv().is_err());
    assert!(rc.try_recv().is_err());
    // Closing one browser tab must not unsubscribe the user's other tab.
    drop(ra);
    unregister_realtime_client(&a);
    dispatch_realtime_event(&format!("user:{a}"), "still connected");
    assert_eq!(ra2.try_recv().unwrap(), "still connected");
    assert!(rc.try_recv().is_err());
    drop(ra2);
    drop(rb);
    drop(rc);
    unregister_realtime_client(&a);
    unregister_realtime_client(&b);
    unregister_realtime_client(&outsider);
}

#[tokio::test]
async fn a_slow_session_is_closed_for_recovery_without_dropping_other_sessions() {
    let uid = Uuid::new_v4().to_string();
    let topic = format!("user:{uid}");
    let (slow, mut rs) = mpsc::channel(1);
    let (healthy, mut rh) = mpsc::channel(8);
    register_realtime_client(&uid, slow);
    register_realtime_client(&uid, healthy);
    dispatch_realtime_event(&topic, "one");
    dispatch_realtime_event(&topic, "two");
    assert_eq!(rs.recv().await.unwrap(), "one");
    assert!(rs.recv().await.is_none());
    assert_eq!(rh.try_recv().unwrap(), "one");
    assert_eq!(rh.try_recv().unwrap(), "two");
    dispatch_realtime_event(&topic, "three");
    assert_eq!(rh.try_recv().unwrap(), "three");
    drop(rh);
    unregister_realtime_client(&uid);
}
