# Dino Ventures Wallet Service

Small wallet + ledger service (Rust + Postgres).

## What it does
- Keeps balances for users and system accounts.
- Writes every transfer to a ledger.
- Safe for retries (idempotent).
- Uses DB locks to avoid race issues.

## Run with Docker
1. `docker compose up --build`
2. API at `http://localhost:8080`

## Run without Docker
1. Start Postgres and create a database `wallet`.
2. Apply schema and seed:
   - `psql -d wallet -f db/schema.sql`
   - `psql -d wallet -f db/seed.sql`
3. Set env:
   - `DATABASE_URL=postgres://postgres:postgres@localhost:5432/wallet`
   - `SERVER_ADDR=0.0.0.0:8080`
4. Run:
   - `cargo run`

## Seed Data
- Assets: `GOLD`, `DIAMOND`, `POINTS`
- System accounts: `treasury`, `revenue`
- Users: `alice@example.com`, `bob@example.com`

## API
Health:
```
GET /v1/health
```

Balances:
```
GET /v1/wallets/{user_id}/balances
```

Topup:
```
POST /v1/transactions/topup
{
  "request_id": "topup-001",
  "user_id": "uuid",
  "asset_code": "GOLD",
  "amount": 100
}
```

Bonus:
```
POST /v1/transactions/bonus
{
  "request_id": "bonus-001",
  "user_id": "uuid",
  "asset_code": "POINTS",
  "amount": 25
}
```

Spend:
```
POST /v1/transactions/spend
{
  "request_id": "spend-001",
  "user_id": "uuid",
  "asset_code": "GOLD",
  "amount": 30
}
```

Transaction by id:
```
GET /v1/transactions/{transaction_id}
```

## Tech choice
- Rust for speed and safety.
- Actix-web for async HTTP.
- Postgres for ACID transactions.

## Concurrency
- One SQL transaction per transfer.
- `FOR UPDATE` locks in sorted order.
- Balance check happens after lock.

## 1000+ users
- Connection pool + short transactions.
- Safe retries.
- Ledger makes audits easy.

## Idempotency
- Unique `(request_id, type)` in `transactions`.
- Duplicate calls return the old transaction.
