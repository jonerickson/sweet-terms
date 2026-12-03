mod inspire;
mod parcels;
mod sim;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(collect_rent).hourly();
    schedule.call(close_the_day).daily();
}

async fn close_the_day() -> laravel::Result<()> {
    crate::actions::books::close_the_day().await?;
    crate::actions::figures::forget_old_counts().await?;

    Ok(())
}

async fn collect_rent() -> laravel::Result<()> {
    crate::actions::leasing::collect_rent().await?;

    Ok(())
}
