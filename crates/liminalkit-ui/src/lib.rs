//! liminalkit-ui: immediate-mode widgets over liminalkit-raster/-text/-shell.
//!
//! No widget tree and no identity map: a screen owns its widget state and
//! passes `&mut` to widget functions. Provenance: `pos-client-ui::widget`
//! (restaurant-pos), see `ATTRIBUTION.md`.

pub mod chrome;
pub mod drag;
pub mod dropdown;
pub mod focus;
pub mod form;
pub mod layout;
pub mod list;
pub mod material;
pub mod menu;
pub mod overlay;
pub mod palette;
pub mod scroll;
#[cfg(feature = "accessibility")]
pub mod semantics;
pub mod textarea;
pub mod toast;
pub mod tooltip;
pub mod typeset;
pub mod widget;

pub use chrome::ButtonStyle;
pub use drag::{Drag, DropOutcome, DRAG_THRESHOLD};
pub use dropdown::Dropdown;
pub use focus::{Focus, FocusKey};
pub use form::{CHECKBOX_SIZE, RADIO_SIZE, TOGGLE_SIZE};
pub use layout::{
    centre, columns_per_row, grid, grid_content_height, grid_item, grid_visible_range, hstack,
    place, stack_lengths, vstack, Anchor, Flow, Insets, Length,
};
pub use list::{ScrollList, ScrollState};
pub use material::{Drawn, Materials};
pub use menu::Menu;
pub use overlay::{Overlay, OverlayOutcome, Placement};
pub use palette::{Appearance, OperationalPalette};
pub use scroll::{Axis, Fling, MiddleButton, ScrollThumb, ScrollTuning, ScrollView};
pub use textarea::TextAreaState;
pub use toast::{
    toast_layout, ToastAction, ToastCard, ToastLayout, ToastOutcome, TOAST_MAX_ACTIONS,
    TOAST_MAX_BODY_LINES, TOAST_WIDTH,
};
pub use tooltip::Tooltip;
pub use tooltip::TooltipStyle;
pub use typeset::{TextRole, TypeStyle, Typography};
pub use widget::{
    column_widths, navigate, scrollbar_thumb, Cell, CellAppearance, Column, Row, TableOutcome,
    TableState, TextFieldState, Theme, Ui, Width, MIN_THUMB,
};
