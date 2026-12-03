use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ledger_entries", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("lease_id").nullable().constrained().null_on_delete();
            table.string("reason");
            table.big_integer("amount");
            table.big_integer("balance");
            table.timestamps();

            table.index(["user_id", "id"]);
        })
        .await
}
