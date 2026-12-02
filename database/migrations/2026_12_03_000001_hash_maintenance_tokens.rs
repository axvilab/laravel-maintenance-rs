use laravel::db::{self, AnyTransaction, col, values};
use sha2::{Digest, Sha256};

/// Bypass tokens are stored as SHA-256 hashes since 0.2.0: rename the column and hash the tokens
/// that 0.1.0 stored as they were.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("maintenance_tokens", |table| {
            table.rename_column("token", "token_hash");
        })
        .await?;

    let tokens: Vec<(i64, String)> = db::table("maintenance_tokens")
        .select(["id", "token_hash"])
        .get()
        .await?;
    for (id, token) in tokens {
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
        db::table("maintenance_tokens")
            .filter(col("id").eq(id))
            .update(values! { token_hash: hash })
            .await?;
    }

    Ok(())
}
