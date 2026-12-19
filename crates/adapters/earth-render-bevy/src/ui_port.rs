//! The interface port, drawn with Bevy's own interface nodes.
//!
//! The core submits a flat list of placed widgets each frame. They are kept
//! in a pool of text nodes that is reused from frame to frame, so a screen
//! of moving place names does not create and destroy entities.

use crate::host::SharedResource;
use crate::shared::SharedHandle;
use bevy::prelude::*;
use bevy::text::FontSize;
use ow_port_ui::{Anchor, PlacedWidget, UiCapabilities, UiError, UiEvent, UiFrame, UiPort, Widget};

/// The most widgets drawn in one frame.
const MAX_WIDGETS: usize = 256;
/// How far a text's shadow is offset, in logical pixels. The shadow keeps
/// light text readable over light ground.
const SHADOW_OFFSET_PX: f32 = 1.0;
/// The size of text on buttons and beside bars, in logical pixels.
const CONTROL_TEXT_PX: f32 = 16.0;

/// The interface port of the Bevy adapter.
///
/// Text is drawn. Buttons and progress bars are drawn as their text only,
/// and report no presses yet.
pub struct BevyUi {
    pub(crate) shared: SharedHandle,
}

impl UiPort for BevyUi {
    fn capabilities(&self) -> UiCapabilities {
        UiCapabilities {
            adapter_name: "bevy".to_owned(),
            draws: true,
            max_widgets: MAX_WIDGETS,
        }
    }

    fn submit(&mut self, frame: UiFrame) -> Result<(), UiError> {
        if frame.widgets.len() > MAX_WIDGETS {
            return Err(UiError::TooManyWidgets(frame.widgets.len()));
        }
        self.shared.lock().ui_frame = Some(frame);
        Ok(())
    }

    fn poll(&mut self) -> Vec<UiEvent> {
        std::mem::take(&mut self.shared.lock().ui_events)
    }
}

/// The text nodes that exist, in the order widgets are assigned to them.
#[derive(Resource, Default)]
pub(crate) struct UiPool {
    nodes: Vec<Entity>,
    last: Option<UiFrame>,
}

/// What a widget shows as text, with its size and colour.
fn shown(widget: &Widget) -> (String, f32, [f32; 4]) {
    match widget {
        Widget::Text {
            text,
            size_px,
            color,
        } => (text.clone(), *size_px, *color),
        Widget::Button { label, enabled, .. } => (
            label.clone(),
            CONTROL_TEXT_PX,
            [1.0, 1.0, 1.0, if *enabled { 1.0 } else { 0.5 }],
        ),
        Widget::Progress { fraction, label } => (
            format!("{label} {:.0}%", fraction.clamp(0.0, 1.0) * 100.0),
            CONTROL_TEXT_PX,
            [1.0, 1.0, 1.0, 1.0],
        ),
    }
}

/// Where a widget's node goes. Offsets are right and down from the anchor;
/// at the bottom and right edges the node's far side is pinned instead, so
/// the widget grows into the screen.
fn node_for(placed: &PlacedWidget) -> Node {
    let [x, y] = placed.offset_px;
    let mut node = Node {
        position_type: PositionType::Absolute,
        ..Node::default()
    };
    match placed.anchor {
        Anchor::TopLeft | Anchor::BottomLeft => node.left = Val::Px(x),
        Anchor::TopCenter | Anchor::Center | Anchor::BottomCenter => {
            node.left = Val::Percent(50.0);
            node.margin.left = Val::Px(x);
        }
        Anchor::TopRight | Anchor::BottomRight => node.right = Val::Px(-x),
    }
    match placed.anchor {
        Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => node.top = Val::Px(y),
        Anchor::Center => {
            node.top = Val::Percent(50.0);
            node.margin.top = Val::Px(y);
        }
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => {
            node.bottom = Val::Px(-y);
        }
    }
    node
}

/// Draws the most recently submitted interface, when it has changed.
pub(crate) fn apply_ui(
    shared: Res<SharedResource>,
    mut pool: ResMut<UiPool>,
    mut commands: Commands,
) {
    let Some(frame) = shared.0.lock().ui_frame.take() else {
        return;
    };
    if pool.last.as_ref() == Some(&frame) {
        return;
    }
    for (index, placed) in frame.widgets.iter().enumerate() {
        let (text, size_px, [r, g, b, a]) = shown(&placed.widget);
        let parts = (
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(size_px.max(1.0)),
                ..TextFont::default()
            },
            TextColor(Color::linear_rgba(r, g, b, a)),
            TextShadow {
                offset: Vec2::splat(SHADOW_OFFSET_PX),
                color: Color::linear_rgba(0.0, 0.0, 0.0, 0.8 * a),
            },
            node_for(placed),
            Visibility::Visible,
        );
        match pool.nodes.get(index) {
            Some(entity) => {
                commands.entity(*entity).insert(parts);
            }
            None => {
                let entity = commands.spawn(parts).id();
                pool.nodes.push(entity);
            }
        }
    }
    for entity in pool.nodes.iter().skip(frame.widgets.len()) {
        commands.entity(*entity).insert(Visibility::Hidden);
    }
    pool.last = Some(frame);
}
