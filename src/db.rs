use crate::models::{BalanceItem, BalanceResponse, TransactionResponse};
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum TransactionType {
    TopUp,
    Bonus,
    Spend,
}

impl TransactionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TransactionType::TopUp => "topup",
            TransactionType::Bonus => "bonus",
            TransactionType::Spend => "spend",
        }
    }

    pub fn system_account_name(&self) -> &'static str {
        match self {
            TransactionType::TopUp | TransactionType::Bonus => "treasury",
            TransactionType::Spend => "revenue",
        }
    }
}

pub async fn get_user_balances(pool: &PgPool, user_id: Uuid) -> Result<BalanceResponse> {
    let rows = sqlx::query(
        r#"
        SELECT a.code as asset_code, acc.balance
        FROM accounts acc
        JOIN assets a ON a.id = acc.asset_id
        WHERE acc.owner_type = 'user' AND acc.owner_id = $1
        ORDER BY a.code
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .context("fetch balances")?;

    let balances = rows
        .into_iter()
        .map(|row| BalanceItem {
            asset_code: row.get("asset_code"),
            balance: row.get("balance"),
        })
        .collect();

    Ok(BalanceResponse { user_id, balances })
}

pub async fn fetch_transaction(pool: &PgPool, transaction_id: Uuid) -> Result<TransactionResponse> {
    let row = sqlx::query(
        r#"
        SELECT id, request_id, type as transaction_type, status, user_id, asset_code, amount, created_at
        FROM transactions
        WHERE id = $1
        "#,
    )
    .bind(transaction_id)
    .fetch_one(pool)
    .await
    .context("fetch transaction")?;

    Ok(TransactionResponse {
        transaction_id: row.get("id"),
        request_id: row.get("request_id"),
        transaction_type: row.get("transaction_type"),
        status: row.get("status"),
        user_id: row.get("user_id"),
        asset_code: row.get("asset_code"),
        amount: row.get("amount"),
        created_at: row.get("created_at"),
    })
}

pub async fn execute_transfer(
    pool: &PgPool,
    tx_type: TransactionType,
    request_id: &str,
    user_id: Uuid,
    asset_code: &str,
    amount: i64,
) -> Result<TransactionResponse> {
    if amount <= 0 {
        return Err(anyhow!("amount must be positive"));
    }

    let mut transaction = pool.begin().await.context("begin transaction")?;

    if let Some(existing) = find_existing_transaction(&mut transaction, tx_type, request_id).await? {
        transaction.commit().await.ok();
        return Ok(existing);
    }

    let user_account_id = fetch_user_account_id(&mut transaction, user_id, asset_code).await?;
    let system_account_id =
        fetch_system_account_id(&mut transaction, tx_type.system_account_name(), asset_code).await?;

    let (from_account, to_account) = match tx_type {
        TransactionType::TopUp | TransactionType::Bonus => (system_account_id, user_account_id),
        TransactionType::Spend => (user_account_id, system_account_id),
    };

    let transaction_id = Uuid::new_v4();
    let created_at = Utc::now();

    let inserted = sqlx::query(
        r#"
        INSERT INTO transactions (id, request_id, type, status, user_id, asset_code, amount, created_at)
        VALUES ($1, $2, $3, 'posted', $4, $5, $6, $7)
        ON CONFLICT (request_id, type) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(transaction_id)
    .bind(request_id)
    .bind(tx_type.as_str())
    .bind(user_id)
    .bind(asset_code)
    .bind(amount)
    .bind(created_at)
    .fetch_optional(&mut *transaction)
    .await
    .context("insert transaction")?;

    if inserted.is_none() {
        let existing = find_existing_transaction(&mut transaction, tx_type, request_id)
            .await?
            .ok_or_else(|| anyhow!("idempotency conflict without existing transaction"))?;
        transaction.commit().await.ok();
        return Ok(existing);
    }

    lock_accounts(&mut transaction, &[from_account, to_account]).await?;
    ensure_sufficient_funds(&mut transaction, from_account, amount).await?;

    insert_ledger_entry(&mut transaction, transaction_id, from_account, "debit", amount).await?;
    insert_ledger_entry(&mut transaction, transaction_id, to_account, "credit", amount).await?;

    apply_balance_delta(&mut transaction, from_account, -amount).await?;
    apply_balance_delta(&mut transaction, to_account, amount).await?;

    transaction.commit().await.context("commit transaction")?;

    Ok(TransactionResponse {
        transaction_id,
        request_id: request_id.to_string(),
        transaction_type: tx_type.as_str().to_string(),
        status: "posted".to_string(),
        user_id,
        asset_code: asset_code.to_string(),
        amount,
        created_at,
    })
}

async fn find_existing_transaction(
    transaction: &mut Transaction<'_, Postgres>,
    tx_type: TransactionType,
    request_id: &str,
) -> Result<Option<TransactionResponse>> {
    let row = sqlx::query(
        r#"
        SELECT id, request_id, type as transaction_type, status, user_id, asset_code, amount, created_at
        FROM transactions
        WHERE request_id = $1 AND type = $2
        "#,
    )
    .bind(request_id)
    .bind(tx_type.as_str())
    .fetch_optional(&mut **transaction)
    .await
    .context("find existing transaction")?;

    Ok(row.map(|row| TransactionResponse {
        transaction_id: row.get("id"),
        request_id: row.get("request_id"),
        transaction_type: row.get("transaction_type"),
        status: row.get("status"),
        user_id: row.get("user_id"),
        asset_code: row.get("asset_code"),
        amount: row.get("amount"),
        created_at: row.get("created_at"),
    }))
}

async fn fetch_user_account_id(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    asset_code: &str,
) -> Result<Uuid> {
    let row = sqlx::query(
        r#"
        SELECT acc.id
        FROM accounts acc
        JOIN assets a ON a.id = acc.asset_id
        WHERE acc.owner_type = 'user' AND acc.owner_id = $1 AND a.code = $2
        "#,
    )
    .bind(user_id)
    .bind(asset_code)
    .fetch_optional(&mut **transaction)
    .await
    .context("fetch user account")?;

    row.map(|row| row.get("id"))
        .ok_or_else(|| anyhow!("user account not found"))
}

async fn fetch_system_account_id(
    transaction: &mut Transaction<'_, Postgres>,
    system_name: &str,
    asset_code: &str,
) -> Result<Uuid> {
    let row = sqlx::query(
        r#"
        SELECT acc.id
        FROM accounts acc
        JOIN assets a ON a.id = acc.asset_id
        JOIN system_accounts sa ON sa.id = acc.owner_id
        WHERE acc.owner_type = 'system' AND sa.name = $1 AND a.code = $2
        "#,
    )
    .bind(system_name)
    .bind(asset_code)
    .fetch_optional(&mut **transaction)
    .await
    .context("fetch system account")?;

    row.map(|row| row.get("id"))
        .ok_or_else(|| anyhow!("system account not found"))
}

async fn lock_accounts(transaction: &mut Transaction<'_, Postgres>, account_ids: &[Uuid]) -> Result<()> {
    let mut ids = account_ids.to_vec();
    ids.sort();

    sqlx::query(
        r#"
        SELECT id
        FROM accounts
        WHERE id = ANY($1)
        ORDER BY id
        FOR UPDATE
        "#,
    )
    .bind(&ids)
    .fetch_all(&mut **transaction)
    .await
    .context("lock accounts")?;

    Ok(())
}

async fn ensure_sufficient_funds(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
    amount: i64,
) -> Result<()> {
    let row = sqlx::query(
        r#"
        SELECT balance
        FROM accounts
        WHERE id = $1
        "#,
    )
    .bind(account_id)
    .fetch_one(&mut **transaction)
    .await
    .context("check balance")?;

    let balance: i64 = row.get("balance");
    if balance < amount {
        return Err(anyhow!("insufficient funds"));
    }

    Ok(())
}

async fn insert_ledger_entry(
    transaction: &mut Transaction<'_, Postgres>,
    transaction_id: Uuid,
    account_id: Uuid,
    direction: &str,
    amount: i64,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO ledger_entries (id, transaction_id, account_id, direction, amount, created_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(transaction_id)
    .bind(account_id)
    .bind(direction)
    .bind(amount)
    .bind(Utc::now())
    .execute(&mut **transaction)
    .await
    .context("insert ledger entry")?;

    Ok(())
}

async fn apply_balance_delta(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
    delta: i64,
) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE accounts
        SET balance = balance + $1
        WHERE id = $2
        "#,
    )
    .bind(delta)
    .bind(account_id)
    .execute(&mut **transaction)
    .await
    .context("apply balance delta")?;

    Ok(())
}

