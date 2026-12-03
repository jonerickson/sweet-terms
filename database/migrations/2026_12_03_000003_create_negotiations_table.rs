use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("negotiations", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("parcel_id").constrained().cascade_on_delete();
            table.string("status");
            table.integer("round");
            table.json("offered").nullable();
            table.json("countered");
            table.timestamps();

            table.index(["user_id", "parcel_id", "status"]);
        })
        .await
}
