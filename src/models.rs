use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct TransferRequest {
    pub request_id: String,
    pub user_id: Uuid,
    pub asset_code: String,
    pub amount: i64,
}

#[derive(Debug, Serialize)]
pub struct BalanceItem {
    pub asset_code: String,
    pub balance: i64,
}

#[derive(Debug, Serialize)]
pub struct BalanceResponse {
    pub user_id: Uuid,
    pub balances: Vec<BalanceItem>,
}

#[derive(Debug, Serialize)]
pub struct TransactionResponse {
    pub transaction_id: Uuid,
    pub request_id: String,
    pub transaction_type: String,
    pub status: String,
    pub user_id: Uuid,
    pub asset_code: String,
    pub amount: i64,
    pub created_at: DateTime<Utc>,
}

