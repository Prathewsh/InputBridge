use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DeadzoneMode {
    Radial,
    Axial,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StickCalibration {
    pub inner_deadzone: f32,
    pub outer_deadzone: f32,
    pub sensitivity: f32,
    pub mode: DeadzoneMode,
}

impl Default for StickCalibration {
    fn default() -> Self {
        Self {
            inner_deadzone: 0.12,
            outer_deadzone: 0.95,
            sensitivity: 1.0,
            mode: DeadzoneMode::Radial,
        }
    }
}

impl StickCalibration {
    pub fn apply(&self, raw_x: f32, raw_y: f32) -> (f32, f32) {
        let inner = self.inner_deadzone.clamp(0.0, 0.9);
        let outer = self.outer_deadzone.clamp(inner + 0.05, 1.0);
        let curve = self.sensitivity.clamp(0.2, 3.0);

        match self.mode {
            DeadzoneMode::Radial => {
                let mag = (raw_x * raw_x + raw_y * raw_y).sqrt();
                if mag <= inner {
                    return (0.0, 0.0);
                }
                let scaled = ((mag - inner) / (outer - inner))
                    .clamp(0.0, 1.0)
                    .powf(curve);
                let norm = scaled / mag;
                (
                    (raw_x * norm).clamp(-1.0, 1.0),
                    (raw_y * norm).clamp(-1.0, 1.0),
                )
            }
            DeadzoneMode::Axial => (
                apply_axis(raw_x, inner, outer, curve),
                apply_axis(raw_y, inner, outer, curve),
            ),
        }
    }
}

fn apply_axis(val: f32, inner: f32, outer: f32, curve: f32) -> f32 {
    let abs = val.abs();
    if abs <= inner {
        return 0.0;
    }
    let scaled = ((abs - inner) / (outer - inner))
        .clamp(0.0, 1.0)
        .powf(curve);
    scaled.copysign(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radial_deadzone_zeros_inner_input() {
        let cal = StickCalibration::default();
        assert_eq!(cal.apply(0.05, 0.05), (0.0, 0.0));
    }

    #[test]
    fn radial_deadzone_clamps_outer_input() {
        let cal = StickCalibration::default();
        let (x, y) = cal.apply(1.0, 0.0);
        assert!((x - 1.0).abs() < 1e-5);
        assert!(y.abs() < 1e-5);
    }

    #[test]
    fn axial_deadzone_filters_each_axis_independently() {
        let cal = StickCalibration {
            mode: DeadzoneMode::Axial,
            ..Default::default()
        };
        let (x, y) = cal.apply(0.05, 0.8);
        assert_eq!(x, 0.0);
        assert!(y > 0.7);
    }
}
