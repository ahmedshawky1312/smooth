//! When the prayers are, from where the sun stands. Nothing here asks the network: a place and a day are enough.
//!
//! The times are the usual ones: the sun 19.5 degrees below the horizon for the first prayer and 17.5 for the last, as
//! Egypt counts them, and the shadow of a thing as long as itself for the afternoon one.

/// The five prayers of a day, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prayer {
    Fajr,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    pub const ALL: [Prayer; 5] = [Prayer::Fajr, Prayer::Dhuhr, Prayer::Asr, Prayer::Maghrib, Prayer::Isha];
}

/// How far below the horizon the sun is when the first prayer and the last one begin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angles {
    pub fajr: f64,
    pub isha: f64,
}

impl Default for Angles {
    fn default() -> Self {
        Self { fajr: 19.5, isha: 17.5 }
    }
}

const DAY: i64 = 86_400;

/// When the five prayers begin on the day `days` days after 1970-01-01, in seconds since then by the clock of UTC.
/// `None` where the sun does not go that far below the horizon, as it does not in a northern summer.
pub fn times(days: i64, lat: f64, lon: f64, angles: Angles) -> [Option<i64>; 5] {
    let (decl, eq) = sun(days);
    // The sun at its highest, in hours of UTC.
    let noon = 12.0 - lon / 15.0 - eq;
    let at = |hours: f64| Some((days as f64 * DAY as f64 + hours * 3600.0).round() as i64);
    let first = swing(angles.fajr, lat, decl).map(|h| noon - h);
    let last = swing(angles.isha, lat, decl).map(|h| noon + h);
    let after = asr(lat, decl).map(|h| noon + h);
    let set = swing(0.833, lat, decl).map(|h| noon + h);
    [first.and_then(at), at(noon), after.and_then(at), set.and_then(at), last.and_then(at)]
}

/// How many hours before or after the highest point the sun is `below` degrees under the horizon. `None` when it never
/// gets there, or never comes up again.
fn swing(below: f64, lat: f64, decl: f64) -> Option<f64> {
    let (l, d) = (lat.to_radians(), decl.to_radians());
    let c = (-below.to_radians().sin() - l.sin() * d.sin()) / (l.cos() * d.cos());
    (c.abs() <= 1.0).then(|| c.acos().to_degrees() / 15.0)
}

/// The afternoon prayer: when a thing stands as long as its own shadow. `None` where the sun does not come that high.
fn asr(lat: f64, decl: f64) -> Option<f64> {
    let high = (1.0 / (1.0 + (lat - decl).to_radians().abs().tan())).atan();
    swing(-high.to_degrees(), lat, decl)
}

/// Where the sun is on that day: how far north or south, in degrees, and how far the sun's own noon is from the noon of
/// the clock, in hours.
fn sun(days: i64) -> (f64, f64) {
    // Enough to be within half a minute: the sun moves slowly enough in a day for the middle of it to do.
    let d = days as f64 + 0.5 + 2_440_587.5 - 2_451_545.0;
    let g = whole(357.529 + 0.985_600_28 * d).to_radians();
    let q = whole(280.459 + 0.985_647_36 * d);
    let l = whole(q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * d).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos()).to_degrees() / 15.0;
    let decl = (e.sin() * l.sin()).asin().to_degrees();
    // Into the half of a day that noon is in: the sun and the clock are never a whole day apart.
    let eq = (q / 15.0 - whole_hours(ra) + 12.0).rem_euclid(24.0) - 12.0;
    (decl, eq)
}

fn whole(degrees: f64) -> f64 {
    degrees - 360.0 * (degrees / 360.0).floor()
}

fn whole_hours(hours: f64) -> f64 {
    hours - 24.0 * (hours / 24.0).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tanta, and the day of the year 2027 began.
    const TANTA: (f64, f64) = (30.7865, 31.0004);
    fn day(y: i32, m: u8, d: u8) -> i64 {
        crate::date::Date::new(y, m, d).days()
    }
    /// The clock of Egypt, which is two hours before UTC in winter and three in summer.
    fn clock(at: Option<i64>, ahead: i64) -> String {
        let s = at.unwrap() + ahead * 3600;
        format!("{:02}:{:02}", s.rem_euclid(DAY) / 3600, s.rem_euclid(3600) / 60)
    }
    fn times_of(d: i64, ahead: i64) -> Vec<String> {
        times(d, TANTA.0, TANTA.1, Angles::default()).map(|t| clock(t, ahead)).to_vec()
    }

    #[test]
    fn a_winter_day_in_tanta() {
        assert_eq!(times_of(day(2027, 1, 1), 2), ["05:20", "11:59", "14:46", "17:05", "18:28"]);
    }
    #[test]
    fn a_summer_day_in_tanta() {
        // Daylight saving puts Egypt three hours ahead in June.
        assert_eq!(times_of(day(2027, 6, 15), 3), ["04:05", "12:56", "16:33", "20:00", "21:34"]);
    }
    #[test]
    fn the_days_go_round() {
        // Every prayer of a day comes after the one before it, all year long.
        for i in 0..365 {
            let t = times(day(2027, 1, 1) + i, TANTA.0, TANTA.1, Angles::default());
            assert!(t.windows(2).all(|w| w[0].zip(w[1]).is_none_or(|(a, b)| a < b)), "day {i}: {t:?}");
        }
    }
    #[test]
    fn the_far_north_has_no_answer_when_the_sun_does_not_go_down_or_come_up() {
        // Midsummer: the sun stays up, so there is no last prayer, and no first one either.
        let midsummer = times(day(2027, 6, 21), 69.65, 18.96, Angles::default());
        assert!(midsummer[3].is_none() && midsummer[0].is_none() && midsummer[4].is_none(), "Tromsø: {midsummer:?}");
        assert!(midsummer[1].is_some());
        // Midwinter: it never comes up, so it never goes down.
        let midwinter = times(day(2027, 12, 21), 69.65, 18.96, Angles::default());
        assert!(midwinter[1].is_some() && midwinter[3].is_none(), "Tromsø: {midwinter:?}");
    }
}
