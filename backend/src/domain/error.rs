//! Business/application failures independent of HTTP and persistence frameworks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Invalid,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    Internal,
    Unavailable,
    Timeout,
}

#[derive(Debug, Clone)]
pub struct AppError(pub ErrorKind, pub String);

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}

impl std::error::Error for AppError {}

/// Domain-specific errors capturing business invariants and failure states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    OtpExpired,
    OtpInvalid,
    OtpRateLimited,
    UserNotFound,
    NotificationNotFound,
    StorageError(String),
    MatchingError(String),
    Invalid(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    Internal(String),
    Unavailable(String),
    Timeout(String),
}

impl DomainError {
    pub fn storage(msg: impl std::fmt::Display) -> Self {
        Self::StorageError(msg.to_string())
    }

    pub fn matching(msg: impl std::fmt::Display) -> Self {
        Self::MatchingError(msg.to_string())
    }

    pub fn invalid(msg: impl std::fmt::Display) -> Self {
        Self::Invalid(msg.to_string())
    }

    pub fn unauthorized(msg: impl std::fmt::Display) -> Self {
        Self::Unauthorized(msg.to_string())
    }

    pub fn forbidden(msg: impl std::fmt::Display) -> Self {
        Self::Forbidden(msg.to_string())
    }

    pub fn not_found(msg: impl std::fmt::Display) -> Self {
        Self::NotFound(msg.to_string())
    }

    pub fn internal(msg: impl std::fmt::Display) -> Self {
        Self::Internal(msg.to_string())
    }
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OtpExpired => write!(f, "OTP has expired"),
            Self::OtpInvalid => write!(f, "Invalid OTP code"),
            Self::OtpRateLimited => write!(f, "OTP rate limit exceeded"),
            Self::UserNotFound => write!(f, "User not found"),
            Self::NotificationNotFound => write!(f, "Notification not found"),
            Self::StorageError(msg) => write!(f, "Storage error: {msg}"),
            Self::MatchingError(msg) => write!(f, "Matching error: {msg}"),
            Self::Invalid(msg) => write!(f, "Invalid request: {msg}"),
            Self::Unauthorized(msg) => write!(f, "Unauthorized: {msg}"),
            Self::Forbidden(msg) => write!(f, "Forbidden: {msg}"),
            Self::NotFound(msg) => write!(f, "Not found: {msg}"),
            Self::Conflict(msg) => write!(f, "Conflict: {msg}"),
            Self::Internal(msg) => write!(f, "Internal error: {msg}"),
            Self::Unavailable(msg) => write!(f, "Service unavailable: {msg}"),
            Self::Timeout(msg) => write!(f, "Operation timed out: {msg}"),
        }
    }
}

impl std::error::Error for DomainError {}

impl From<DomainError> for AppError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::OtpExpired => AppError(ErrorKind::Unauthorized, "OTP has expired".into()),
            DomainError::OtpInvalid => AppError(ErrorKind::Unauthorized, "Invalid OTP code".into()),
            DomainError::OtpRateLimited => {
                AppError(ErrorKind::Forbidden, "OTP rate limit exceeded".into())
            }
            DomainError::UserNotFound => AppError(ErrorKind::NotFound, "User not found".into()),
            DomainError::NotificationNotFound => {
                AppError(ErrorKind::NotFound, "Notification not found".into())
            }
            DomainError::StorageError(msg) => {
                AppError(ErrorKind::Internal, format!("Storage error: {msg}"))
            }
            DomainError::MatchingError(msg) => {
                AppError(ErrorKind::Internal, format!("Matching error: {msg}"))
            }
            DomainError::Invalid(msg) => AppError(ErrorKind::Invalid, msg),
            DomainError::Unauthorized(msg) => AppError(ErrorKind::Unauthorized, msg),
            DomainError::Forbidden(msg) => AppError(ErrorKind::Forbidden, msg),
            DomainError::NotFound(msg) => AppError(ErrorKind::NotFound, msg),
            DomainError::Conflict(msg) => AppError(ErrorKind::Conflict, msg),
            DomainError::Internal(msg) => AppError(ErrorKind::Internal, msg),
            DomainError::Unavailable(msg) => AppError(ErrorKind::Unavailable, msg),
            DomainError::Timeout(msg) => AppError(ErrorKind::Timeout, msg),
        }
    }
}

impl From<AppError> for DomainError {
    fn from(err: AppError) -> Self {
        match err.0 {
            ErrorKind::Invalid => DomainError::Invalid(err.1),
            ErrorKind::Unauthorized => DomainError::Unauthorized(err.1),
            ErrorKind::Forbidden => DomainError::Forbidden(err.1),
            ErrorKind::NotFound => DomainError::NotFound(err.1),
            ErrorKind::Conflict => DomainError::Conflict(err.1),
            ErrorKind::Internal => DomainError::Internal(err.1),
            ErrorKind::Unavailable => DomainError::Unavailable(err.1),
            ErrorKind::Timeout => DomainError::Timeout(err.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_domain_error_display() {
        assert_eq!(DomainError::OtpExpired.to_string(), "OTP has expired");
        assert_eq!(DomainError::OtpInvalid.to_string(), "Invalid OTP code");
        assert_eq!(
            DomainError::OtpRateLimited.to_string(),
            "OTP rate limit exceeded"
        );
        assert_eq!(DomainError::UserNotFound.to_string(), "User not found");
        assert_eq!(
            DomainError::NotificationNotFound.to_string(),
            "Notification not found"
        );
        assert_eq!(
            DomainError::storage("disk full").to_string(),
            "Storage error: disk full"
        );
        assert_eq!(
            DomainError::matching("embedding failed").to_string(),
            "Matching error: embedding failed"
        );
    }

    #[test]
    fn test_domain_to_app_error_conversion() {
        let app_err: AppError = DomainError::OtpExpired.into();
        assert_eq!(app_err.0, ErrorKind::Unauthorized);

        let app_err: AppError = DomainError::OtpRateLimited.into();
        assert_eq!(app_err.0, ErrorKind::Forbidden);

        let app_err: AppError = DomainError::UserNotFound.into();
        assert_eq!(app_err.0, ErrorKind::NotFound);

        let app_err: AppError = DomainError::storage("db failure").into();
        assert_eq!(app_err.0, ErrorKind::Internal);
        assert!(app_err.1.contains("Storage error: db failure"));
    }

    #[test]
    fn test_app_to_domain_error_conversion() {
        let app_err = AppError(ErrorKind::Invalid, "bad phone".into());
        let domain_err: DomainError = app_err.into();
        assert_eq!(domain_err, DomainError::Invalid("bad phone".into()));
    }
}
