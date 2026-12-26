// SPDX-License-Identifier: GPL-3.0-only
//! Frame-paced animation primitives shared by applets.
//!
//! Drive animations from `cosmic::iced::window::frames()` (one evaluation per
//! `wl_surface.frame` callback) and evaluate progress from the clock, never from
//! per-event timers or pointer velocity. See `reference/PERFORMANCE_GUIDE.md`.
use std::time::{Duration, Instant};

/// Ease-out cubic: fast start, gentle landing.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    1.0 - (1.0 - t).powi(3)
}

/// Hermite smoothstep on `[0, 1]`.
pub fn smoothstep(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Advance a normalized progress toward 1.0 (`active`) or 0.0 over `duration_ms`.
pub fn step_toward(progress: f32, active: bool, dt_ms: f32, duration_ms: f32) -> f32 {
    let step = if duration_ms > 0.0 { (dt_ms.max(0.0) / duration_ms).clamp(0.0, 1.0) } else { 1.0 };
    if active { (progress + step).min(1.0) } else { (progress - step).max(0.0) }
}

pub fn elapsed_ms_f32(started: Instant, now: Instant) -> f32 { now.saturating_duration_since(started).as_secs_f32() * 1000.0 }
pub fn elapsed_ms_u64(started: Instant, now: Instant) -> u64 { now.saturating_duration_since(started).as_millis() as u64 }

/// Rounded linear interpolation between two pixel sizes for a normalized position `p`.
pub fn sweep_width(compact: u32, full: u32, p: f32) -> u32 {
    if full <= compact { return full; }
    let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 1.0 };
    (compact as f32 + (full - compact) as f32 * p).round() as u32
}

/// Clock-driven eased transition between normalized positions.
///
/// `started == None` means settled at `current`. Retarget mid-flight by evaluating the
/// current position, storing it as the new `from`, and restarting `started` at `now`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasedTransition {
    pub current: f32,
    pub from: f32,
    pub to: f32,
    pub started: Option<Instant>,
    pub duration: Duration,
}

impl EasedTransition {
    pub fn new(duration: Duration) -> Self {
        Self { current: 0.0, from: 0.0, to: 0.0, started: None, duration }
    }

    pub fn is_animating(&self) -> bool { self.started.is_some() }

    /// Position at `now` and whether the transition has finished (always finished when idle).
    pub fn eval(&self, now: Instant) -> (f32, bool) {
        let Some(st) = self.started else { return (self.current, true) };
        let ms = self.duration.as_secs_f32() * 1000.0;
        let t = if ms > 0.0 { elapsed_ms_f32(st, now) / ms } else { 1.0 };
        if t >= 1.0 { (self.to, true) } else { (self.from + (self.to - self.from) * ease_out_cubic(t), false) }
    }

    /// Advance to `now`. Returns true while still animating.
    pub fn advance(&mut self, now: Instant) -> bool {
        if self.started.is_none() { return false; }
        let (p, done) = self.eval(now);
        self.current = p;
        if done { self.started = None; self.current = self.to; }
        !done
    }

    /// Animate toward `target` from the position at `now`. Returns false when already there.
    pub fn retarget(&mut self, target: f32, now: Instant) -> bool {
        if self.started.is_some() {
            if (self.to - target).abs() < 0.001 { return true; }
            self.current = self.eval(now).0;
        } else if (self.current - target).abs() < 0.001 {
            self.to = target;
            return false;
        }
        self.from = self.current;
        self.to = target;
        self.started = Some(now);
        true
    }

    /// Jump to `value` and stop animating.
    pub fn snap(&mut self, value: f32) {
        self.current = value;
        self.from = value;
        self.to = value;
        self.started = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_cubic_endpoints_and_shape() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert!(ease_out_cubic(0.25) - ease_out_cubic(0.0) > ease_out_cubic(1.0) - ease_out_cubic(0.75));
        assert_eq!(ease_out_cubic(f32::NAN), 1.0);
        assert_eq!(ease_out_cubic(7.0), 1.0);
    }

    #[test]
    fn sweep_width_matches_start_menu_widths() {
        assert_eq!(sweep_width(405, 792, 0.0), 405);
        assert_eq!(sweep_width(405, 792, 1.0), 792);
        let mid = sweep_width(405, 792, ease_out_cubic(0.5));
        assert!(mid > 405 && mid < 792);
        assert_eq!(sweep_width(500, 500, 0.3), 500);
    }

    #[test]
    fn transition_follows_clock_and_settles_at_target() {
        let t0 = Instant::now();
        let mut tr = EasedTransition::new(Duration::from_millis(200));
        assert!(tr.retarget(1.0, t0));
        assert!(tr.is_animating());
        let (half, done) = tr.eval(t0 + Duration::from_millis(100));
        assert!(!done && (half - ease_out_cubic(0.5)).abs() < 1e-5);
        assert!(tr.advance(t0 + Duration::from_millis(100)));
        assert!(!tr.advance(t0 + Duration::from_millis(200)));
        assert_eq!(tr.current, 1.0);
        assert!(!tr.is_animating());
        assert!(!tr.retarget(1.0, t0 + Duration::from_millis(300)));
    }

    #[test]
    fn retarget_mid_flight_starts_from_current_position() {
        let t0 = Instant::now();
        let mut tr = EasedTransition::new(Duration::from_millis(200));
        tr.retarget(1.0, t0);
        let mid = t0 + Duration::from_millis(80);
        let at_mid = tr.eval(mid).0;
        assert!(tr.retarget(0.0, mid));
        assert!((tr.from - at_mid).abs() < 1e-6);
        assert_eq!(tr.eval(mid).0, at_mid);
        tr.snap(0.25);
        assert!(!tr.is_animating() && tr.current == 0.25);
    }
}
