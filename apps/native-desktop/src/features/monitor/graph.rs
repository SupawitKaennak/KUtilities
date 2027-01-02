//! Time-based, gap-aware resource graphs shared by the performance views.
use iced::{Color, Point, Rectangle, Renderer, Theme, mouse, widget::canvas};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
pub type History = VecDeque<(Instant, Option<f32>)>;
pub const WINDOW: Duration = Duration::from_secs(60);

pub struct Graph {
    pub series: Vec<History>,
    pub maximum: f32,
    pub color: Color,
    pub end: Instant,
    pub compact: bool,
}
impl<M> canvas::Program<M> for Graph {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let grid = if crate::ui::dark(theme) {
            Color::from_rgb8(52, 52, 52)
        } else {
            Color::from_rgb8(215, 215, 215)
        };
        let columns = if self.compact { 4 } else { 12 };
        let rows = if self.compact { 2 } else { 6 };
        for i in 0..=columns {
            let x = bounds.width * i as f32 / columns as f32;
            frame.stroke(
                &canvas::Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                canvas::Stroke::default().with_color(grid).with_width(0.6),
            );
        }
        for i in 0..=rows {
            let y = bounds.height * i as f32 / rows as f32;
            frame.stroke(
                &canvas::Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                canvas::Stroke::default().with_color(grid).with_width(0.6),
            );
        }
        for (index, series) in self.series.iter().enumerate() {
            let path = canvas::Path::new(|builder| {
                let mut active = false;
                for (time, value) in series {
                    let Some(value) = value.filter(|v| v.is_finite()) else {
                        active = false;
                        continue;
                    };
                    let age = self.end.saturating_duration_since(*time).as_secs_f32();
                    if age > 60.0 {
                        active = false;
                        continue;
                    }
                    let x = bounds.width * (1.0 - age / 60.0);
                    let y =
                        bounds.height * (1.0 - (value / self.maximum.max(0.001)).clamp(0.0, 1.0));
                    if active {
                        builder.line_to(Point::new(x, y));
                    } else {
                        builder.move_to(Point::new(x, y));
                        active = true;
                    }
                }
            });
            let mut color = self.color;
            if index > 0 {
                color.a = 0.55;
            }
            frame.stroke(
                &path,
                canvas::Stroke::default()
                    .with_color(color)
                    .with_width(if self.compact { 1.0 } else { 1.5 }),
            );
        }
        vec![frame.into_geometry()]
    }
}
pub fn ceiling(histories: &[History], fixed_percent: bool) -> f32 {
    if fixed_percent {
        return 100.0;
    }
    histories
        .iter()
        .flat_map(|h| h.iter())
        .filter_map(|(_, v)| *v)
        .filter(|v| v.is_finite())
        .fold(1.0_f32, f32::max)
        * 1.15
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn autoscale_ignores_missing_and_invalid_values() {
        let now = Instant::now();
        let h = VecDeque::from([(now, None), (now, Some(f32::NAN)), (now, Some(8.0))]);
        assert!((ceiling(&[h], false) - 9.2).abs() < 0.001);
        assert_eq!(ceiling(&[], true), 100.0);
    }
}
