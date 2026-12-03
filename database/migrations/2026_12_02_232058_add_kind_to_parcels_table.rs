use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("parcels", |table| {
            table.string("kind").default("shopfront").index();
        })
        .await
}
