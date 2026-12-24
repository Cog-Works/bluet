use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, BoxShadow, ClickEvent, Corners, CursorStyle,
    Div, Element, ElementId, Entity, FontWeight, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, RenderImage, SharedString, Style, Styled, Window, div, point,
    prelude::*, px, relative, svg,
};
use image::{Frame, RgbaImage};

use crate::dither::{DitherOptions, DitherVariant, create_dither_texture};
use crate::icons::Icon;
use crate::input::TextInput;
use crate::theme::C;

type ClickCallback = Arc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub fn t(content: impl Into<SharedString>, size: f32, color: Hsla, weight: f32) -> Div {
    div()
        .font_family("Geist")
        .text_size(px(size))
        .line_height(px(size * 1.3))
        .font_weight(FontWeight(weight))
        .text_color(color)
        .child(content.into())
}

pub fn m(content: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div()
        .font_family("Geist Mono")
        .text_size(px(size))
        .line_height(px(size * 1.3))
        .text_color(color)
        .child(content.into())
}

pub fn icon(name: Icon, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path(name.path())
        .text_color(color)
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
}

/// The label and the filled portion always show the current reading. Only
/// the highlight moves, and only once when a different device is inspected.
pub fn battery_gauge(name: Icon, battery: u8, device_id: &str, reduce_motion: bool) -> Div {
    let percentage = battery.min(100);
    let face = div().absolute().size_full();
    let ring = if reduce_motion || percentage == 0 {
        face.child(dial(percentage, 1.0)).into_any_element()
    } else {
        face.with_animation(
            SharedString::from(format!("charge-{device_id}")),
            Animation::new(Duration::from_millis(600)).with_easing(gpui::ease_in_out),
            move |el, phase| el.child(dial(percentage, phase)),
        )
        .into_any_element()
    };
    div()
        .relative()
        .size(px(156.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(ring)
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .size(px(98.0))
                .rounded_full()
                .border_1()
                .border_color(C::border())
                .bg(C::panel())
                .child(icon(name, 22.0, C::muted()))
                .child(t(format!("{percentage}%"), 25.0, C::fg(), 600.0))
                .child(t("Battery", 12.0, C::muted(), 400.0)),
        )
}

fn dial(percentage: u8, phase: f32) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let segment = |index: u8, radius: f32| {
                let angle = std::f32::consts::TAU * f32::from(index) / 100.0;
                center + point(px(radius * angle.sin()), px(-radius * angle.cos()))
            };
            let mut ticks = gpui::PathBuilder::stroke(px(1.0));
            for i in 0..100 {
                ticks.move_to(segment(i, 71.0));
                ticks.line_to(segment(i, if i % 5 == 0 { 77.0 } else { 73.0 }));
            }
            if let Ok(path) = ticks.build() {
                window.paint_path(path, C::subtle().opacity(0.7));
            }

            let mut band = |range: std::ops::Range<u8>, radius: f32, color: Hsla| {
                if range.is_empty() {
                    return;
                }
                let mut bars = gpui::PathBuilder::stroke(px(2.5));
                for i in range {
                    bars.move_to(segment(i, radius));
                    bars.line_to(segment(i, radius + 3.8));
                }
                if let Ok(path) = bars.build() {
                    window.paint_path(path, color);
                }
            };
            for (radius, ink) in [(53., C::blue()), (58., C::accent()), (63., C::cyan())] {
                band(0..percentage, radius, ink);
                band(percentage..100, radius, C::toggle_off());
                if phase < 1.0 {
                    let head = (phase * (f32::from(percentage) + 10.0)) as u8;
                    for (lag, opacity) in [(10, 0.16), (5, 0.26), (2, 0.6)] {
                        band(
                            head.saturating_sub(lag)..head.min(percentage),
                            radius,
                            gpui::white().opacity(opacity),
                        );
                    }
                }
            }
        },
    )
    .size_full()
}

pub fn divider() -> Div {
    div().h(px(1.0)).w_full().flex_shrink_0().bg(C::border())
}

#[derive(Clone, Default)]
pub struct ButtonOptions {
    pub primary: bool,
    pub small: bool,
    pub disabled: bool,
    pub justify_start: bool,
    pub full_width: bool,
    pub height: Option<f32>,
    pub padding_x: Option<f32>,
    pub gap: Option<f32>,
    pub background: Option<Hsla>,
    pub transparent: bool,
    pub border: Option<bool>,
    pub hover_background: Option<Hsla>,
    pub font_size: Option<f32>,
}

pub fn button(
    id: impl Into<ElementId>,
    options: ButtonOptions,
    on_activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    content: impl IntoElement,
) -> AnyElement {
    let callback: ClickCallback = Arc::new(on_activate);
    let disabled = options.disabled;
    let primary = options.primary;
    let small = options.small;
    let height = options.height.unwrap_or(if small { 32.0 } else { 40.0 });
    let padding_x = options.padding_x.unwrap_or(if small { 12.0 } else { 16.0 });
    let base_background =
        options
            .background
            .unwrap_or(if primary { C::accent() } else { C::raised() });
    let hover_background = options.hover_background.unwrap_or(if primary {
        C::primary_hover()
    } else {
        C::raised_hover()
    });
    let border = options.border.unwrap_or(!primary);
    let gap = options.gap.unwrap_or(8.0);
    let mut element = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(gap))
        .h(px(height))
        .px(px(padding_x))
        .flex_shrink_0()
        .rounded(px(8.0))
        .tab_stop(!disabled)
        .cursor(if disabled {
            CursorStyle::Arrow
        } else {
            CursorStyle::PointingHand
        })
        .when(options.full_width, |element| element.w_full())
        .when(options.justify_start, |element| element.justify_start())
        .when(!options.justify_start, |element| element.justify_center())
        .when(!options.transparent, |element| element.bg(base_background))
        .when(border, |element| {
            element.border_1().border_color(C::border())
        });
    if !disabled {
        element = element
            .hover(move |style| style.bg(hover_background))
            .active(move |style| style.bg(if primary { C::accent() } else { C::border() }))
            .on_click({
                let callback = callback.clone();
                move |event, window, cx| callback(event, window, cx)
            })
            .on_key_down({
                let callback = callback.clone();
                move |event, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if key == "enter" || key == "space" {
                        callback(&ClickEvent::default(), window, cx);
                    }
                }
            });
    }
    if disabled {
        element = element.opacity(0.45);
    }
    element.child(content).into_any_element()
}

pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    options: ButtonOptions,
    on_activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let size = options
        .font_size
        .unwrap_or(if options.small { 13.0 } else { 14.0 });
    let weight = if options.primary { 600.0 } else { 500.0 };
    let label = label.into();
    button(
        id,
        options.clone(),
        on_activate,
        t(
            label,
            size,
            if options.primary { C::bg() } else { C::fg() },
            weight,
        ),
    )
}

pub fn icon_button(
    id: impl Into<ElementId>,
    name: Icon,
    label: &'static str,
    on_activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let element = button(
        id,
        ButtonOptions {
            height: Some(32.0),
            padding_x: Some(10.0),
            transparent: true,
            border: Some(false),
            ..ButtonOptions::default()
        },
        on_activate,
        icon(name, 16.0, C::muted()),
    );
    let _ = label;
    element
}

pub fn toggle(
    id: impl Into<ElementId>,
    value: bool,
    disabled: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let callback: ClickCallback = Arc::new(on_toggle);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .w(px(34.0))
        .h(px(20.0))
        .p(px(3.0))
        .rounded(px(12.0))
        .flex_shrink_0()
        .tab_stop(!disabled)
        .cursor(if disabled {
            CursorStyle::Arrow
        } else {
            CursorStyle::PointingHand
        })
        .bg(if value { C::accent() } else { C::toggle_off() })
        .when(value, |element| element.justify_end())
        .when(!value, |element| element.justify_start())
        .child(div().w(px(14.0)).h(px(14.0)).rounded(px(7.0)).bg(if value {
            C::bg()
        } else {
            C::fg()
        }))
        .when(disabled, |element| element.opacity(0.4));
    if !disabled {
        element = element
            .on_click({
                let callback = callback.clone();
                move |event, window, cx| callback(event, window, cx)
            })
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "enter" || key == "space" {
                    callback(&ClickEvent::default(), window, cx);
                }
            });
    }
    element.into_any_element()
}

pub fn search_field(input: Entity<TextInput>, width: Option<f32>) -> Div {
    let mut element = div()
        .flex()
        .items_center()
        .h(px(36.0))
        .px(px(12.0))
        .gap(px(10.0))
        .bg(C::panel())
        .border_1()
        .border_color(C::border())
        .rounded(px(8.0));
    element = match width {
        Some(width) => element.w(px(width)),
        None => element.w_full(),
    };
    element
        .child(icon(Icon::Search, 16.0, C::muted()))
        .child(div().flex_1().overflow_hidden().h(px(30.0)).child(input))
}

pub fn empty_state(
    name: Icon,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> Div {
    let mut element = div()
        .flex()
        .flex_col()
        .flex_grow()
        .items_center()
        .justify_center()
        .gap(px(16.0))
        .p(px(24.0))
        .child(
            div()
                .p(px(16.0))
                .bg(C::panel())
                .rounded(px(16.0))
                .child(icon(name, 32.0, C::muted())),
        )
        .child(t(title, 20.0, C::fg(), 600.0))
        .child(
            div().text_center().max_w(px(420.0)).child(
                div()
                    .font_family("Geist")
                    .text_size(px(14.0))
                    .line_height(px(21.0))
                    .text_color(C::muted())
                    .child(description.into()),
            ),
        );
    if let Some(action) = action {
        element = element.child(action);
    }
    element
}

pub fn info_row(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    color: Hsla,
    size: f32,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(t(label, size, C::muted(), 400.0))
        .child(t(value, size, color, 400.0))
}

pub fn preference(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    value: bool,
    disabled: bool,
    id: impl Into<ElementId>,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let title = title.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_grow()
                .child(t(title, 14.0, C::fg(), 600.0))
                .child(t(subtitle, 12.0, C::muted(), 400.0)),
        )
        .child(toggle(id, value, disabled, on_toggle))
}

/// A narrow trail of drifting particles marks live discovery. Its phase is
/// decorative and independent of how many devices BlueZ has found.
fn scan_trail(phase: f32) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for i in 0..80 {
                let t = (i as f32 / 80.0 + phase).fract();
                let envelope = (std::f32::consts::PI * t).sin();
                let scatter = ((i * 37 % 79) as f32 / 39.0 - 1.0) * (1.0 - t);
                let wave = (t * std::f32::consts::TAU * 1.5).sin();
                let x = bounds.size.width * t;
                let y = bounds.size.height * (0.5 + envelope * (0.23 * wave + 0.36 * scatter));
                let size = px(if i % 4 == 0 { 2.0 } else { 1.0 });
                let particle = Bounds::new(bounds.origin + point(x, y), gpui::size(size, size));
                window.paint_quad(gpui::fill(particle, C::accent().opacity(envelope * 0.9)));
            }
        },
    )
    .size_full()
}

pub fn radar(label: impl Into<SharedString>, reduce_motion: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .when(!reduce_motion, |row| {
            row.child(div().w(px(80.)).h(px(22.)).with_animation(
                "scan-trail",
                Animation::new(Duration::from_millis(2800)).repeat(),
                |el, phase| el.child(scan_trail(phase)),
            ))
        })
        .child(icon(Icon::Radar, 14.0, C::accent()))
        .child(t(label, 12.0, C::accent(), 400.0))
}

pub fn shadow(offset_y: f32, blur: f32, alpha: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: C::shadow(alpha),
        offset: point(px(0.0), px(offset_y)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
    }]
}

// ---------------------------------------------------------------------------
// Dither layers

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct DitherKey {
    width: u32,
    height: u32,
    variant: u8,
    strength: u16,
    value: u16,
    opacity: u16,
}

static DITHER_CACHE: OnceLock<Mutex<HashMap<DitherKey, Arc<RenderImage>>>> = OnceLock::new();

fn variant_index(variant: DitherVariant) -> u8 {
    match variant {
        DitherVariant::Ambient => 0,
        DitherVariant::Selection => 1,
        DitherVariant::Halo => 2,
        DitherVariant::Button => 3,
        DitherVariant::Meter => 4,
    }
}

fn texture(options: DitherOptions) -> Arc<RenderImage> {
    let (width, height) = options.dimensions();
    let key = DitherKey {
        width,
        height,
        variant: variant_index(options.variant),
        strength: (options.strength_unit() * 100.0).round() as u16,
        value: (options.value_unit() * 100.0).round() as u16,
        opacity: (options.opacity_unit() * 100.0).round() as u16,
    };
    let cache = DITHER_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(image) = cache.lock().unwrap().get(&key) {
        return image.clone();
    }
    let generated = create_dither_texture(options);
    let buffer = RgbaImage::from_raw(generated.width, generated.height, generated.pixels)
        .expect("dither buffer matches dimensions");
    let image = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));
    let mut cache = cache.lock().unwrap();
    if cache.len() > 32 {
        cache.clear();
    }
    cache.insert(key, image.clone());
    image
}

pub struct DitherLayer {
    variant: DitherVariant,
    strength: f64,
    opacity: f64,
    value: f64,
    radius: f32,
}

impl DitherLayer {
    pub fn new(variant: DitherVariant) -> Self {
        Self {
            variant,
            strength: 1.0,
            opacity: 1.0,
            value: 1.0,
            radius: 0.0,
        }
    }

    pub fn strength(mut self, strength: f64) -> Self {
        self.strength = strength;
        self
    }

    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl IntoElement for DitherLayer {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for DitherLayer {
    type RequestLayoutState = ();
    type PrepaintState = Option<Arc<RenderImage>>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let width = f32::from(bounds.size.width).ceil() as f64;
        let height = f32::from(bounds.size.height).ceil() as f64;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        Some(texture(
            DitherOptions::new(width, height, self.variant)
                .strength(self.strength)
                .value(self.value)
                .opacity(self.opacity),
        ))
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        if let Some(image) = prepaint.take() {
            window
                .paint_image(bounds, Corners::all(px(self.radius)), image, 0, false)
                .ok();
        }
    }
}

pub fn dither_layer(variant: DitherVariant, strength: f64, opacity: f64, radius: f32) -> Div {
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .child(
            DitherLayer::new(variant)
                .strength(strength)
                .opacity(opacity)
                .radius(radius),
        )
}

pub fn dither_meter(value: f32, radius: f32) -> Div {
    div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .child(
            DitherLayer::new(DitherVariant::Meter)
                .value(value as f64)
                .radius(radius),
        )
}
