INSERT INTO assets (code, name)
VALUES
    ('GOLD', 'Gold Coins'),
    ('DIAMOND', 'Diamonds'),
    ('POINTS', 'Loyalty Points')
ON CONFLICT (code) DO NOTHING;

INSERT INTO system_accounts (name)
VALUES
    ('treasury'),
    ('revenue')
ON CONFLICT (name) DO NOTHING;

INSERT INTO users (email)
VALUES
    ('alice@example.com'),
    ('bob@example.com')
ON CONFLICT (email) DO NOTHING;

WITH asset_lookup AS (
    SELECT id, code FROM assets
),
system_lookup AS (
    SELECT id, name FROM system_accounts
),
user_lookup AS (
    SELECT id, email FROM users
)
INSERT INTO accounts (owner_type, owner_id, asset_id, balance)
SELECT 'system', s.id, a.id,
       CASE
           WHEN s.name = 'treasury' AND a.code = 'GOLD' THEN 1000000
           WHEN s.name = 'treasury' AND a.code = 'DIAMOND' THEN 500000
           WHEN s.name = 'treasury' AND a.code = 'POINTS' THEN 2000000
           ELSE 0
       END
FROM system_lookup s
JOIN asset_lookup a ON TRUE
ON CONFLICT (owner_type, owner_id, asset_id) DO NOTHING;

WITH asset_lookup AS (
    SELECT id, code FROM assets
),
user_lookup AS (
    SELECT id, email FROM users
)
INSERT INTO accounts (owner_type, owner_id, asset_id, balance)
SELECT 'user', u.id, a.id,
       CASE
           WHEN u.email = 'alice@example.com' AND a.code = 'GOLD' THEN 1000
           WHEN u.email = 'alice@example.com' AND a.code = 'DIAMOND' THEN 50
           WHEN u.email = 'alice@example.com' AND a.code = 'POINTS' THEN 2000
           WHEN u.email = 'bob@example.com' AND a.code = 'GOLD' THEN 500
           WHEN u.email = 'bob@example.com' AND a.code = 'DIAMOND' THEN 20
           WHEN u.email = 'bob@example.com' AND a.code = 'POINTS' THEN 1000
           ELSE 0
       END
FROM user_lookup u
JOIN asset_lookup a ON TRUE
ON CONFLICT (owner_type, owner_id, asset_id) DO NOTHING;

