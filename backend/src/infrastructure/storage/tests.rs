use super::*;
use crate::application::ports::StoragePort;
use crate::domain::error::DomainError;
use crate::infrastructure::sigv4::SigningContext;

#[tokio::test]
async fn sandbox_storage_follows_the_presigned_contract() {
    let storage = SandboxStorage::with_base("http://127.0.0.1:8080");
    let upload = storage
        .presign_put("uploads/u1/m1/original", "image/jpeg", 2048, 60)
        .await
        .unwrap();
    assert_eq!(upload.method, "PUT");
    assert!(upload
        .url
        .starts_with("http://127.0.0.1:8080/v1/media-sandbox/uploads/u1/m1/original"));
    assert_eq!(
        upload.headers[0],
        ("content-type".to_owned(), "image/jpeg".to_owned())
    );
    assert!(storage
        .head_object("uploads/u1/m1/original")
        .await
        .unwrap()
        .is_none());

    storage
        .accept_dev_upload("uploads/u1/m1/original", vec![0xFF, 0xD8, 0xFF, 0x01])
        .await
        .unwrap();
    let head = storage
        .head_object("uploads/u1/m1/original")
        .await
        .unwrap()
        .expect("object present after upload");
    assert_eq!(head.bytes, 4);
    assert_eq!(
        storage
            .get_prefix("uploads/u1/m1/original", 2)
            .await
            .unwrap(),
        vec![0xFF, 0xD8]
    );
    assert_eq!(storage.backend(), "sandbox");

    storage
        .put_object("public/u1/m1/card.jpeg", vec![1, 2, 3], "image/jpeg")
        .await
        .unwrap();
    assert!(storage
        .public_url("public/u1/m1/card.jpeg")
        .starts_with("http://127.0.0.1:8080/v1/media-sandbox/public/u1/m1/card.jpeg"));
    assert_eq!(
        storage
            .get_dev_object("public/u1/m1/card.jpeg")
            .await
            .unwrap()
            .unwrap(),
        vec![1, 2, 3]
    );
    storage
        .delete_object("public/u1/m1/card.jpeg")
        .await
        .unwrap();
    assert!(storage
        .head_object("public/u1/m1/card.jpeg")
        .await
        .unwrap()
        .is_none());
    assert!(storage
        .get_object("public/u1/m1/card.jpeg", 1024)
        .await
        .is_err());
    assert!(storage.dev_upload_base().unwrap().ends_with(":8080"));
}

#[tokio::test]
async fn unconfigured_sandbox_has_no_dev_route_base() {
    let storage = SandboxStorage::default();
    assert!(storage.dev_upload_base().is_none());
}

#[test]
fn s3_config_needs_credentials_and_defaults_to_the_bucket_path_origin() {
    let empty = |_: &str| None;
    assert!(StorageConfig::from_lookup(empty).is_none());

    let bucket_only = |key: &str| (key == "S3_BUCKET").then(|| "hastag-media".to_owned());
    assert!(
        StorageConfig::from_lookup(bucket_only).is_none(),
        "a bucket without keys must not select S3"
    );

    let minio = |key: &str| match key {
        "S3_BUCKET" => Some("hastag-media".to_owned()),
        "S3_ACCESS_KEY_ID" => Some("ak".to_owned()),
        "S3_SECRET_ACCESS_KEY" => Some("sk".to_owned()),
        "S3_ENDPOINT_URL" => Some("http://127.0.0.1:9000/".to_owned()),
        _ => None,
    };
    let config = StorageConfig::from_lookup(minio).expect("configured");
    assert_eq!(config.endpoint_url, "http://127.0.0.1:9000");
    assert_eq!(config.cdn_base_url, "http://127.0.0.1:9000/hastag-media");
    assert_eq!(config.region, "auto");
    assert_eq!(config.bucket, "hastag-media");

    let r2 = |key: &str| match key {
        "S3_BUCKET" => Some("hastag".to_owned()),
        "S3_ACCESS_KEY_ID" => Some("ak".to_owned()),
        "S3_SECRET_ACCESS_KEY" => Some("sk".to_owned()),
        "S3_ENDPOINT_URL" => Some("https://acct.r2.cloudflarestorage.com".to_owned()),
        "S3_REGION" => Some("auto".to_owned()),
        "MEDIA_CDN_BASE_URL" => Some("https://cdn.test/".to_owned()),
        _ => None,
    };
    let configured = StorageConfig::from_lookup(r2).unwrap();
    assert_eq!(configured.cdn_base_url, "https://cdn.test");
    assert_eq!(configured.region, "auto");
}

#[test]
fn sandbox_base_derives_from_bind_addr() {
    assert_eq!(base_from_bind("0.0.0.0:8080"), "http://127.0.0.1:8080");
    assert_eq!(
        base_from_bind("192.168.1.10:8080"),
        "http://192.168.1.10:8080"
    );
    assert_eq!(base_from_bind("[::]:8080"), "http://[::]:8080");
}

#[tokio::test]
async fn unreachable_bucket_fails_fast_in_a_visible_way() {
    // Port 1 is never listening, so this exercises the boot-time guard path.
    let storage = S3Storage::connect(StorageConfig {
        endpoint_url: "http://127.0.0.1:1".to_owned(),
        region: "auto".to_owned(),
        bucket: "hastag-media".to_owned(),
        access_key: "ak".to_owned(),
        secret_key: "sk".to_owned(),
        cdn_base_url: "http://cdn.test".to_owned(),
    })
    .await;
    let error = storage.err().expect("connect must fail");
    assert!(matches!(error, DomainError::Unavailable(_)));
    assert!(error.to_string().contains("hastag-media"));
}

#[tokio::test]
async fn presigned_put_is_short_but_bounded() {
    let storage = S3Storage {
        http: reqwest::Client::new(),
        endpoint: "https://acct.r2.cloudflarestorage.com".to_owned(),
        host: "acct.r2.cloudflarestorage.com".to_owned(),
        bucket: "hastag-media".to_owned(),
        cdn_base_url: "https://cdn.test".to_owned(),
        context: SigningContext::new("ak", "sk", "auto"),
    };
    let upload = storage
        .presign_put("uploads/u/m/original", "image/jpeg", 10, 1)
        .await
        .unwrap();
    assert!(upload.url.contains("X-Amz-Expires=30"));
    assert!(upload.url.contains("X-Amz-Signature="));
    assert!(!upload.url.contains("sk"));
    let long = storage
        .presign_put("uploads/u/m/original", "image/jpeg", 10, 9_999_999)
        .await
        .unwrap();
    assert!(long.url.contains("X-Amz-Expires=604800"));
    assert_eq!(
        storage.public_url("public/u/m/card.jpeg"),
        "https://cdn.test/public/u/m/card.jpeg"
    );
    assert_eq!(storage.backend(), "s3");
}
