use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // `hour` counts whole hours on the city's own clock, so the hour of the day is it modulo 24.
    tx.schema()
        .create("trade_hours", |table| {
            table.id();
            table.foreign_id("lease_id").constrained().cascade_on_delete();
            table.big_integer("hour");
            table.big_integer("customers");

            table.unique(["lease_id", "hour"]);
        })
        .await?;
    tx.schema()
        .create("footfall_hours", |table| {
            table.id();
            table.big_integer("door");
            table.big_integer("hour");
            table.big_integer("passers");

            table.unique(["door", "hour"]);
        })
        .await?;
    tx.schema()
        .create("surveys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("parcel_id").constrained().cascade_on_delete();
            // The count covers the day that ended at this hour.
            table.big_integer("hour");
            table.timestamps();

            table.unique(["user_id", "parcel_id"]);
        })
        .await
}
