//! Which rooms of a house have a light on: a share of them while anyone is
//! at home and awake, or by the hour alone in a house nobody is registered
//! in. A function of the house, who is in it, the hour and the sun, so a
//! frame may ask at any time and nothing of it is state.

use crate::residents::unit;

/// Rooms told apart: a house's further ones go with the first again.
pub const ROOMS: u32 = 24;
/// The hour where no clock runs.
pub const EVENING: f32 = 21.0;
/// Hours either way that people differ from the town's bedtime and waking.
const LATE: f32 = 1.0;
const EARLY: f32 = 0.75;
/// The height of the sun (its direction's y) the first puts a light on at,
/// and the last.
pub const DUSK: [f32; 2] = [0.03, -0.1];

/// When a town sleeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nights {
    /// The hours people go to bed and get up around.
    pub sleep: f32,
    pub wake: f32,
    /// The share of rooms lit in a house someone is up in, beside their own,
    /// or nobody is registered in.
    pub share: f32,
}

/// Whether the person `seed` is up at `hour`.
pub fn up(seed: u64, hour: f32, n: &Nights) -> bool {
    let off = |what, most: f32| (unit(seed, what, 0) * 2.0 - 1.0) * most;
    let wake = n.wake + off(8, EARLY);
    let day = (n.sleep + off(9, LATE) - wake).rem_euclid(24.0);
    (hour - wake).rem_euclid(24.0) < day
}

/// The lit rooms of the house `seed` with `rooms` rooms, a bit each.
/// `home`: the seeds of those in it and awake ([`up`]), `None` where nobody is
/// registered.
/// `sun`: the height of the sun, its direction's y.
pub fn lit(seed: u64, rooms: u32, home: Option<&[u64]>, hour: f32, sun: f32, n: &Nights) -> u32 {
    let rooms = rooms.min(ROOMS);
    if rooms == 0 || sun >= DUSK[0] {
        return 0;
    }
    let shared = |up: &dyn Fn(u32) -> bool| {
        (0..rooms)
            .filter(|r| unit(seed, 13, *r) < n.share && up(*r))
            .fold(0, |all, r| all | 1 << r)
    };
    let used = match home {
        Some([]) => 0,
        // Each one's own room, beside those a house lived in has lit.
        Some(home) => home.iter().fold(shared(&|_| true), |all, p| {
            all | 1 << ((unit(*p, 10, 0) * rooms as f32) as u32 % rooms)
        }),
        None => shared(&|r| up(seed ^ u64::from(r + 1) << 40, hour, n)),
    };
    (0..rooms)
        .filter(|r| sun < DUSK[0] + (DUSK[1] - DUSK[0]) * unit(seed, 14, *r))
        .fold(0, |all, r| all | used & 1 << r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOWN: Nights = Nights {
        sleep: 23.5,
        wake: 6.5,
        share: 0.4,
    };
    const NIGHT: f32 = -0.5;

    #[test]
    fn a_home_is_lit_while_someone_there_is_awake() {
        let at = |home: &[u64], hour| {
            let awake: Vec<u64> = (home.iter().copied())
                .filter(|p| up(*p, hour, &TOWN))
                .collect();
            lit(7, 6, Some(&awake), hour, NIGHT, &TOWN)
        };
        for p in 0..500u64 {
            assert_ne!(at(&[p], 21.0), 0, "{p} sits in the dark");
            // Past midnight is the same night.
            assert_eq!(at(&[p], 0.6), 0, "{p} is up at half past twelve");
            assert_eq!(at(&[p], 3.0), 0, "{p} is up at three");
            assert_ne!(at(&[p], 7.3), 0, "{p} is not up by seven");
        }
        assert_eq!(at(&[], 21.0), 0, "nobody is at home");
        // The house is dark once the last of them sleeps, not the first.
        let asleep = |p: &u64| at(&[*p], 23.5) == 0;
        let (first, last) = (
            (0..99).find(asleep).unwrap(),
            (0..99).find(|p| !asleep(p)).unwrap(),
        );
        assert_ne!(at(&[first, last], 23.5), 0);
    }

    #[test]
    fn a_house_without_people_has_its_share_of_lights() {
        let of = |share, hour, sun| {
            let n = Nights { share, ..TOWN };
            let on = |s| lit(s, 10, None, hour, sun, &n).count_ones();
            (0..1000u64).map(on).sum::<u32>() as f32 / 10_000.0
        };
        assert!((of(0.4, 21.0, NIGHT) - 0.4).abs() < 0.02);
        assert!((of(0.15, 21.0, NIGHT) - 0.15).abs() < 0.02);
        assert_eq!(of(0.0, 21.0, NIGHT), 0.0);
        assert_eq!(of(1.0, 21.0, NIGHT), 1.0);
        assert_eq!(of(1.0, 3.0, NIGHT), 0.0);
        // One after the other as the sun sets, and none by day.
        assert_eq!(of(1.0, 18.0, 0.03), 0.0);
        let half = of(1.0, 18.0, -0.035);
        assert!((half - 0.5).abs() < 0.03, "{half}");
    }

    #[test]
    fn a_town_may_sleep_by_day_and_a_house_have_many_rooms() {
        let owls = Nights {
            sleep: 8.0,
            wake: 18.0,
            share: 1.0,
        };
        assert_ne!(lit(1, 5, None, 3.0, NIGHT, &owls), 0);
        assert_eq!(lit(1, 5, None, 12.0, NIGHT, &owls), 0);
        assert_eq!(lit(1, 90, None, 3.0, NIGHT, &owls), (1 << ROOMS) - 1);
        assert_eq!(lit(1, 0, None, 3.0, NIGHT, &owls), 0);
    }
}
