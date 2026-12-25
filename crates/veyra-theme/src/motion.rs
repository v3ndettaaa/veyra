use std::time::Duration;

/// Smooth overlay / palette reveal duration.
pub const DIALOG_OPEN: Duration = Duration::from_millis(145);

/// `cubic-bezier(0.23, 1.0, 0.32, 1.0)` — front-loaded ease-out for entering elements.
pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.23, 1.0, 0.32, 1.0, t)
}

/// `cubic-bezier(0.77, 0.0, 0.175, 1.0)` — balanced ease-in-out for transitions.
pub fn ease_in_out(t: f32) -> f32 {
    cubic_bezier(0.77, 0.0, 0.175, 1.0, t)
}

fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    fn coord(a: f32, b: f32, s: f32) -> f32 {
        let inv = 1.0 - s;
        3.0 * inv * inv * s * a + 3.0 * inv * s * s * b + s * s * s
    }

    let t = t.clamp(0.0, 1.0);
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let mid = f32::midpoint(lo, hi);
        if coord(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    coord(y1, y2, f32::midpoint(lo, hi))
}
