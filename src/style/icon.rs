//! Small icons that are drawn as lines, so they need no image files.

use std::{f32::consts::TAU, time::Duration};

use gpui::{
    Animation, AnimationExt, App, PathBuilder, SharedString, Window, canvas, div, point,
    prelude::*, px, svg,
};

use crate::Space;

/// A 16 pixel icon in the color of the text around it.
#[derive(Clone, Debug, PartialEq, Eq, IntoElement)]
pub enum Icon {
    /// A check mark.
    Tick,
    /// A cross for closing or dismissing.
    Close,
    /// A plus sign.
    Plus,
    /// A minus sign.
    Minus,
    /// An upward-pointing chevron.
    ChevronUp,
    /// A downward-pointing chevron.
    ChevronDown,
    /// A left-pointing chevron.
    ChevronLeft,
    /// A right-pointing chevron.
    ChevronRight,
    /// A magnifying glass.
    Search,
    /// Three lines.
    Menu,
    /// Three dots.
    More,
    /// An information mark in a circle.
    Info,
    /// A check mark in a circle.
    Success,
    /// An exclamation mark in a triangle.
    Warning,
    /// A cross in a circle.
    Error,
    /// An upward arrow.
    ArrowUp,
    /// A downward arrow.
    ArrowDown,
    /// A left arrow.
    ArrowLeft,
    /// A right arrow.
    ArrowRight,
    /// A house.
    Home,
    /// A person silhouette.
    User,
    /// Two sliders.
    Settings,
    /// An envelope.
    Mail,
    /// An inbox tray.
    Inbox,
    /// A paper plane.
    Send,
    /// An archive box.
    Archive,
    /// A trash bin.
    Trash,
    /// A pencil.
    Edit,
    /// Overlapping sheets for copying.
    Copy,
    /// A downward arrow into a tray.
    Download,
    /// An upward arrow from a tray.
    Upload,
    /// A folder.
    Folder,
    /// A document page.
    File,
    /// A framed picture.
    Image,
    /// A calendar page.
    Calendar,
    /// A clock face.
    Clock,
    /// A notification bell.
    Bell,
    /// A five-point star.
    Star,
    /// An eye for visibility.
    Eye,
    /// A padlock.
    Lock,
    /// A sun for light mode.
    Sun,
    /// A crescent moon for dark mode.
    Moon,
    /// A circular refresh arrow.
    Refresh,
    /// A funnel for filtering.
    Filter,
    /// Three columns of different heights.
    Chart,
    /// A painter's palette.
    Palette,
    /// An SVG file of your own, by its path in the application's
    /// [`AssetSource`](gpui::AssetSource). Only its shape is used, not its colors.
    Svg(SharedString),
}

impl RenderOnce for Icon {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div().flex_none().size(Space::S16).map(|icon| match self {
            Icon::Svg(path) => icon.child(SvgIcon(path)),
            _ => icon.child(draw(self.lines())),
        })
    }
}

type Line = Vec<(f32, f32)>;

impl Icon {
    /// The lines of the icon, in fractions of its size. A line with the same
    /// point twice is a dot.
    fn lines(&self) -> Vec<Line> {
        let dot = |x: f32, y: f32| vec![(x - 0.06, y), (x + 0.06, y)];
        let ring = || arc(0.5, 0.5, 0.42, 0., 1.);
        match self {
            Icon::Tick => vec![vec![(0.2, 0.52), (0.42, 0.74), (0.82, 0.28)]],
            Icon::Close => vec![
                vec![(0.24, 0.24), (0.76, 0.76)],
                vec![(0.76, 0.24), (0.24, 0.76)],
            ],
            Icon::Plus => vec![
                vec![(0.5, 0.18), (0.5, 0.82)],
                vec![(0.18, 0.5), (0.82, 0.5)],
            ],
            Icon::Minus => vec![vec![(0.18, 0.5), (0.82, 0.5)]],
            Icon::ChevronUp => vec![vec![(0.25, 0.62), (0.5, 0.38), (0.75, 0.62)]],
            Icon::ChevronDown => vec![vec![(0.25, 0.38), (0.5, 0.62), (0.75, 0.38)]],
            Icon::ChevronLeft => vec![vec![(0.62, 0.25), (0.38, 0.5), (0.62, 0.75)]],
            Icon::ChevronRight => vec![vec![(0.38, 0.25), (0.62, 0.5), (0.38, 0.75)]],
            Icon::Search => vec![
                arc(0.43, 0.43, 0.29, 0., 1.),
                vec![(0.64, 0.64), (0.88, 0.88)],
            ],
            Icon::Menu => [0.24, 0.5, 0.76].map(|y| vec![(0.14, y), (0.86, y)]).into(),
            Icon::More => [0.2, 0.5, 0.8].map(|x| dot(x, 0.5)).into(),
            Icon::Info => vec![ring(), dot(0.5, 0.31), vec![(0.5, 0.46), (0.5, 0.72)]],
            Icon::Success => vec![ring(), vec![(0.32, 0.51), (0.45, 0.64), (0.68, 0.38)]],
            Icon::Error => vec![ring(), vec![(0.5, 0.28), (0.5, 0.54)], dot(0.5, 0.69)],
            Icon::Warning => vec![
                vec![
                    (0.5, 0.1),
                    (0.94, 0.88),
                    (0.06, 0.88),
                    (0.5, 0.1),
                    (0.94, 0.88),
                ],
                vec![(0.5, 0.38), (0.5, 0.6)],
                dot(0.5, 0.74),
            ],
            Icon::ArrowUp => vec![
                vec![(0.5, 0.86), (0.5, 0.14)],
                vec![(0.22, 0.42), (0.5, 0.14), (0.78, 0.42)],
            ],
            Icon::ArrowDown => vec![
                vec![(0.5, 0.14), (0.5, 0.86)],
                vec![(0.22, 0.58), (0.5, 0.86), (0.78, 0.58)],
            ],
            Icon::ArrowLeft => vec![
                vec![(0.86, 0.5), (0.14, 0.5)],
                vec![(0.42, 0.22), (0.14, 0.5), (0.42, 0.78)],
            ],
            Icon::ArrowRight => vec![
                vec![(0.14, 0.5), (0.86, 0.5)],
                vec![(0.58, 0.22), (0.86, 0.5), (0.58, 0.78)],
            ],
            Icon::Home => vec![
                vec![(0.08, 0.48), (0.5, 0.12), (0.92, 0.48)],
                vec![(0.2, 0.4), (0.2, 0.88), (0.8, 0.88), (0.8, 0.4)],
            ],
            Icon::User => vec![arc(0.5, 0.3, 0.19, 0., 1.), arc(0.5, 0.92, 0.36, 0.5, 0.5)],
            Icon::Settings => vec![
                vec![(0.1, 0.3), (0.5, 0.3)],
                arc(0.64, 0.3, 0.13, 0., 1.),
                vec![(0.78, 0.3), (0.9, 0.3)],
                vec![(0.1, 0.72), (0.22, 0.72)],
                arc(0.36, 0.72, 0.13, 0., 1.),
                vec![(0.5, 0.72), (0.9, 0.72)],
            ],
            Icon::Mail => vec![
                rectangle(0.08, 0.2, 0.92, 0.82),
                vec![(0.1, 0.24), (0.5, 0.56), (0.9, 0.24)],
            ],
            Icon::Inbox => vec![
                rectangle(0.1, 0.14, 0.9, 0.86),
                vec![
                    (0.1, 0.56),
                    (0.34, 0.56),
                    (0.4, 0.68),
                    (0.6, 0.68),
                    (0.66, 0.56),
                    (0.9, 0.56),
                ],
            ],
            Icon::Send => vec![
                closed(vec![(0.92, 0.08), (0.62, 0.92), (0.44, 0.56), (0.08, 0.38)]),
                vec![(0.9, 0.1), (0.44, 0.56)],
            ],
            Icon::Archive => vec![
                rectangle(0.08, 0.14, 0.92, 0.36),
                vec![(0.16, 0.36), (0.16, 0.86), (0.84, 0.86), (0.84, 0.36)],
                vec![(0.4, 0.56), (0.6, 0.56)],
            ],
            Icon::Trash => vec![
                vec![(0.12, 0.26), (0.88, 0.26)],
                vec![(0.36, 0.24), (0.36, 0.1), (0.64, 0.1), (0.64, 0.24)],
                vec![(0.21, 0.28), (0.26, 0.9), (0.74, 0.9), (0.79, 0.28)],
            ],
            Icon::Edit => vec![
                closed(vec![
                    (0.12, 0.88),
                    (0.18, 0.64),
                    (0.7, 0.12),
                    (0.88, 0.3),
                    (0.36, 0.82),
                ]),
                vec![(0.58, 0.24), (0.76, 0.42)],
            ],
            Icon::Copy => vec![
                rectangle(0.34, 0.34, 0.88, 0.88),
                vec![
                    (0.22, 0.66),
                    (0.12, 0.66),
                    (0.12, 0.12),
                    (0.66, 0.12),
                    (0.66, 0.22),
                ],
            ],
            Icon::Download => vec![
                vec![(0.5, 0.1), (0.5, 0.64)],
                vec![(0.28, 0.42), (0.5, 0.64), (0.72, 0.42)],
                vec![(0.12, 0.68), (0.12, 0.88), (0.88, 0.88), (0.88, 0.68)],
            ],
            Icon::Upload => vec![
                vec![(0.5, 0.64), (0.5, 0.1)],
                vec![(0.28, 0.32), (0.5, 0.1), (0.72, 0.32)],
                vec![(0.12, 0.68), (0.12, 0.88), (0.88, 0.88), (0.88, 0.68)],
            ],
            Icon::Folder => vec![closed(vec![
                (0.08, 0.84),
                (0.08, 0.18),
                (0.38, 0.18),
                (0.48, 0.32),
                (0.92, 0.32),
                (0.92, 0.84),
            ])],
            Icon::File => vec![
                closed(vec![
                    (0.18, 0.92),
                    (0.18, 0.08),
                    (0.58, 0.08),
                    (0.82, 0.32),
                    (0.82, 0.92),
                ]),
                vec![(0.56, 0.1), (0.56, 0.34), (0.8, 0.34)],
            ],
            Icon::Image => vec![
                rectangle(0.08, 0.14, 0.92, 0.86),
                arc(0.33, 0.37, 0.07, 0., 1.),
                vec![
                    (0.1, 0.8),
                    (0.4, 0.56),
                    (0.54, 0.68),
                    (0.7, 0.48),
                    (0.9, 0.7),
                ],
            ],
            Icon::Calendar => vec![
                rectangle(0.1, 0.2, 0.9, 0.9),
                vec![(0.1, 0.42), (0.9, 0.42)],
                vec![(0.32, 0.08), (0.32, 0.26)],
                vec![(0.68, 0.08), (0.68, 0.26)],
            ],
            Icon::Clock => vec![ring(), vec![(0.5, 0.26), (0.5, 0.52), (0.66, 0.62)]],
            Icon::Bell => vec![
                vec![
                    (0.1, 0.74),
                    (0.24, 0.58),
                    (0.24, 0.38),
                    (0.32, 0.2),
                    (0.5, 0.12),
                    (0.68, 0.2),
                    (0.76, 0.38),
                    (0.76, 0.58),
                    (0.9, 0.74),
                    (0.1, 0.74),
                    (0.24, 0.58),
                ],
                arc(0.5, 0.78, 0.13, 0.05, 0.4),
            ],
            Icon::Star => vec![star()],
            Icon::Eye => vec![
                arc(0.5, 0.84, 0.54, 0.602, 0.296),
                arc(0.5, 0.16, 0.54, 0.102, 0.296),
                arc(0.5, 0.5, 0.13, 0., 1.),
            ],
            Icon::Lock => vec![
                rectangle(0.16, 0.44, 0.84, 0.9),
                vec![(0.3, 0.44), (0.3, 0.3)],
                arc(0.5, 0.3, 0.2, 0.5, 0.5),
                vec![(0.7, 0.3), (0.7, 0.44)],
            ],
            Icon::Sun => {
                let rays = (0..8).map(|ray| {
                    let (sin, cos) = (ray as f32 / 8. * TAU).sin_cos();
                    vec![
                        (0.5 + 0.34 * cos, 0.5 + 0.34 * sin),
                        (0.5 + 0.46 * cos, 0.5 + 0.46 * sin),
                    ]
                });
                std::iter::once(arc(0.5, 0.5, 0.19, 0., 1.))
                    .chain(rays)
                    .collect()
            }
            Icon::Moon => {
                // The outside, and back along the inside.
                let mut outline = arc(0.48, 0.52, 0.4, 0.02, 0.71);
                outline.extend(arc(0.66, 0.34, 0.31, 0.69, -0.63));
                vec![closed(outline)]
            }
            Icon::Refresh => vec![
                arc(0.5, 0.5, 0.36, 0.02, 0.83),
                vec![(0.8, 0.06), (0.78, 0.27), (0.56, 0.25)],
            ],
            Icon::Filter => vec![
                vec![(0.08, 0.24), (0.92, 0.24)],
                vec![(0.24, 0.5), (0.76, 0.5)],
                vec![(0.4, 0.76), (0.6, 0.76)],
            ],
            Icon::Chart => vec![
                vec![(0.2, 0.88), (0.2, 0.54)],
                vec![(0.5, 0.88), (0.5, 0.12)],
                vec![(0.8, 0.88), (0.8, 0.36)],
            ],
            Icon::Palette => vec![
                {
                    // A circle with a bite out of its lower right.
                    let mut board = arc(0.5, 0.5, 0.42, 0.25, 0.75);
                    board.extend([(0.88, 0.62), (0.78, 0.66), (0.66, 0.66), (0.59, 0.73)]);
                    board.extend([(0.61, 0.83), (0.58, 0.9), (0.5, 0.92), (0.43, 0.914)]);
                    board
                },
                dot(0.31, 0.56),
                dot(0.38, 0.33),
                dot(0.63, 0.33),
            ],
            Icon::Svg(_) => Vec::new(),
        }
    }
}

/// A shape whose corners all look the same, also where it starts.
fn closed(mut line: Line) -> Line {
    line.extend_from_within(..2);
    line
}

fn rectangle(left: f32, top: f32, right: f32, bottom: f32) -> Line {
    closed(vec![
        (left, top),
        (right, top),
        (right, bottom),
        (left, bottom),
    ])
}

fn star() -> Line {
    let points = (0..10).map(|index| {
        let radius = if index % 2 == 0 { 0.46 } else { 0.2 };
        let (sin, cos) = ((index as f32 / 10. - 0.25) * TAU).sin_cos();
        (0.5 + radius * cos, 0.53 + radius * sin)
    });
    closed(points.collect())
}

/// Part of a circle. `start` and `length` are fractions of a turn.
fn arc(x: f32, y: f32, radius: f32, start: f32, length: f32) -> Line {
    const STEPS: usize = 32;
    (0..=STEPS)
        .map(|step| {
            let angle = (start + length * step as f32 / STEPS as f32) * TAU;
            (x + radius * angle.cos(), y + radius * angle.sin())
        })
        .collect()
}

/// A tick that fills its parent.
pub(crate) fn tick() -> impl IntoElement {
    draw(Icon::Tick.lines())
}

/// An arc that turns, for work that takes an unknown time. It stands still for
/// people who have asked their system for less motion.
pub(crate) fn spinner() -> impl IntoElement {
    let turn = Animation::new(Duration::from_millis(900)).repeat();
    div()
        .size(Space::S16)
        .with_animation("spinner", turn, |spinner, progress| {
            spinner.child(draw(vec![arc(0.5, 0.5, 0.4, progress, 0.75)]))
        })
}

/// GPUI draws an SVG only in a color that is set on the SVG itself.
#[derive(IntoElement)]
struct SvgIcon(SharedString);

impl RenderOnce for SvgIcon {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        svg()
            .path(self.0)
            .size_full()
            .text_color(window.text_style().color)
    }
}

/// Draws lines in the text color, over the whole parent.
fn draw(lines: Vec<Line>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let color = window.text_style().color;
            for line in &lines {
                let mut path = PathBuilder::stroke(px(2.));
                for (index, (x, y)) in line.iter().enumerate() {
                    let position = point(
                        bounds.left() + bounds.size.width * *x,
                        bounds.top() + bounds.size.height * *y,
                    );
                    if index == 0 {
                        path.move_to(position);
                    } else {
                        path.line_to(position);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
}
