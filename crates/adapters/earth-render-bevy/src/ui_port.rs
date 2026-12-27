//! The interface port, drawn with Bevy's own interface nodes.
//!
//! The core submits a flat list of placed widgets each frame. They are kept
//! in pools of text and picture nodes that are reused from frame to frame,
//! so a screen of moving place names does not create and destroy entities.

use crate::host::SharedResource;
use crate::shared::SharedHandle;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::FontSize;
use ow_port_ui::{Anchor, PlacedWidget, UiCapabilities, UiError, UiEvent, UiFrame, UiPort, Widget};

/// The most widgets drawn in one frame.
const MAX_WIDGETS: usize = 256;
/// How far a text's shadow is offset, in logical pixels. The shadow keeps
/// light text readable over light ground.
const SHADOW_OFFSET_PX: f32 = 1.0;
/// How far what is behind a text goes past it, to the sides and up and down, in logical
/// pixels.
const BACKING_PAST_PX: (f32, f32) = (4.0, 1.0);
/// The size of text on buttons and beside bars, in logical pixels.
const CONTROL_TEXT_PX: f32 = 16.0;

/// The interface port of the Bevy adapter.
///
/// Text and pictures are drawn. Buttons and progress bars are drawn as
/// their text only, and report no presses yet.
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
        frame.check_images()?;
        self.shared.lock().ui_frame = Some(frame);
        Ok(())
    }

    fn poll(&mut self) -> Vec<UiEvent> {
        std::mem::take(&mut self.shared.lock().ui_events)
    }
}

/// A picture node, the picture it shows and which revision of it.
struct Picture {
    node: Entity,
    image: Handle<Image>,
    /// Width, height and revision of what the image holds.
    shows: (u32, u32, u64),
}

/// The nodes that exist, in the order widgets are assigned to them.
#[derive(Resource, Default)]
pub(crate) struct UiPool {
    nodes: Vec<Entity>,
    pictures: Vec<Picture>,
    last: Option<UiFrame>,
}

/// A picture for the interface from plain red, green, blue and alpha bytes.
fn build_picture(width_px: u32, height_px: u32, rgba: &[u8]) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// What a widget shows as text, with its size and colour. What says no size is
/// drawn larger than usual by the share `enlarged`.
fn shown(widget: &Widget, enlarged: f32) -> (String, f32, [f32; 4]) {
    let control_px = CONTROL_TEXT_PX * (1.0 + enlarged.max(0.0));
    match widget {
        Widget::Text {
            text,
            size_px,
            color,
        } => (text.clone(), *size_px, *color),
        Widget::Button { label, enabled, .. } => (
            label.clone(),
            control_px,
            [1.0, 1.0, 1.0, if *enabled { 1.0 } else { 0.5 }],
        ),
        Widget::Progress { fraction, label } => (
            format!("{label} {:.0}%", fraction.clamp(0.0, 1.0) * 100.0),
            control_px,
            [1.0, 1.0, 1.0, 1.0],
        ),
        // Pictures have their own nodes.
        Widget::Image { .. } => (String::new(), CONTROL_TEXT_PX, [0.0; 4]),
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

/// The same for a text, with room round it for what is behind it. The text itself stays where
/// it would be.
fn node_for_text(placed: &PlacedWidget) -> Node {
    let (aside, over) = BACKING_PAST_PX;
    let [x, y] = placed.offset_px;
    let x = match placed.anchor {
        Anchor::TopRight | Anchor::BottomRight => x + aside,
        _ => x - aside,
    };
    let y = match placed.anchor {
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => y + over,
        _ => y - over,
    };
    let mut node = node_for(&PlacedWidget {
        offset_px: [x, y],
        ..placed.clone()
    });
    node.padding = UiRect::axes(Val::Px(aside), Val::Px(over));
    node.border_radius = BorderRadius::all(Val::Px(aside));
    node
}

/// Draws the most recently submitted interface, when it has changed.
pub(crate) fn apply_ui(
    shared: Res<SharedResource>,
    mut pool: ResMut<UiPool>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Some(frame) = shared.0.lock().ui_frame.take() else {
        return;
    };
    if pool.last.as_ref() == Some(&frame) {
        return;
    }
    let pool = &mut *pool;
    let [r, g, b, a] = frame.backing;
    let backing = BackgroundColor(Color::linear_rgba(r, g, b, a));
    let mut texts = 0;
    let mut pictures = 0;
    for (order, placed) in frame.widgets.iter().enumerate() {
        // Later ones lie on top, pictures and text alike.
        let layer = GlobalZIndex(order as i32);
        if let Widget::Image {
            width_px,
            height_px,
            revision,
            rgba,
        } = &placed.widget
        {
            let shows = (*width_px, *height_px, *revision);
            let mut node = node_for(placed);
            node.width = Val::Px(*width_px as f32);
            node.height = Val::Px(*height_px as f32);
            match pool.pictures.get_mut(pictures) {
                Some(picture) => {
                    if picture.shows != shows {
                        // A new asset, so the old picture is dropped whole.
                        picture.image = images.add(build_picture(*width_px, *height_px, rgba));
                        picture.shows = shows;
                    }
                    commands.entity(picture.node).insert((
                        ImageNode::new(picture.image.clone()),
                        node,
                        layer,
                        Visibility::Visible,
                    ));
                }
                None => {
                    let image = images.add(build_picture(*width_px, *height_px, rgba));
                    let entity = commands
                        .spawn((
                            ImageNode::new(image.clone()),
                            node,
                            layer,
                            Visibility::Visible,
                        ))
                        .id();
                    pool.pictures.push(Picture {
                        node: entity,
                        image,
                        shows,
                    });
                }
            }
            pictures += 1;
            continue;
        }
        let index = texts;
        texts += 1;
        let (text, size_px, [r, g, b, a]) = shown(&placed.widget, frame.enlarged);
        // Nothing is behind words that are not there.
        let visibility = if text.is_empty() {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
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
            node_for_text(placed),
            backing,
            layer,
            visibility,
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
    for entity in pool.nodes.iter().skip(texts) {
        commands.entity(*entity).insert(Visibility::Hidden);
    }
    for picture in pool.pictures.iter().skip(pictures) {
        commands.entity(picture.node).insert(Visibility::Hidden);
    }
    pool.last = Some(frame);
}
