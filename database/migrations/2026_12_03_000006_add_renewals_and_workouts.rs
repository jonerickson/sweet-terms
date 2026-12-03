use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("leases", |table| {
            table.timestamp("renewed_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.integer("days_in_the_red").default(0);
            table.integer("second_batches").default(0);
        })
        .await
}
