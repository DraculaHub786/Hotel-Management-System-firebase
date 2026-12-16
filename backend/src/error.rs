use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Map, Value};

pub fn api_success<T: Serialize>(data: T) -> (StatusCode, Json<Value>) {
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "data": data
        })),
    )
}

pub fn api_success_with_status<T: Serialize>(status: StatusCode, data: T) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "ok": true,
            "data": data
        })),
    )
}

pub fn api_error(status: StatusCode, message: impl Into<String>) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "ok": false,
            "errors": {},
            "message": message.into()
        })),
    )
}

pub fn api_error_fields(
    status: StatusCode,
    message: impl Into<String>,
    errors: Map<String, Value>,
) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "ok": false,
            "errors": errors,
            "message": message.into()
        })),
    )
}

pub fn permission_denied(message: Option<&str>) -> (StatusCode, Json<Value>) {
    let msg = message.unwrap_or("You do not have permission to perform this action.");
    api_error(StatusCode::FORBIDDEN, msg)
}

#[derive(Debug)]
pub struct AppError {
    pub status: StatusCode,
    pub message: String,
    pub errors: Option<Map<String, Value>>,
}

impl AppError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn unprocessable(msg: impl Into<String>, errors: Map<String, Value>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: msg.into(),
            errors: Some(errors),
        }
    }

    pub fn too_many_requests(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
            errors: None,
        }
    }

    pub fn service_unavailable(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: msg.into(),
            errors: None,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let errs = self.errors.unwrap_or_default();
        (
            self.status,
            Json(json!({
                "ok": false,
                "errors": errs,
                "message": self.message
            })),
        )
            .into_response()
    }
}

pub type ApiResult = Result<(StatusCode, Json<Value>), AppError>;
