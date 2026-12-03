use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shops", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("lease_id").constrained().cascade_on_delete();
            table.foreign_id("parcel_id").constrained().cascade_on_delete();
            // The simulation knows a shop by its parcel's number, and reports customers by it.
            table.big_integer("parcel_number").unique();
            table.string("concept");
            table.string("price");
            table.big_integer("visits").default(0);
            table.big_integer("served").default(0);
            table.timestamps();

            table.unique(["lease_id"]);
        })
        .await
}
