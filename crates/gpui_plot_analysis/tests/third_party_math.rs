//! Smoke tests for the math and geometry dependencies declared at the workspace root.

use faer::mat;
use jord::ellipsoidal::Ellipsoid;
use jord::{GeocentricPosition, GeodeticPosition, Length, NVector, PositionVector, Surface};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use sguaba::Coordinate;
use sguaba::systems::{Ecef, Wgs84};
use statrs::distribution::{Continuous, ContinuousCDF, Normal};
use uom::si::f64::{Angle, Length as UomLength};
use uom::si::{angle::degree, length::meter};

#[test]
fn jord_geodetic_to_geocentric_conversion_works() {
    let geodetic = GeodeticPosition::new(
        NVector::from_lat_long_degrees(1.0, 2.0),
        Length::from_metres(3.0),
    );

    let geocentric = Ellipsoid::WGS84.geodetic_to_geocentric_position(geodetic);

    assert_eq!(
        GeocentricPosition::from_metres(6_373_290.277, 222_560.201, 110_568.827),
        geocentric.round_mm(),
    );
}

#[test]
fn sguaba_wgs84_to_ecef_round_trip_works() {
    let wgs84 = Wgs84::builder()
        .latitude(Angle::new::<degree>(12.0))
        .expect("latitude is in [-90, 90]")
        .longitude(Angle::new::<degree>(30.0))
        .altitude(UomLength::new::<meter>(1000.0))
        .build();

    let ecef = Coordinate::<Ecef>::from_wgs84(&wgs84);
    let round_trip = ecef.to_wgs84();

    assert!((round_trip.latitude().get::<degree>() - 12.0).abs() < 1e-7);
    assert!((round_trip.longitude().get::<degree>() - 30.0).abs() < 1e-7);
    assert!((round_trip.altitude().get::<meter>() - 1000.0).abs() < 1e-3);
}

#[test]
fn rustfft_forward_fft_works() {
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(4);
    let mut buffer = vec![Complex::new(1.0, 0.0); 4];

    fft.process(&mut buffer);

    assert!((buffer[0].re - 4.0).abs() < 1e-12);
    assert!(buffer[0].im.abs() < 1e-12);
    assert!(buffer[1].norm() < 1e-12);
    assert!(buffer[2].norm() < 1e-12);
    assert!(buffer[3].norm() < 1e-12);
}

#[test]
fn statrs_normal_distribution_works() {
    let normal = Normal::new(0.0, 1.0).expect("valid normal distribution");

    assert!((normal.cdf(0.0) - 0.5).abs() < 1e-12);
    assert!((normal.pdf(0.0) - 1.0 / (2.0 * std::f64::consts::PI).sqrt()).abs() < 1e-12);
}

#[test]
fn faer_matrix_multiplication_works() {
    let left = mat![[1.0_f64, 2.0], [3.0, 4.0]];
    let right = mat![[5.0_f64, 6.0], [7.0, 8.0]];

    let product = &left * &right;

    assert!((product[(0, 0)] - 19.0).abs() < 1e-12);
    assert!((product[(0, 1)] - 22.0).abs() < 1e-12);
    assert!((product[(1, 0)] - 43.0).abs() < 1e-12);
    assert!((product[(1, 1)] - 50.0).abs() < 1e-12);
}
