//! Window-zone presets shared by the preview and the actual placement.
use kutilities_window_manager::Zone;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyKind {
    Columns,
    Rows,
    Grid,
    Priority,
    WideLeft,
    WideRight,
    MainLeft,
    MainRight,
    MainTop,
    MainBottom,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    None,
    Focus,
    Halves,
    Thirds,
    TwoRows,
    Rows,
    Grid,
    Priority,
    CenterHalf,
    WideLeft,
    WideRight,
    MainLeft,
    MainRight,
    MainTop,
    MainBottom,
    Custom {
        rows: u8,
        columns: u8,
    },
    Legacy {
        kind: LegacyKind,
        rows: u8,
        columns: u8,
        priority: u8,
    },
}
impl Layout {
    pub const ALL: [Self; 15] = [
        Self::None,
        Self::Focus,
        Self::Halves,
        Self::Thirds,
        Self::TwoRows,
        Self::Rows,
        Self::Grid,
        Self::Priority,
        Self::CenterHalf,
        Self::WideLeft,
        Self::WideRight,
        Self::MainLeft,
        Self::MainRight,
        Self::MainTop,
        Self::MainBottom,
    ];
}
impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "No layout",
            Self::Focus => "Focus",
            Self::Halves => "2 columns",
            Self::Thirds => "3 columns",
            Self::TwoRows => "2 rows",
            Self::Rows => "3 rows",
            Self::Grid => "2 × 2 grid",
            Self::Priority => "Priority grid",
            Self::CenterHalf => "Center · half width",
            Self::WideLeft => "Wide left",
            Self::WideRight => "Wide right",
            Self::MainLeft => "Main left",
            Self::MainRight => "Main right",
            Self::MainTop => "Main top",
            Self::MainBottom => "Main bottom",
            Self::Custom { .. } => "Custom",
            Self::Legacy { .. } => "Customized preset",
        })
    }
}
pub fn zones(layout: Layout) -> Vec<Zone> {
    let r = |x, y, width, height| Zone {
        x,
        y,
        width,
        height,
    };
    match layout {
        Layout::None => vec![],
        Layout::Focus => (0..3)
            .map(|i| r(700 + i * 900, 700 + i * 800, 6800, 7000))
            .collect(),
        Layout::Halves => vec![r(0, 0, 5000, 10000), r(5000, 0, 5000, 10000)],
        Layout::Thirds => vec![
            r(0, 0, 3333, 10000),
            r(3333, 0, 3334, 10000),
            r(6667, 0, 3333, 10000),
        ],
        Layout::TwoRows => vec![r(0, 0, 10000, 5000), r(0, 5000, 10000, 5000)],
        Layout::Rows => vec![
            r(0, 0, 10000, 3333),
            r(0, 3333, 10000, 3334),
            r(0, 6667, 10000, 3333),
        ],
        Layout::Grid => vec![
            r(0, 0, 5000, 5000),
            r(5000, 0, 5000, 5000),
            r(0, 5000, 5000, 5000),
            r(5000, 5000, 5000, 5000),
        ],
        Layout::Priority => vec![
            r(0, 0, 2000, 10000),
            r(2000, 0, 6000, 10000),
            r(8000, 0, 2000, 10000),
        ],
        Layout::CenterHalf => vec![
            r(0, 0, 2500, 10000),
            r(2500, 0, 5000, 10000),
            r(7500, 0, 2500, 10000),
        ],
        Layout::WideLeft => vec![r(0, 0, 6700, 10000), r(6700, 0, 3300, 10000)],
        Layout::WideRight => vec![r(0, 0, 3300, 10000), r(3300, 0, 6700, 10000)],
        Layout::MainLeft => vec![
            r(0, 0, 5000, 10000),
            r(5000, 0, 5000, 5000),
            r(5000, 5000, 5000, 5000),
        ],
        Layout::MainRight => vec![
            r(0, 0, 5000, 5000),
            r(0, 5000, 5000, 5000),
            r(5000, 0, 5000, 10000),
        ],
        Layout::MainTop => vec![
            r(0, 0, 10000, 5000),
            r(0, 5000, 5000, 5000),
            r(5000, 5000, 5000, 5000),
        ],
        Layout::MainBottom => vec![
            r(0, 0, 5000, 5000),
            r(5000, 0, 5000, 5000),
            r(0, 5000, 10000, 5000),
        ],
        Layout::Custom { rows, columns } => {
            let rows = u32::from(rows.clamp(1, 6));
            let columns = u32::from(columns.clamp(1, 6));
            (0..rows)
                .flat_map(|row| {
                    (0..columns).map(move |col| {
                        let x = (col * 10000 + columns / 2) / columns;
                        let right = ((col + 1) * 10000 + columns / 2) / columns;
                        let y = (row * 10000 + rows / 2) / rows;
                        let bottom = ((row + 1) * 10000 + rows / 2) / rows;
                        r(x, y, right - x, bottom - y)
                    })
                })
                .collect()
        }
        Layout::Legacy {
            kind,
            rows,
            columns,
            priority,
        } => {
            let main = u32::from(priority.clamp(40, 80)) * 100;
            let other = 10000 - main;
            match kind {
                LegacyKind::Columns => zones(Layout::Custom { rows: 1, columns }),
                LegacyKind::Rows => zones(Layout::Custom { rows, columns: 1 }),
                LegacyKind::Grid => zones(Layout::Custom { rows, columns }),
                LegacyKind::Priority => {
                    let side = other / 2;
                    vec![
                        r(0, 0, side, 10000),
                        r(side, 0, main, 10000),
                        r(side + main, 0, 10000 - side - main, 10000),
                    ]
                }
                LegacyKind::WideLeft => vec![r(0, 0, main, 10000), r(main, 0, other, 10000)],
                LegacyKind::WideRight => vec![r(0, 0, other, 10000), r(other, 0, main, 10000)],
                LegacyKind::MainLeft => vec![
                    r(0, 0, main, 10000),
                    r(main, 0, other, 5000),
                    r(main, 5000, other, 5000),
                ],
                LegacyKind::MainRight => vec![
                    r(0, 0, other, 5000),
                    r(0, 5000, other, 5000),
                    r(other, 0, main, 10000),
                ],
                LegacyKind::MainTop => vec![
                    r(0, 0, 10000, main),
                    r(0, main, 5000, other),
                    r(5000, main, 5000, other),
                ],
                LegacyKind::MainBottom => vec![
                    r(0, 0, 5000, other),
                    r(5000, 0, 5000, other),
                    r(0, other, 10000, main),
                ],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_presets_are_distinct_and_have_valid_geometry() {
        let mut seen = Vec::new();
        for layout in Layout::ALL {
            let parts = zones(layout);
            for z in &parts {
                assert!(
                    z.width > 0
                        && z.height > 0
                        && z.x + z.width <= 10000
                        && z.y + z.height <= 10000
                );
            }
            assert!(!seen.contains(&parts), "duplicate layout: {layout}");
            seen.push(parts);
        }
    }
    #[test]
    fn tiled_presets_do_not_overlap() {
        for layout in Layout::ALL {
            if matches!(layout, Layout::None | Layout::Focus) {
                continue;
            }
            let parts = zones(layout);
            for (i, a) in parts.iter().enumerate() {
                for b in &parts[i + 1..] {
                    let overlap = a.x < b.x + b.width
                        && b.x < a.x + a.width
                        && a.y < b.y + b.height
                        && b.y < a.y + a.height;
                    assert!(!overlap, "overlap in {layout}");
                }
            }
        }
    }
    #[test]
    fn custom_grids_cover_the_whole_display_without_gaps() {
        for rows in 1..=6 {
            for columns in 1..=6 {
                let parts = zones(Layout::Custom { rows, columns });
                assert_eq!(parts.len(), usize::from(rows) * usize::from(columns));
                assert_eq!(
                    parts
                        .iter()
                        .map(|z| u64::from(z.width) * u64::from(z.height))
                        .sum::<u64>(),
                    100_000_000
                );
                for (i, a) in parts.iter().enumerate() {
                    for b in &parts[i + 1..] {
                        assert!(
                            !(a.x < b.x + b.width
                                && b.x < a.x + a.width
                                && a.y < b.y + b.height
                                && b.y < a.y + a.height)
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn customized_legacy_presets_keep_their_geometry() {
        for kind in [
            LegacyKind::Columns,
            LegacyKind::Rows,
            LegacyKind::Grid,
            LegacyKind::Priority,
            LegacyKind::WideLeft,
            LegacyKind::WideRight,
            LegacyKind::MainLeft,
            LegacyKind::MainRight,
            LegacyKind::MainTop,
            LegacyKind::MainBottom,
        ] {
            for priority in [40, 55, 80] {
                let parts = zones(Layout::Legacy {
                    kind,
                    rows: 4,
                    columns: 5,
                    priority,
                });
                assert_eq!(
                    parts
                        .iter()
                        .map(|z| u64::from(z.width) * u64::from(z.height))
                        .sum::<u64>(),
                    100_000_000
                );
                for (i, a) in parts.iter().enumerate() {
                    for b in &parts[i + 1..] {
                        assert!(
                            !(a.x < b.x + b.width
                                && b.x < a.x + a.width
                                && a.y < b.y + b.height
                                && b.y < a.y + a.height)
                        );
                    }
                }
            }
        }
    }
}
