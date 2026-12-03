use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("leases", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("parcel_id").constrained().cascade_on_delete();
            // The parcel again while the lease runs and null once it has ended, so that the
            // database itself refuses a second tenant.
            table.big_integer("occupied_parcel_id").nullable().unique();
            table.string("status").index();
            table.json("terms");
            table.big_integer("deposit");
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.timestamp("charged_through");
            table.timestamp("renew_by").nullable();
            table.timestamps();

            table.index(["user_id", "status"]);
        })
        .await
}
