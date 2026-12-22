//! Reusable NBD primitives and composed components (DESIGN.md §8).

pub mod button;
pub mod card;
pub mod clock;
pub mod controls;
pub mod dock;
pub mod dot_matrix;
pub mod launcher;
pub mod notification;
pub mod responsive;
pub mod text;
pub mod wallpaper;

pub use button::{button, icon_button, icon_button_with_image, ButtonVariant};
pub use card::{card, divider, surface};
pub use clock::ClockWidget;
pub use controls::{icon_image, meter, resolve_icon, slider, QuickTile};
pub use dock::{Dock, DockItem, DockPosition};
pub use dot_matrix::{status_dot, DotMatrixDisplay};
pub use launcher::{Launcher, LauncherItem};
pub use notification::NotificationCard;
pub use responsive::ResponsiveBox;
pub use text::{caption, label, label_with_class};
pub use wallpaper::Wallpaper;
