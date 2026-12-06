//! Estimation of the remaining time (ETA).

use crate::text::write_decimal;
use core::fmt;
use core::time::Duration;

/// The state of the ETA estimation of a [`ProgressBar`](crate::pb::ProgressBar).
///
/// The speed is an exponential moving average of the progress over time, updated at most once per
/// update period.
///
/// It is computed in `f32`: many microcontrollers have a single-precision FPU, or no FPU at all,
/// and `f32` is precise enough for an estimate.
pub struct EtaData {
    smoothing_factor: f32,
    last_progress: usize,
    last_time: Duration,
    /// Items per second, `None` until it has been measured once.
    speed: Option<f32>,
}

impl EtaData {
    pub(crate) fn new(smoothing_factor: f32, now: Duration) -> Self {
        EtaData {
            smoothing_factor,
            last_progress: 0,
            last_time: now,
            speed: None,
        }
    }

    /// Restarts the estimation from `progress`, forgetting the measured speed.
    pub(crate) fn reset(&mut self, progress: usize, now: Duration) {
        self.last_progress = progress;
        self.last_time = now;
        self.speed = None;
    }

    /// Records that the progress increased to `progress` at time `now`.
    ///
    /// The speed is updated only if at least `update_period` elapsed since its last update.
    pub(crate) fn update(&mut self, progress: usize, now: Duration, update_period: Duration) {
        let delta_time = now.saturating_sub(self.last_time);

        // Only update EMA if a meaningful time window has elapsed
        // (and some time elapsed at all, a coarse clock could otherwise give an infinite speed)
        if delta_time >= update_period && !delta_time.is_zero() {
            let delta_progress = (progress - self.last_progress) as f32;
            let instant_speed = delta_progress / delta_time.as_secs_f32();
            self.speed = Some(match self.speed {
                None => instant_speed,
                Some(speed) => self.smoothing_factor * instant_speed + (1.0 - self.smoothing_factor) * speed,
            });
            self.last_progress = progress;
            self.last_time = now;
        }
    }

    /// The estimated remaining time, if it is known and the progress isn't complete.
    pub(crate) fn remaining(&self, progress: usize, max: usize) -> Option<Remaining> {
        let speed = self.speed.filter(|&speed| speed > 0.0)?;
        if progress >= max {
            return None;
        }
        let remaining_progress = max.saturating_sub(progress) as f32;
        Some(Remaining(remaining_progress / speed))
    }
}

/// A remaining time in seconds, displayed in a human-readable unit (`3000ms`, `18s`, `5 minutes`...).
pub(crate) struct Remaining(f32);

impl Remaining {
    /// Writes the remaining time: in milliseconds up to 3 seconds, then rounded up to seconds up to
    /// 110 seconds, to minutes up to 110 minutes, to hours up to 46 hours, and to days after.
    pub(crate) fn write(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        let seconds = self.0;
        let milliseconds = (seconds * 1000.0) as usize;
        let (value, unit) = match milliseconds {
            0..=3_000 => (milliseconds, "ms"),
            3_001..=110_000 => (ceil_usize(seconds), "s"),
            110_001..=6_600_000 => (ceil_usize(seconds / 60.0), " minutes"),
            6_600_001..=165_600_000 => (ceil_usize(seconds / 3600.0), " hours"),
            _ => (ceil_usize(seconds / 86400.0), " days"),
        };
        write_decimal(out, value)?;
        out.write_str(unit)
    }
}

#[cfg(test)]
impl fmt::Display for Remaining {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f)
    }
}

/// Rounds a non-negative float up, saturating at `usize::MAX`.
// `f32::ceil` isn't available in `core`.
fn ceil_usize(x: f32) -> usize {
    let truncated = x as usize;
    if (truncated as f32) < x {
        truncated.saturating_add(1)
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    const PERIOD: Duration = Duration::from_secs(1);

    #[test]
    fn ceil() {
        assert_eq!(ceil_usize(0.0), 0);
        assert_eq!(ceil_usize(1.0), 1);
        assert_eq!(ceil_usize(1.2), 2);
        assert_eq!(ceil_usize(f32::INFINITY), usize::MAX);
    }

    #[test]
    fn units() {
        let remaining = |secs: f32| Remaining(secs).to_string();
        assert_eq!(remaining(0.5), "500ms");
        assert_eq!(remaining(3.0), "3000ms");
        assert_eq!(remaining(10.2), "11s");
        assert_eq!(remaining(120.0), "2 minutes");
        assert_eq!(remaining(2.0 * 3600.0), "2 hours");
        assert_eq!(remaining(4.0 * 86400.0), "4 days");
    }

    #[test]
    fn speed() {
        let mut eta = EtaData::new(0.2, Duration::ZERO);
        assert!(eta.remaining(0, 100).is_none());

        eta.update(10, Duration::from_secs(2), PERIOD); // 5 items/s
        assert_eq!(eta.remaining(10, 100).unwrap().to_string(), "18s");

        // no time elapsed: the speed isn't updated
        eta.update(20, Duration::from_secs(2), PERIOD);
        assert_eq!(eta.remaining(20, 100).unwrap().to_string(), "16s");

        assert!(eta.remaining(100, 100).is_none());
        // the progress can go past `max`
        assert!(eta.remaining(120, 100).is_none());
        eta.reset(0, Duration::from_secs(3));
        assert!(eta.remaining(0, 100).is_none());
    }

    #[test]
    fn smoothing() {
        let mut eta = EtaData::new(0.5, Duration::ZERO);
        eta.update(10, Duration::from_secs(1), PERIOD); // 10 items/s
        eta.update(40, Duration::from_secs(2), PERIOD); // 30 items/s, average 20 items/s
        assert_eq!(eta.remaining(40, 240).unwrap().to_string(), "10s");
    }

    /// `f32` keeps enough precision for very slow and very fast progress.
    #[test]
    fn extreme_speeds() {
        // one item per 20 hours, 60 hours remaining
        let mut eta = EtaData::new(0.2, Duration::ZERO);
        eta.update(1, Duration::from_secs(20 * 3600), PERIOD);
        assert_eq!(eta.remaining(1, 4).unwrap().to_string(), "3 days");

        // one billion items per second
        let mut eta = EtaData::new(0.2, Duration::ZERO);
        eta.update(1_000_000_000, Duration::from_secs(1), PERIOD);
        assert_eq!(eta.remaining(1_000_000_000, 3_000_000_000).unwrap().to_string(), "2000ms");
    }
}
