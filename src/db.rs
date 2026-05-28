use rusqlite::{params, Connection};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
}

pub struct AccountsDb {
    conn: Connection,
}

impl AccountsDb {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init()?;
        Ok(db)
    }

    fn init(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS accounts (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL
            )",
            [],
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM accounts ORDER BY created_at ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(Account {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        let mut accounts = Vec::new();
        for account in rows {
            accounts.push(account?);
        }
        Ok(accounts)
    }

    pub fn find_by_id_or_name(&self, value: &str) -> Result<Option<Account>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name FROM accounts WHERE id = ?1 OR name = ?2 LIMIT 1",
        )?;
        let mut rows = stmt.query(params![value, value])?;
        if let Some(row) = rows.next()? {
            Ok(Some(Account {
                id: row.get(0)?,
                name: row.get(1)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn first_account(&self) -> Result<Option<Account>, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM accounts ORDER BY created_at ASC LIMIT 1")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            Ok(Some(Account {
                id: row.get(0)?,
                name: row.get(1)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn create_account(&self, name: &str) -> Result<Account, rusqlite::Error> {
        let id = generate_account_id(name);
        let created_at = current_timestamp();
        self.conn.execute(
            "INSERT INTO accounts (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![id, name, created_at],
        )?;
        Ok(Account {
            id,
            name: name.to_string(),
        })
    }
}

fn generate_account_id(name: &str) -> String {
    let slug: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect();
    let base = if slug.is_empty() { "account" } else { slug.as_str() };
    format!("{}-{}", base, current_timestamp())
}

fn current_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}
