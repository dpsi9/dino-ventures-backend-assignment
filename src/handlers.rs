use actix_web::{
    http::StatusCode,
    web::{self, Json, Path},
    HttpResponse, ResponseError,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::db::{execute_transfer, fetch_transaction, get_user_balances, TransactionType};
use crate::models::{BalanceResponse, TransactionResponse, TransferRequest};

pub async fn health() -> HttpResponse {
    HttpResponse::Ok().body("ok")
}

pub async fn get_balances(
    pool: web::Data<PgPool>,
    user_id: Path<Uuid>,
) -> Result<Json<BalanceResponse>, ApiError> {
    let response = get_user_balances(pool.get_ref(), user_id.into_inner())
        .await
        .map_err(ApiError::from)?;
    Ok(Json(response))
}

pub async fn get_transaction(
    pool: web::Data<PgPool>,
    transaction_id: Path<Uuid>,
) -> Result<Json<TransactionResponse>, ApiError> {
    let response = fetch_transaction(pool.get_ref(), transaction_id.into_inner())
        .await
        .map_err(ApiError::from)?;
    Ok(Json(response))
}

pub async fn topup(
    pool: web::Data<PgPool>,
    Json(payload): Json<TransferRequest>,
) -> Result<Json<TransactionResponse>, ApiError> {
    let response = execute_transfer(
        pool.get_ref(),
        TransactionType::TopUp,
        &payload.request_id,
        payload.user_id,
        &payload.asset_code,
        payload.amount,
    )
    .await
    .map_err(ApiError::from)?;

    Ok(Json(response))
}

pub async fn bonus(
    pool: web::Data<PgPool>,
    Json(payload): Json<TransferRequest>,
) -> Result<Json<TransactionResponse>, ApiError> {
    let response = execute_transfer(
        pool.get_ref(),
        TransactionType::Bonus,
        &payload.request_id,
        payload.user_id,
        &payload.asset_code,
        payload.amount,
    )
    .await
    .map_err(ApiError::from)?;

    Ok(Json(response))
}

pub async fn spend(
    pool: web::Data<PgPool>,
    Json(payload): Json<TransferRequest>,
) -> Result<Json<TransactionResponse>, ApiError> {
    let response = execute_transfer(
        pool.get_ref(),
        TransactionType::Spend,
        &payload.request_id,
        payload.user_id,
        &payload.asset_code,
        payload.amount,
    )
    .await
    .map_err(ApiError::from)?;

    Ok(Json(response))
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        let message = err.to_string();
        let status = if message.contains("not found") {
            StatusCode::NOT_FOUND
        } else if message.contains("insufficient") {
            StatusCode::CONFLICT
        } else if message.contains("amount must be positive") {
            StatusCode::BAD_REQUEST
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };

        Self { status, message }
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        self.status
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status).json(serde_json::json!({
            "error": self.message,
        }))
    }
}

