use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("shops", |table| {
            // One bit for each part of the day the shop is staffed: morning, midday, evening, night.
            table.integer("hours").default(15);
        })
        .await
}
