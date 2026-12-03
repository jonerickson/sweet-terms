use laravel::db::AnyTransaction;

/// Indexes for what is looked up on every page or every hour: a lease's and a player's recent
/// ledger, old counts to forget, a player's shops, and a parcel's last tenant.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("ledger_entries", |table| {
            table.index(["lease_id", "created_at"]);
            table.index(["user_id", "created_at"]);
        })
        .await?;
    tx.schema()
        .alter("footfall_hours", |table| {
            table.index("hour");
        })
        .await?;
    tx.schema()
        .alter("trade_hours", |table| {
            table.index("hour");
        })
        .await?;
    tx.schema()
        .alter("shops", |table| {
            table.index("user_id");
        })
        .await?;
    tx.schema()
        .alter("leases", |table| {
            table.index(["parcel_id", "status"]);
            table.index(["status", "charged_through"]);
        })
        .await
}
