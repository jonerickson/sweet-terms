use app::models::{Kind, Parcel, Tier};
use city_sim::{City, CityConfig, Skyline};
use laravel::testing::prelude::*;

fn small_skyline() -> Skyline {
    Skyline::generate(&City::generate(CityConfig::small(4)))
}

#[laravel::test]
async fn surveying_a_city_records_its_parcels(_app: Application) -> laravel::Result<()> {
    let skyline = small_skyline();
    assert!(!skyline.parcels.is_empty());

    let surveyed = Parcel::survey(4, &skyline).await?;

    let parcels = Parcel::query().order_by(Parcel::number.asc()).get().await?;
    assert_eq!(surveyed, parcels.len());
    assert_eq!(parcels.len(), skyline.parcels.len());
    for (parcel, surveyed) in parcels.iter().zip(&skyline.parcels) {
        assert_eq!(parcel.building, i64::from(surveyed.building));
        assert_eq!(parcel.door, i64::from(surveyed.door));
        assert_eq!(parcel.tier, Tier::from(surveyed.tier));
        assert_eq!(parcel.kind, Kind::from(surveyed.kind));
        assert!(parcel.market_rent % 5 == 0 && parcel.market_rent > 0);
    }

    Ok(())
}

#[laravel::test]
async fn surveying_twice_changes_nothing(_app: Application) -> laravel::Result<()> {
    let skyline = small_skyline();

    Parcel::survey(4, &skyline).await?;
    let first = Parcel::query().order_by(Parcel::number.asc()).get().await?;
    Parcel::survey(4, &skyline).await?;
    let second = Parcel::query().order_by(Parcel::number.asc()).get().await?;

    assert_eq!(first.len(), second.len());
    for (before, after) in first.iter().zip(&second) {
        assert_eq!((before.id, before.market_rent), (after.id, after.market_rent));
    }

    Ok(())
}

#[laravel::test]
async fn a_new_survey_forgets_parcels_the_city_no_longer_has(_app: Application) -> laravel::Result<()> {
    let mut skyline = small_skyline();
    Parcel::survey(4, &skyline).await?;

    skyline.parcels.truncate(3);
    Parcel::survey(4, &skyline).await?;

    assert_eq!(Parcel::query().count().await?, 3);

    Ok(())
}
