//! The interface port, drawn with Bevy's own interface nodes.
//!
//! The core submits a flat list of placed widgets each frame. They are kept
//! in pools of text and picture nodes that are reused from frame to frame,
//! so a screen of moving place names does not create and destroy entities.

use crate::host::SharedResource;
use crate::lettering::Letters;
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
/// How long and how thick a bar is, in logical pixels.
const BAR_PX: (f32, f32) = (140.0, 6.0);
/// How far under the lower edge of its words a bar lies, in logical pixels.
const BAR_UNDER_PX: f32 = 9.0;
/// What is behind a bar where it is not filled: red, green, blue and alpha, each 0 to 1.
const BAR_BACK: [f32; 4] = [0.0, 0.0, 0.0, 0.55];
/// The colour of what fills a bar: red, green, blue and alpha, each 0 to 1.
const BAR_FILL: [f32; 4] = [0.85, 0.87, 0.85, 0.95];
/// The same where little is left.
const BAR_FILL_LOW: [f32; 4] = [0.95, 0.35, 0.08, 0.95];
/// The share of a bar under which little is left.
const BAR_LOW: f32 = 0.25;

/// The interface port of the Bevy adapter.
///
/// Text, pictures and bars are drawn, a bar under its words. Buttons are
/// drawn as their text only, and report no presses yet.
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
    /// What lies behind each bar, and what fills it.
    bars: Vec<[Entity; 2]>,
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
    let control_px = CONTROL_TEXT_PX * (1.0 + enlarged.max(-0.5));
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

/// The two parts of a bar under its words, what lies behind it and what fills it: where each
/// goes and its colour.
fn bar(placed: &PlacedWidget, fraction: f32, enlarged: f32) -> [(Node, BackgroundColor); 2] {
    let larger = 1.0 + enlarged.max(-0.5);
    let (long, thick) = (BAR_PX.0 * larger, BAR_PX.1 * larger);
    let full = fraction.clamp(0.0, 1.0);
    let down = match placed.anchor {
        // These say where the lower edge of the words is.
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => BAR_UNDER_PX * larger,
        // And these the upper.
        _ => (CONTROL_TEXT_PX + BAR_UNDER_PX) * larger,
    };
    let [x, y] = placed.offset_px;
    let mut behind = node_for(&PlacedWidget {
        offset_px: [x, y + down],
        ..placed.clone()
    });
    behind.width = Val::Px(long);
    behind.height = Val::Px(thick);
    behind.border_radius = BorderRadius::all(Val::Px(thick * 0.5));
    let mut fills = behind.clone();
    fills.width = Val::Px(long * full);
    let fill = if full < BAR_LOW {
        BAR_FILL_LOW
    } else {
        BAR_FILL
    };
    let coloured = |[r, g, b, a]: [f32; 4]| BackgroundColor(Color::linear_rgba(r, g, b, a));
    [(behind, coloured(BAR_BACK)), (fills, coloured(fill))]
}

/// Draws the most recently submitted interface, when it has changed.
pub(crate) fn apply_ui(
    shared: Res<SharedResource>,
    letters: Res<Letters>,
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
    let mut bars = 0;
    for (order, placed) in frame.widgets.iter().enumerate() {
        // Later ones lie on top, pictures and text alike.
        // Two layers each, for what fills a bar lies on what is behind it.
        let under = GlobalZIndex(order as i32 * 2);
        let layer = GlobalZIndex(order as i32 * 2 + 1);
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
        if let Widget::Progress { fraction, .. } = &placed.widget {
            let [(behind, dark), (fills, light)] = bar(placed, *fraction, frame.enlarged);
            let parts = [
                (behind, dark, under, Visibility::Visible),
                (fills, light, layer, Visibility::Visible),
            ];
            match pool.bars.get(bars) {
                Some(entities) => {
                    for (entity, part) in entities.iter().zip(parts) {
                        commands.entity(*entity).insert(part);
                    }
                }
                None => {
                    let entities = parts.map(|part| commands.spawn(part).id());
                    pool.bars.push(entities);
                }
            }
            bars += 1;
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
        let (font, text) = letters.of(&text);
        let parts = (
            Text::new(text),
            TextFont {
                font,
                font_size: FontSize::Px(whole_px(size_px)),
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
    for entity in pool.bars.iter().skip(bars).flatten() {
        commands.entity(*entity).insert(Visibility::Hidden);
    }
    for picture in pool.pictures.iter().skip(pictures) {
        commands.entity(picture.node).insert(Visibility::Hidden);
    }
    pool.last = Some(frame);
}

/// The size letters are drawn at, in whole pixels and never larger than was asked for. Bevy draws a sheet of
/// letters of a megabyte for every size and keeps it, so a size that changes a little in every frame,
/// such as that of a name over someone who walks away, took all the memory a page has within minutes.
fn whole_px(size_px: f32) -> f32 {
    (size_px + 0.01).floor().max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_drawn_at_few_sizes_and_never_larger_than_asked_for() {
        let sizes: std::collections::BTreeSet<u32> = (0_u16..=500)
            .map(|step| whole_px(10.0 + 0.01 * f32::from(step)) as u32)
            .collect();
        assert_eq!(
            sizes.into_iter().collect::<Vec<_>>(),
            [10, 11, 12, 13, 14, 15]
        );
        assert_eq!(whole_px(16.999_999), 17.0);
        assert_eq!(whole_px(0.0), 1.0);
    }

    #[test]
    fn a_bar_is_as_long_as_its_share_and_warns_when_low() {
        let placed = PlacedWidget {
            anchor: Anchor::BottomCenter,
            offset_px: [-160.0, -64.0],
            widget: Widget::Progress {
                fraction: 0.5,
                label: "Health".to_owned(),
            },
        };
        let [(behind, _), (half, usual)] = bar(&placed, 0.5, 0.0);
        assert_eq!(behind.width, Val::Px(BAR_PX.0));
        assert_eq!(half.width, Val::Px(BAR_PX.0 * 0.5));
        assert_eq!(half.bottom, behind.bottom);
        let [_, (over, _)] = bar(&placed, 7.0, 0.0);
        assert_eq!(over.width, behind.width);
        let [_, (_, warning)] = bar(&placed, 0.1, 0.0);
        assert_ne!(warning, usual);
        let [(large, _), _] = bar(&placed, 0.5, 1.0);
        assert_eq!(large.width, Val::Px(BAR_PX.0 * 2.0));
    }
}
