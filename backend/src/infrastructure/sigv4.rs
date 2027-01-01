//! AWS Signature Version 4 for the S3-compatible API used by Cloudflare R2, MinIO and AWS.
//!
//! Implemented locally instead of pulling `aws-sdk-s3`: the SDK's current releases need a newer
//! rustc than this workspace builds with, and its default crypto backend wants CMake. Signing
//! here is a handful of HMAC-SHA256 rounds, so the dependency stays `hmac` + `sha2`.

use sha2::{Digest, Sha256};

pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";
const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const SERVICE: &str = "s3";

#[derive(Clone, Debug)]
pub struct SigningContext {
    pub access_key: String,
    pub secret_key: String,
    pub region: String,
}

impl SigningContext {
    pub fn new(access_key: &str, secret_key: &str, region: &str) -> Self {
        Self {
            access_key: access_key.to_owned(),
            secret_key: secret_key.to_owned(),
            region: region.to_owned(),
        }
    }

    /// `AKID/20251106/us-east-1/s3/aws4_request`
    fn credential_scope(&self, date: &str) -> String {
        format!("{date}/{}/{SERVICE}/aws4_request", self.region)
    }

    fn credential(&self, date: &str) -> String {
        format!("{}/{}", self.access_key, self.credential_scope(date))
    }
}

/// RFC 3986 unreserved set; everything else is percent-encoded with uppercase hex digits.
pub fn percent_encode(value: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || (keep_slash && *byte == b'/');
        if keep {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// One path segment per key separator, so `a/b.jpeg` stays readable as a path.
pub fn encode_key(key: &str) -> String {
    let trimmed = key.trim_start_matches('/');
    let encoded: Vec<String> = trimmed
        .split('/')
        .map(|segment| percent_encode(segment, false))
        .collect();
    format!("/{}", encoded.join("/"))
}

/// Sorted, encoded `key=value` pairs as SigV4 requires.
pub fn canonical_query(pairs: &[(&str, &str)]) -> String {
    let mut encoded: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (percent_encode(k, false), percent_encode(v, false)))
        .collect();
    encoded.sort();
    encoded
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// Lowercased, trimmed and sorted headers: `canonical` ends with a newline as the spec demands.
pub fn canonical_headers(headers: &[(&str, String)]) -> (String, String) {
    let mut normalized: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| {
            (
                name.trim().to_ascii_lowercase(),
                value.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        })
        .collect();
    normalized.sort_by(|a, b| a.0.cmp(&b.0));
    let canonical = normalized
        .iter()
        .map(|(name, value)| format!("{name}:{value}\n"))
        .collect::<String>();
    let signed = normalized
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>()
        .join(";");
    (canonical, signed)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// Four chained HMAC rounds over the date and scope, as the spec defines the signing key.
pub fn signing_key(secret: &str, date: &str, region: &str) -> Vec<u8> {
    let k_date = hmac_sha256(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, SERVICE.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

fn signature(secret: &str, date: &str, region: &str, string_to_sign: &str) -> String {
    let key = signing_key(secret, date, region);
    format!("{}", hex_of(&hmac_sha256(&key, string_to_sign.as_bytes())))
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn canonical_request(
    method: &str,
    path: &str,
    query: &str,
    headers: &str,
    signed_headers: &str,
    payload_hash: &str,
) -> String {
    format!("{method}\n{path}\n{query}\n{headers}\n{signed_headers}\n{payload_hash}")
}

fn string_to_sign(timestamp: &str, scope: &str, canonical: &str) -> String {
    format!(
        "{ALGORITHM}\n{timestamp}\n{scope}\n{}",
        sha256_hex(canonical.as_bytes())
    )
}

/// Query-signed URL the client PUTs bytes to without ever seeing the secret key.
/// `host` and `x-amz-content-sha256` are signed: R2 rejects a PUT that omits the
/// content-sha256 header, so the client must echo it back (value `UNSIGNED-PAYLOAD`).
pub fn presigned_url(
    method: &str,
    endpoint: &str,
    host: &str,
    path: &str,
    context: &SigningContext,
    timestamp: &str,
    expires_secs: i64,
) -> String {
    let date = &timestamp[..8];
    let mut pairs: Vec<(String, String)> = vec![
        ("X-Amz-Algorithm".to_owned(), ALGORITHM.to_owned()),
        ("X-Amz-Credential".to_owned(), context.credential(date)),
        ("X-Amz-Date".to_owned(), timestamp.to_owned()),
        ("X-Amz-Expires".to_owned(), expires_secs.max(1).to_string()),
        (
            "X-Amz-SignedHeaders".to_owned(),
            "host;x-amz-content-sha256".to_owned(),
        ),
    ];
    let query_pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let query = canonical_query(&query_pairs);
    let (canonical_headers, signed_headers) = canonical_headers(&[
        ("host", host.to_owned()),
        ("x-amz-content-sha256", UNSIGNED_PAYLOAD.to_owned()),
    ]);
    let canonical = canonical_request(
        method,
        path,
        &query,
        &canonical_headers,
        &signed_headers,
        UNSIGNED_PAYLOAD,
    );
    let sign = signature(
        &context.secret_key,
        date,
        &context.region,
        &string_to_sign(timestamp, &context.credential_scope(date), &canonical),
    );
    for (name, value) in [("X-Amz-Signature", sign.clone())] {
        pairs.push((name.to_owned(), value));
    }
    let final_query: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    format!("{endpoint}{}?{}", path, canonical_query(&final_query))
}

/// Headers for a header-signed request (bucket reads/writes made by this process).
/// Returns `Authorization` plus the `x-amz-*` headers the caller must forward unchanged.
pub fn signed_request_headers(
    method: &str,
    host: &str,
    path: &str,
    query: &[(&str, &str)],
    extra_headers: &[(&str, String)],
    payload: &[u8],
    context: &SigningContext,
    timestamp: &str,
) -> Vec<(String, String)> {
    let date = &timestamp[..8];
    let payload_hash = sha256_hex(payload);
    let mut header_pairs: Vec<(&str, String)> = vec![
        ("host", host.to_owned()),
        ("x-amz-content-sha256", payload_hash.clone()),
        ("x-amz-date", timestamp.to_owned()),
    ];
    header_pairs.extend(extra_headers.iter().map(|(k, v)| (*k, v.clone())));
    let (canonical_headers, signed_headers) = canonical_headers(&header_pairs);
    let query = canonical_query(query);
    let canonical = canonical_request(
        method,
        path,
        &query,
        &canonical_headers,
        &signed_headers,
        &payload_hash,
    );
    let sign = signature(
        &context.secret_key,
        date,
        &context.region,
        &string_to_sign(timestamp, &context.credential_scope(date), &canonical),
    );
    vec![
        (
            "authorization".to_owned(),
            format!(
                "{ALGORITHM} Credential={}, SignedHeaders={signed_headers}, Signature={sign}",
                context.credential(date)
            ),
        ),
        ("x-amz-content-sha256".to_owned(), payload_hash),
        ("x-amz-date".to_owned(), timestamp.to_owned()),
    ]
}

/// `20251106T120300Z` — the format both signing paths require.
pub fn amz_timestamp() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

/// Scheme + authority from a bucket endpoint, e.g. `http://127.0.0.1:9000`.
pub fn split_endpoint(endpoint: &str) -> Result<(String, String), String> {
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| format!("endpoint '{endpoint}' needs a scheme"))?;
    if scheme != "http" && scheme != "https" {
        return Err(format!("unsupported endpoint scheme '{scheme}'"));
    }
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.is_empty() {
        return Err(format!("endpoint '{endpoint}' has no host"));
    }
    Ok((scheme.to_owned(), authority.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> SigningContext {
        SigningContext::new("AKATESTKEY", "secretvalue", "auto")
    }

    // Published AWS S3 SigV4 example, independent of our signing implementation.
    // https://docs.aws.amazon.com/AmazonS3/latest/API/sig-v4-header-based-auth.html
    #[test]
    fn matches_aws_published_signature_vector() {
        let context = SigningContext::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "us-east-1",
        );
        let headers = signed_request_headers(
            "GET",
            "examplebucket.s3.amazonaws.com",
            "/test.txt",
            &[],
            &[("range", "bytes=0-9".into())],
            b"",
            &context,
            "20130524T000000Z",
        );
        let auth = &headers
            .iter()
            .find(|(k, _)| k == "authorization")
            .unwrap()
            .1;
        assert!(
            auth.ends_with(
                "Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
            ),
            "{auth}"
        );
    }

    #[test]
    fn percent_encoding_follows_the_unreserved_set() {
        assert_eq!(percent_encode("abcABC123-._~", true), "abcABC123-._~");
        assert_eq!(percent_encode("a b+c", true), "a%20b%2Bc");
        assert_eq!(percent_encode("a/b", true), "a/b");
        assert_eq!(percent_encode("a/b", false), "a%2Fb");
        assert_eq!(percent_encode("รูป", true), "%E0%B8%A3%E0%B8%B9%E0%B8%9B");
        assert_eq!(percent_encode("0x1F", true), "0x1F");
    }

    #[test]
    fn keys_keep_path_separators_and_lead_with_one_slash() {
        assert_eq!(
            encode_key("uploads/u1/m1/original"),
            "/uploads/u1/m1/original"
        );
        assert_eq!(encode_key("/uploads/a b.jpeg"), "/uploads/a%20b.jpeg");
        assert_eq!(encode_key("weird/name=1"), "/weird/name%3D1");
    }

    #[test]
    fn canonical_query_is_sorted_and_encoded() {
        let query = canonical_query(&[("b", "2"), ("a", "1"), ("A", "0")]);
        assert_eq!(query, "A=0&a=1&b=2");
        assert_eq!(
            canonical_query(&[("X-Amz-Credential", "AK/scope/with space")]),
            "X-Amz-Credential=AK%2Fscope%2Fwith%20space"
        );
    }

    #[test]
    fn canonical_headers_lowercase_and_collapse_whitespace() {
        let (canonical, signed) = canonical_headers(&[
            ("X-Amz-Date", "20251106T000000Z".to_owned()),
            ("host", "  api.test ".to_owned()),
        ]);
        assert_eq!(canonical, "host:api.test\nx-amz-date:20251106T000000Z\n");
        assert_eq!(signed, "host;x-amz-date");
        let (multi, _) = canonical_headers(&[("range", "bytes=0-  31".to_owned())]);
        assert_eq!(multi, "range:bytes=0- 31\n");
    }

    #[test]
    fn sha256_and_hmac_helpers_are_stable() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let key = signing_key("secretvalue", "20251106", "auto");
        assert_eq!(key.len(), 32);
        assert_eq!(signing_key("secretvalue", "20251106", "auto"), key);
        assert_ne!(signing_key("other", "20251106", "auto"), key);
        assert_ne!(signing_key("secretvalue", "20251107", "auto"), key);
    }

    #[test]
    fn presigned_url_carries_the_full_signing_shape() {
        let url = presigned_url(
            "PUT",
            "https://acct.r2.cloudflarestorage.com",
            "acct.r2.cloudflarestorage.com",
            &format!("/hastag-media{}", encode_key("uploads/u1/m1/original")),
            &context(),
            "20251106T120000Z",
            300,
        );
        assert!(url.starts_with(
            "https://acct.r2.cloudflarestorage.com/hastag-media/uploads/u1/m1/original?"
        ));
        for required in [
            "X-Amz-Algorithm=AWS4-HMAC-SHA256",
            "X-Amz-Credential=AKATESTKEY%2F20251106%2Fauto%2Fs3%2Faws4_request",
            "X-Amz-Date=20251106T120000Z",
            "X-Amz-Expires=300",
            "X-Amz-SignedHeaders=host%3Bx-amz-content-sha256",
            "X-Amz-Signature=",
        ] {
            assert!(url.contains(required), "missing {required} in {url}");
        }
        let signature = url.split("X-Amz-Signature=").next().unwrap_or_default();
        let tail = url
            .rsplit("X-Amz-Signature=")
            .next()
            .unwrap_or_default()
            .split('&')
            .next()
            .unwrap();
        assert!(
            tail.len() == 64 && tail.chars().all(|c| c.is_ascii_hexdigit()),
            "{tail}"
        );
        assert!(!tail.is_empty() && !signature.contains("secretvalue"));
    }

    #[test]
    fn presigned_url_is_deterministic_per_timestamp() {
        let path = "/hastag-media/uploads/a.jpeg";
        let base = context();
        let one = presigned_url(
            "PUT",
            "http://127.0.0.1:9000",
            "127.0.0.1:9000",
            path,
            &base,
            "20251106T120000Z",
            60,
        );
        let same = presigned_url(
            "PUT",
            "http://127.0.0.1:9000",
            "127.0.0.1:9000",
            path,
            &base,
            "20251106T120000Z",
            60,
        );
        let later = presigned_url(
            "PUT",
            "http://127.0.0.1:9000",
            "127.0.0.1:9000",
            path,
            &base,
            "20251106T120001Z",
            60,
        );
        assert_eq!(one, same);
        assert_ne!(one, later);
        assert_ne!(
            one,
            presigned_url(
                "PUT",
                "http://127.0.0.1:9000",
                "127.0.0.1:9000",
                path,
                &SigningContext::new("AKATESTKEY", "differentsecret", "auto"),
                "20251106T120000Z",
                60
            )
        );
    }

    #[test]
    fn signed_request_headers_authorize_the_signed_header_set() {
        let headers = signed_request_headers(
            "GET",
            "127.0.0.1:9000",
            "/hastag-media/public/u1/card.jpeg",
            &[],
            &[("range", "bytes=0-31".to_owned())],
            b"",
            &context(),
            "20251106T120000Z",
        );
        let authorization = headers
            .iter()
            .find(|(name, _)| name == "authorization")
            .map(|(_, value)| value.clone())
            .unwrap();
        assert!(authorization
            .starts_with("AWS4-HMAC-SHA256 Credential=AKATESTKEY/20251106/auto/s3/aws4_request, "));
        assert!(authorization.contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"));
        assert!(authorization.contains("Signature="));
        assert!(headers
            .iter()
            .any(|(name, value)| name == "x-amz-content-sha256"
                && value == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
        assert!(headers
            .iter()
            .any(|(name, value)| name == "x-amz-date" && value == "20251106T120000Z"));
    }

    #[test]
    fn payload_hash_participates_in_the_signature() {
        let small = signed_request_headers(
            "PUT",
            "api.test",
            "/b/k",
            &[],
            &[("content-type", "image/jpeg".into())],
            b"a",
            &context(),
            "20251106T120000Z",
        );
        let big = signed_request_headers(
            "PUT",
            "api.test",
            "/b/k",
            &[],
            &[("content-type", "image/jpeg".into())],
            b"bb",
            &context(),
            "20251106T120000Z",
        );
        assert_ne!(
            small.iter().find(|(n, _)| n == "authorization").unwrap().1,
            big.iter().find(|(n, _)| n == "authorization").unwrap().1
        );
    }

    #[test]
    fn endpoint_splitting_accepts_only_http_schemes() {
        assert_eq!(
            split_endpoint("https://acct.r2.cloudflarestorage.com").unwrap(),
            (
                "https".to_owned(),
                "acct.r2.cloudflarestorage.com".to_owned()
            )
        );
        assert_eq!(
            split_endpoint("http://127.0.0.1:9000/extra").unwrap(),
            ("http".to_owned(), "127.0.0.1:9000".to_owned())
        );
        assert!(split_endpoint("ftp://host").is_err());
        assert!(split_endpoint("nope").is_err());
    }

    #[test]
    fn timestamp_format_matches_the_spec() {
        let stamp = amz_timestamp();
        assert_eq!(stamp.len(), 16);
        assert_eq!(&stamp[8..9], "T");
        assert!(stamp[..8].chars().all(|c| c.is_ascii_digit()));
        assert!(stamp.ends_with('Z'));
    }
}
