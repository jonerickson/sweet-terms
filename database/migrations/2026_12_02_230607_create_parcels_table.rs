use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("parcels", |table| {
            table.id();
            table.integer("number").unique();
            table.integer("building");
            table.integer("door");
            table.string("tier").index();
            table.string("landlord");
            table.integer("market_rent");
            table.timestamps();
        })
        .await
}
