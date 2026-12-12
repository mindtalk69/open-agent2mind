use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::OnceLock,
    time::{Duration, Instant},
};

use a2m_geo::FleetMap;
use gpui_kit::base::{StyledExt, TestSupportExt, TestTextExt};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, button::Button, h_flex, v_flex};
use gpui_kit::{prelude::*, *};

#[cfg(not(test))]
use crate::geo_model;
#[cfg(not(test))]
use crate::geo_motion;

#[cfg(test)]
#[path = "../geo_model.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root geo model."
)]
pub(crate) mod geo_model;
#[cfg(test)]
#[path = "../geo_motion.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Standalone shell tests do not declare the root geo motion model."
)]
pub(crate) mod geo_motion;

use geo_model::{GeoScene, PinKind, SceneRow, load_feed};

enum Feed {
    NotConfigured,
    Failed(String),
    Ready {
        feed: Box<FleetMap>,
        summary: Box<GeoScene>,
    },
}

type SceneCache = Rc<RefCell<Option<((u32, u32), Rc<GeoScene>)>>>;

fn anim_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

fn circle(center: Point<Pixels>, radius: Pixels, color: Hsla) -> PaintQuad {
    fill(
        Bounds::new(
            point(center.x - radius, center.y - radius),
            size(radius * 2.0, radius * 2.0),
        ),
        color,
    )
    .corner_radii(radius)
}

pub struct GeoView {
    feed_path: Option<PathBuf>,
    feed: Feed,
    scene_cache: SceneCache,
    tick: Option<gpui_kit::Task<()>>,
}

impl GeoView {
    pub fn new(feed_path: Option<PathBuf>, _window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            feed: Self::load(&feed_path),
            feed_path,
            scene_cache: Rc::new(RefCell::new(None)),
            tick: None,
        }
    }

    #[cfg_attr(
        test,
        allow(
            dead_code,
            reason = "Test crates build the view with an explicit path."
        )
    )]
    pub fn from_env(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(geo_model::feed_path_from_env(), window, cx)
    }

    fn load(feed_path: &Option<PathBuf>) -> Feed {
        let Some(path) = feed_path else {
            return Feed::NotConfigured;
        };

        match load_feed(path) {
            Ok(feed) => {
                let summary = GeoScene::build(&feed, 1000.0, 500.0);
                Feed::Ready {
                    feed: Box::new(feed),
                    summary: Box::new(summary),
                }
            }
            Err(message) => Feed::Failed(message),
        }
    }

    fn reload(&mut self) {
        self.feed = Self::load(&self.feed_path);
        self.scene_cache.borrow_mut().take();
        self.tick.take();
    }

    fn summary_scene(&self) -> Option<&GeoScene> {
        match &self.feed {
            Feed::Ready { summary, .. } => Some(summary),
            Feed::NotConfigured | Feed::Failed(_) => None,
        }
    }

    fn ready_feed(&self) -> Option<FleetMap> {
        match &self.feed {
            Feed::Ready { feed, .. } => Some((**feed).clone()),
            Feed::NotConfigured | Feed::Failed(_) => None,
        }
    }

    #[allow(
        dead_code,
        reason = "Read by the geo view tests; other test crates include the view too."
    )]
    pub fn is_animating(&self) -> bool {
        self.tick.is_some()
    }

    fn status_text(&self, scene: Option<&GeoScene>) -> String {
        match (&self.feed, scene) {
            (Feed::NotConfigured, _) => {
                "Set A2M_GEO_FEED to a fleet-map.json written by fleet-geo-mcp (node server.mjs --feed-out <path>)"
                    .to_string()
            }
            (Feed::Failed(message), _) => message.clone(),
            (Feed::Ready { feed, .. }, Some(scene)) => {
                let mut status = format!(
                    "{} pins · {} not located · generated {}",
                    scene.pins.len(),
                    scene.unresolved.len(),
                    feed.generated_at
                );
                if scene.dropped_pins > 0 {
                    status.push_str(&format!(" · {} skipped", scene.dropped_pins));
                }
                status
            }
            (Feed::Ready { feed, .. }, None) => {
                format!("0 pins · 0 not located · generated {}", feed.generated_at)
            }
        }
    }

    fn legend_chip(label: &'static str, marker: &'static str, color: Hsla) -> impl IntoElement {
        h_flex()
            .gap_2()
            .items_center()
            .child(div().text_color(color).child(marker).test_text(marker))
            .child(div().text_sm().child(label).test_text(label))
    }

    fn unresolved_row(row: &SceneRow, cx: &Context<Self>) -> impl IntoElement {
        h_flex()
            .justify_between()
            .gap_4()
            .opacity(if row.dimmed { 0.5 } else { 1.0 })
            .child(
                div()
                    .font_medium()
                    .child(row.lane.clone().test_text(row.lane.clone())),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(row.hint.clone().test_text(row.hint.clone())),
            )
    }
}

impl Render for GeoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scene = self.summary_scene().cloned();
        let feed = self.ready_feed();
        let scene_cache = self.scene_cache.clone();
        let status = self.status_text(scene.as_ref());
        let map_label = format!(
            "World map with {} located pins",
            scene.as_ref().map_or(0, |scene| scene.pins.len())
        );

        let ocean = cx.theme().group_box;
        let land_fill = cx.theme().muted.opacity(0.5);
        let land_stroke = cx.theme().border;
        let graticule = cx.theme().border.opacity(0.25);
        let arc_color = cx.theme().primary;
        let edge_color = cx.theme().primary;
        let origin_color = cx.theme().success;
        let local_color = cx.theme().warning;
        let max_map_height = f32::from(window.viewport_size().height) * 0.6;
        let now = anim_ms();
        let reduced = cx.reduce_motion();
        let motion = !reduced
            && self
                .summary_scene()
                .is_some_and(|scene| geo_motion::frame(scene, 0.0, false).animating);
        if motion && self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.tick = None;
                    cx.notify();
                });
            }));
        }

        v_flex()
            .id("view-geo")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .p_4()
                    .gap_4()
                    .items_start()
                    .justify_between()
                    .flex_shrink_0()
                    .child(
                        v_flex()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xl()
                                    .font_semibold()
                                    .child("Geo map")
                                    .test_text("Geo map"),
                            )
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Where each model runs. EDGE is where the connection ends near you; ORIGIN is where the model runs; LOCAL is a position you set.")
                                    .test_text("Where each model runs. EDGE is where the connection ends near you; ORIGIN is where the model runs; LOCAL is a position you set."),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(status.clone().test_text(status)),
                            ),
                    )
                    .child(
                        Button::new("geo-reload")
                            .small()
                            .label("Reload")
                            .disabled(self.feed_path.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("geo-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .p_4()
                            .gap_4()
                            .child(
                                div()
                                    .id("geo-map")
                                    .test_support()
                                    .role(Role::Region)
                                    .aria_label(map_label)
                                    .relative()
                                    .w_full()
                                    .aspect_ratio(2.0)
                                    .max_h(Pixels::from(max_map_height))
                                    .overflow_hidden()
                                    .rounded(cx.theme().radius)
                                    .border_1()
                                    .border_color(cx.theme().border)
                                    .child(
                                        canvas(
                                            |bounds, _, _| bounds,
                                            {
                                                let feed = feed.clone();
                                                let scene_cache = scene_cache.clone();
                                                move |_, bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
                                                    window.paint_quad(fill(bounds, ocean));

                                                    let Some(feed) = &feed else {
                                                        return;
                                                    };

                                                    let width = f32::from(bounds.size.width).max(1.0);
                                                    let height =
                                                        f32::from(bounds.size.height).max(1.0);
                                                    let key = (
                                                        width.round() as u32,
                                                        height.round() as u32,
                                                    );
                                                    let scene = {
                                                        let mut cached = scene_cache.borrow_mut();
                                                        if cached
                                                            .as_ref()
                                                            .is_none_or(|(cached_key, _)| {
                                                                *cached_key != key
                                                            })
                                                        {
                                                            *cached = Some((
                                                                key,
                                                                Rc::new(GeoScene::build(
                                                                    feed, width, height,
                                                                )),
                                                            ));
                                                        }
                                                        cached
                                                            .as_ref()
                                                            .map(|(_, scene)| Rc::clone(scene))
                                                    };
                                                    let Some(scene) = scene else {
                                                        return;
                                                    };

                                                    let at = |x: f32, y: f32| {
                                                        bounds.origin
                                                            + point(Pixels::from(x), Pixels::from(y))
                                                    };
                                                    let map_point = |lon: f32, lat: f32| {
                                                        (
                                                            (lon + 180.0) / 360.0 * scene.width,
                                                            (90.0 - lat) / 180.0 * scene.height,
                                                        )
                                                    };

                                                    for polygon in &scene.land {
                                                        if polygon.len() < 3 {
                                                            continue;
                                                        }

                                                        let mut fill_path = PathBuilder::fill();
                                                        fill_path
                                                            .move_to(at(polygon[0].0, polygon[0].1));
                                                        for (x, y) in polygon.iter().skip(1) {
                                                            fill_path.line_to(at(*x, *y));
                                                        }
                                                        fill_path.close();
                                                        if let Ok(path) = fill_path.build() {
                                                            window.paint_path(path, land_fill);
                                                        }

                                                        let mut stroke_path =
                                                            PathBuilder::stroke(Pixels::from(1.0));
                                                        stroke_path
                                                            .move_to(at(polygon[0].0, polygon[0].1));
                                                        for (x, y) in polygon.iter().skip(1) {
                                                            stroke_path.line_to(at(*x, *y));
                                                        }
                                                        stroke_path.close();
                                                        if let Ok(path) = stroke_path.build() {
                                                            window.paint_path(path, land_stroke);
                                                        }
                                                    }

                                                    for lon in (-150..=150).step_by(30) {
                                                        let (x, _) = map_point(lon as f32, 0.0);
                                                        let mut path =
                                                            PathBuilder::stroke(Pixels::from(1.0));
                                                        path.move_to(at(x, 0.0));
                                                        path.line_to(at(x, scene.height));
                                                        if let Ok(path) = path.build() {
                                                            window.paint_path(path, graticule);
                                                        }
                                                    }

                                                    for lat in (-60..=60).step_by(30) {
                                                        let (_, y) = map_point(0.0, lat as f32);
                                                        let mut path =
                                                            PathBuilder::stroke(Pixels::from(1.0));
                                                        path.move_to(at(0.0, y));
                                                        path.line_to(at(scene.width, y));
                                                        if let Ok(path) = path.build() {
                                                            window.paint_path(path, graticule);
                                                        }
                                                    }

                                                    for arc in &scene.arcs {
                                                        for segment in &arc.segments {
                                                            if segment.len() < 2 {
                                                                continue;
                                                            }
                                                            let mut path = PathBuilder::stroke(
                                                                Pixels::from(1.5),
                                                            );
                                                            path.move_to(at(
                                                                segment[0].0,
                                                                segment[0].1,
                                                            ));
                                                            for (x, y) in segment.iter().skip(1) {
                                                                path.line_to(at(*x, *y));
                                                            }
                                                            if let Ok(path) = path.build() {
                                                                window.paint_path(
                                                                    path,
                                                                    arc_color.opacity(arc.alpha),
                                                                );
                                                            }
                                                        }
                                                    }

                                                    let frame =
                                                        geo_motion::frame(&scene, now, reduced);
                                                    for packet in &frame.packets {
                                                        for dot in packet.trail.iter().rev() {
                                                            window.paint_quad(circle(
                                                                at(dot.x, dot.y),
                                                                Pixels::from(dot.radius),
                                                                arc_color.opacity(dot.alpha),
                                                            ));
                                                        }
                                                        window.paint_quad(circle(
                                                            at(packet.head.x, packet.head.y),
                                                            Pixels::from(packet.head.radius),
                                                            arc_color.opacity(packet.head.alpha),
                                                        ));
                                                    }

                                                    const PULSE_SEGMENTS: usize = 24;
                                                    for pulse in &frame.pulses {
                                                        let color = match pulse.kind {
                                                            PinKind::Edge => edge_color,
                                                            PinKind::Origin => origin_color,
                                                            PinKind::Local => local_color,
                                                        };
                                                        let center = at(pulse.x, pulse.y);
                                                        let mut path =
                                                            PathBuilder::stroke(Pixels::from(1.5));
                                                        for i in 0..=PULSE_SEGMENTS {
                                                            let angle = i as f32
                                                                / PULSE_SEGMENTS as f32
                                                                * std::f32::consts::TAU;
                                                            let point = point(
                                                                center.x
                                                                    + Pixels::from(
                                                                        pulse.radius * angle.cos(),
                                                                    ),
                                                                center.y
                                                                    + Pixels::from(
                                                                        pulse.radius * angle.sin(),
                                                                    ),
                                                            );
                                                            if i == 0 {
                                                                path.move_to(point);
                                                            } else {
                                                                path.line_to(point);
                                                            }
                                                        }
                                                        if let Ok(path) = path.build() {
                                                            window.paint_path(
                                                                path,
                                                                color.opacity(pulse.alpha),
                                                            );
                                                        }
                                                    }

                                                    for pin in &scene.pins {
                                                        match pin.kind {
                                                            PinKind::Edge => {
                                                                let center = at(pin.x, pin.y);
                                                                let mut path = PathBuilder::stroke(
                                                                    Pixels::from(1.5),
                                                                );
                                                                for i in 0..=32 {
                                                                    let angle = i as f32 / 32.0
                                                                        * std::f32::consts::TAU;
                                                                    let point = point(
                                                                        center.x
                                                                            + Pixels::from(
                                                                                5.0 * angle.cos(),
                                                                            ),
                                                                        center.y
                                                                            + Pixels::from(
                                                                                5.0 * angle.sin(),
                                                                            ),
                                                                    );
                                                                    if i == 0 {
                                                                        path.move_to(point);
                                                                    } else {
                                                                        path.line_to(point);
                                                                    }
                                                                }
                                                                if let Ok(path) = path.build() {
                                                                    window.paint_path(
                                                                        path,
                                                                        edge_color.opacity(pin.alpha),
                                                                    );
                                                                }
                                                            }
                                                            PinKind::Origin => {
                                                                window.paint_quad(
                                                                    fill(
                                                                        Bounds::new(
                                                                            at(
                                                                                pin.x - 5.0,
                                                                                pin.y - 5.0,
                                                                            ),
                                                                            size(
                                                                                Pixels::from(10.0),
                                                                                Pixels::from(10.0),
                                                                            ),
                                                                        ),
                                                                        origin_color.opacity(pin.alpha),
                                                                    )
                                                                    .corner_radii(Pixels::from(5.0)),
                                                                );
                                                            }
                                                            PinKind::Local => {
                                                                window.paint_quad(fill(
                                                                    Bounds::new(
                                                                        at(
                                                                            pin.x - 4.5,
                                                                            pin.y - 4.5,
                                                                        ),
                                                                        size(
                                                                            Pixels::from(9.0),
                                                                            Pixels::from(9.0),
                                                                        ),
                                                                    ),
                                                                    local_color.opacity(pin.alpha),
                                                                ));
                                                            }
                                                        }
                                                    }
                                                }
                                            },
                                        )
                                        .absolute()
                                        .size_full(),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_4()
                                    .flex_wrap()
                                    .items_center()
                                    .child(Self::legend_chip("Edge", "○", edge_color))
                                    .child(Self::legend_chip("Origin", "●", origin_color))
                                    .child(Self::legend_chip("Local", "■", local_color))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Dots travel from the edge to where the model runs. Fainter means weaker evidence or older data.")
                                            .test_text(
                                                "Dots travel from the edge to where the model runs. Fainter means weaker evidence or older data.",
                                            ),
                                    ),
                            )
                            .when_some(scene, |content, scene| {
                                content.child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .font_semibold()
                                                .child("Not located")
                                                .test_text("Not located"),
                                        )
                                        .when(scene.unresolved.is_empty(), |list| {
                                            list.child(
                                                div()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child("Every lane has a location.")
                                                    .test_text("Every lane has a location."),
                                            )
                                        })
                                        .children(
                                            scene
                                                .unresolved
                                                .iter()
                                                .map(|row| Self::unresolved_row(row, cx)),
                                        ),
                                )
                            }),
                    ),
            )
    }
}
