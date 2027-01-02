//! Puts a view of the graph on the screen, and says what is under the mouse.

use gm_graph::{GROUPS, OTHERS, View, bend, head};
use gpui::{
    App, BorderStyle, Bounds, ContentMask, Font, Hsla, PathBuilder, Pixels, Point, TextAlign,
    TextRun, Window, point, px, quad, rgb, size, transparent_black,
};

/// Room for the names on each side, and around everything.
const NAMES: f32 = 110.;
const EDGE: f32 = 28.;
const ZOOM: [f32; 2] = [0.05, 4.];
/// Larger than this a small picture looks like a mistake.
const LARGEST_FIT: f32 = 1.5;
const LETTERS: f32 = 12.;
const FADED: f32 = 0.14;
/// A small circle is easier to hit with some room around it.
const REACH: f32 = 5.;

/// The part of the picture that is seen: the place in its middle, and how many pixels a unit has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub middle: [f32; 2],
    pub zoom: f32,
}

impl Camera {
    /// Everything, as large as it fits.
    pub fn fit(view: &View, bounds: Bounds<Pixels>) -> Self {
        let [left, top, width, height] = view.area().map(units);
        let room = |side: Pixels, less: f32| (f32::from(side) - less).max(50.);
        let zoom = (room(bounds.size.width, (NAMES + EDGE) * 2.) / width.max(1.))
            .min(room(bounds.size.height, EDGE * 2.) / height.max(1.))
            .clamp(ZOOM[0], LARGEST_FIT);
        Self {
            middle: [left + width / 2., top + height / 2.],
            zoom,
        }
    }

    pub fn on_screen(&self, at: [f32; 2], bounds: Bounds<Pixels>) -> Point<Pixels> {
        let part = |axis: usize| px((at[axis] - self.middle[axis]) * self.zoom);
        bounds.center() + point(part(0), part(1))
    }

    fn in_picture(&self, at: Point<Pixels>, bounds: Bounds<Pixels>) -> [f32; 2] {
        let from = at - bounds.center();
        let part = |pixels: Pixels, axis: usize| f32::from(pixels) / self.zoom + self.middle[axis];
        [part(from.x, 0), part(from.y, 1)]
    }

    /// Closer or further away, while what is at `about` stays there.
    pub fn zoomed(&self, factor: f32, about: Point<Pixels>, bounds: Bounds<Pixels>) -> Self {
        let zoom = (self.zoom * factor).clamp(ZOOM[0], ZOOM[1]);
        let still = self.in_picture(about, bounds);
        let moved =
            |axis: usize| still[axis] + (self.middle[axis] - still[axis]) * self.zoom / zoom;
        Self {
            middle: [moved(0), moved(1)],
            zoom,
        }
    }

    pub fn moved(&self, by: Point<Pixels>) -> Self {
        Self {
            middle: [
                self.middle[0] - f32::from(by.x) / self.zoom,
                self.middle[1] - f32::from(by.y) / self.zoom,
            ],
            ..*self
        }
    }

    /// The circle under the mouse.
    pub fn hit(&self, view: &View, at: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<usize> {
        let [x, y] = self.in_picture(at, bounds);
        let reach = REACH / self.zoom;
        let away = |middle: [i32; 2]| {
            let [a, b] = middle.map(units);
            ((a - x).powi(2) + (b - y).powi(2)).sqrt()
        };
        let things = view.things.iter().enumerate();
        things
            .map(|(number, thing)| (number, away(thing.at) - units(thing.radius)))
            .filter(|(_, gap)| *gap <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(number, _)| number)
    }
}

/// Which things and links stand out.
#[derive(Clone, Debug, Default)]
pub struct Light {
    /// Under the mouse, or else chosen: it and its neighbours are lit.
    pub focus: Option<usize>,
    /// Only this group.
    pub group: Option<usize>,
    /// Have a ring: what the picture is about, and what is chosen.
    pub rings: Vec<usize>,
}

impl Light {
    /// For each thing whether it is lit, and for each link whether it stands out (`Some(true)`),
    /// is as always, or fades (`Some(false)`).
    fn of(&self, view: &View) -> (Vec<bool>, Vec<Option<bool>>) {
        let mut lit: Vec<bool> = view
            .things
            .iter()
            .enumerate()
            .map(|(at, thing)| match (self.focus, self.group) {
                (Some(focus), _) => at == focus,
                (None, Some(group)) => thing.group == group,
                (None, None) => true,
            })
            .collect();
        let links = view
            .links
            .iter()
            .map(|link| match (self.focus, self.group) {
                (Some(focus), _) => {
                    let mine = link.from == focus || link.to == focus;
                    if mine {
                        lit[link.from] = true;
                        lit[link.to] = true;
                    }
                    Some(mine)
                }
                (None, Some(group)) => {
                    let inside = |at: usize| view.things[at].group == group;
                    (!inside(link.from) || !inside(link.to)).then_some(false)
                }
                (None, None) => None,
            })
            .collect();
        (lit, links)
    }
}

/// Colours that do not depend on the group.
#[derive(Clone, Debug)]
pub struct Look {
    pub dark: bool,
    pub ink: Hsla,
    pub page: Hsla,
    pub ring: Hsla,
    pub font: Font,
}

pub fn group_colour(group: usize, dark: bool) -> Hsla {
    rgb(GROUPS.get(group).unwrap_or(&OTHERS)[usize::from(dark)]).into()
}

pub struct Shown<'a> {
    pub view: &'a View,
    /// Where each thing is now, while it is on its way.
    pub places: &'a [[f32; 2]],
    /// From 0 to 1, for what was not there before.
    pub new: &'a [f32],
    pub camera: Camera,
    pub light: &'a Light,
    pub look: &'a Look,
}

impl Shown<'_> {
    /// How many names had room.
    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> usize {
        let (lit, links) = self.light.of(self.view);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.links(&links, bounds, window);
            self.circles(&lit, bounds, window);
            self.names(&lit, bounds, window, cx)
        })
    }

    fn radius(&self, at: usize) -> f32 {
        (units(self.view.things[at].radius) * self.camera.zoom).max(2.)
    }

    /// Lines that look the same are one shape, because a shape costs more than a line.
    fn links(&self, states: &[Option<bool>], bounds: Bounds<Pixels>, window: &mut Window) {
        let thin = self.camera.zoom.clamp(0.6, 1.4);
        for (state, strength, width) in [
            (Some(false), FADED * 0.6, 1.),
            (None, 0.32, 1.),
            (Some(true), 0.85, 1.6),
        ] {
            let stroke = || PathBuilder::stroke(px(width * thin));
            let mut lines = [stroke(), stroke().dash_array(&[px(4.), px(4.)])];
            let mut heads = PathBuilder::fill();
            let mut any = false;
            for (number, link) in self.view.links.iter().enumerate() {
                if states[number] != state {
                    continue;
                }
                any = true;
                let end = |at: usize| {
                    let at = self.camera.on_screen(self.places[at], bounds);
                    [f32::from(at.x), f32::from(at.y)]
                };
                let (from, to) = (end(link.from), end(link.to));
                let by = bend(from, to, number);
                let line = &mut lines[usize::from(!link.in_statement)];
                line.move_to(pixels(from));
                line.curve_to(pixels(to), pixels(by));
                let size = 7. * thin;
                if let Some(corners) = head(by, to, self.radius(link.to) + 2., size) {
                    heads.add_polygon(&corners.map(pixels), true);
                }
            }
            if !any {
                continue;
            }
            let colour = self.look.ink.opacity(strength);
            for shape in lines.into_iter().chain([heads]) {
                // A shape without lines paints nothing.
                if let Ok(path) = shape.build() {
                    window.paint_path(path, colour);
                }
            }
        }
    }

    fn circles(&self, lit: &[bool], bounds: Bounds<Pixels>, window: &mut Window) {
        window.paint_layer(|window| {
            for (at, thing) in self.view.things.iter().enumerate() {
                let (middle, radius) = (
                    self.camera.on_screen(self.places[at], bounds),
                    self.radius(at),
                );
                let shape = |radius: f32| {
                    let side = px(radius * 2.);
                    Bounds::centered_at(middle, size(side, side))
                };
                let mut circle = |radius: f32, inside: Hsla, width: f32, edge: Hsla| {
                    window.paint_quad(quad(
                        shape(radius),
                        px(radius),
                        inside,
                        px(width),
                        edge,
                        BorderStyle::Solid,
                    ));
                };
                if self.light.rings.contains(&at) {
                    circle(radius + 5., transparent_black(), 2., self.look.ring);
                }
                let strength = if lit[at] { 1. } else { FADED } * self.new[at];
                let colour = group_colour(thing.group, self.look.dark).opacity(strength);
                // The page shows around each, so that two that touch stay two.
                circle(radius + 1.5, self.look.page, 0., transparent_black());
                circle(radius, colour, 0., transparent_black());
            }
        });
    }

    fn names(
        &self,
        lit: &[bool],
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> usize {
        // On its way a name would flicker.
        if self.new.iter().any(|part| *part < 1.) {
            return 0;
        }
        let must: Vec<usize> = match self.light.focus {
            Some(focus) => std::iter::once(focus)
                .chain(self.light.rings.clone())
                .collect(),
            None => self.light.rings.clone(),
        };
        let may = |at: usize| lit[at];
        let corner = |at: Point<Pixels>| {
            let at = self.camera.in_picture(at, bounds);
            at.map(|value| value * self.camera.zoom)
        };
        let ([left, top], [right, bottom]) = (corner(bounds.origin), corner(bounds.bottom_right()));
        let within = [left, top, right, bottom];
        let labels = self
            .view
            .labels(LETTERS, self.camera.zoom, within, &must, may);
        let size = px(LETTERS);
        for label in &labels {
            let middle = self.camera.on_screen(self.places[label.thing], bounds);
            if !bounds.contains(&middle) {
                continue;
            }
            let corner = middle + pixels(label.from_middle);
            let text = self.view.things[label.thing].short();
            let run = TextRun {
                len: text.len(),
                font: self.look.font.clone(),
                color: self.look.ink,
                background_color: Some(self.look.page.opacity(0.7)),
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(text.into(), size, &[run], None);
            let height = size * 1.2;
            // A name that cannot be painted leaves its circle, which still says it below.
            let _ = line.paint_background(corner, height, TextAlign::Left, None, window, cx);
            let _ = line.paint(corner, height, TextAlign::Left, None, window, cx);
        }
        labels.len()
    }
}

pub fn units(thousandths: i32) -> f32 {
    thousandths as f32 / 1000.
}

fn pixels([x, y]: [f32; 2]) -> Point<Pixels> {
    point(px(x), px(y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_graph::{Thing, Tie};

    fn view() -> View {
        let thing = |x: i32, group| Thing {
            node: 0,
            name: "a".into(),
            kind: "theorem",
            group,
            named_by: 0,
            names: 0,
            at: [x, 100_000],
            radius: 10_000,
        };
        let link = |from, to| Tie {
            from,
            to,
            in_statement: true,
        };
        View {
            things: vec![thing(100_000, 0), thing(300_000, 0), thing(500_000, 1)],
            links: vec![link(0, 1), link(1, 2)],
            ..View::default()
        }
    }

    fn bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(20.)), size(px(900.), px(600.)))
    }

    #[test]
    fn everything_fits_and_the_mouse_finds_what_it_points_at() {
        let (view, bounds) = (view(), bounds());
        let camera = Camera::fit(&view, bounds);
        for (at, thing) in view.things.iter().enumerate() {
            let place = camera.on_screen(thing.at.map(units), bounds);
            assert!(bounds.contains(&place));
            assert_eq!(camera.hit(&view, place, bounds), Some(at));
        }
        assert_eq!(camera.hit(&view, bounds.origin, bounds), None);
    }

    #[test]
    fn zooming_keeps_what_is_under_the_mouse() {
        let (view, bounds) = (view(), bounds());
        let camera = Camera::fit(&view, bounds);
        let place = camera.on_screen([300., 100.], bounds);
        let closer = camera.zoomed(1.3, place, bounds);
        let after = closer.on_screen([300., 100.], bounds);
        assert!((after - place).magnitude() < 0.01 && closer.zoom > camera.zoom);
        assert!(camera.zoomed(1e9, place, bounds).zoom <= ZOOM[1]);
        let moved = camera.moved(point(px(30.), px(-4.)));
        let after = moved.on_screen([300., 100.], bounds);
        assert!((after - place - point(px(30.), px(-4.))).magnitude() < 0.01);
    }

    #[test]
    fn light_falls_on_neighbours_or_on_one_group() {
        let view = view();
        let light = |focus, group| {
            let light = Light {
                focus,
                group,
                rings: Vec::new(),
            };
            light.of(&view)
        };
        assert_eq!(
            light(Some(0), None),
            (vec![true, true, false], vec![Some(true), Some(false)])
        );
        assert_eq!(
            light(None, Some(0)),
            (vec![true, true, false], vec![None, Some(false)])
        );
        assert_eq!(light(None, None), (vec![true; 3], vec![None, None]));
    }
}
