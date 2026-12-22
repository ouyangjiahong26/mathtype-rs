//! Image backends for a laid-out equation: a rasterized RGBA buffer, PNG, SVG, EPS and EMF.
//!
//! The crate draws the box tree [`mt_layout::layout`] produces. Nothing here re-measures glyphs:
//! every glyph carries the baseline point it must be drawn at, and the outlines come straight from
//! the faces the caller supplies, so no installed font is needed.
//!
//! ```
//! use mt_core::{Math, Node};
//! use mt_layout::{layout, LayoutStyle};
//! use mt_render::metrics::FaceMetrics;
//! use mt_render::{render, RenderOptions};
//!
//! let metrics = FaceMetrics::load();
//! let math = Math::new(Node::row([Node::variable('x')]));
//! let style = LayoutStyle::display(10.0);
//! let tree = layout(&math, &metrics, &style);
//! let image = render(&tree, &style, metrics.faces(), &RenderOptions::default());
//! assert!(image.width > 0 && image.rgba.len() == image.width as usize * image.height as usize * 4);
//! ```

#![forbid(unsafe_code)]

mod emf;
mod eps;
pub mod metrics;
mod outline;
mod raster;
mod svg;

use mt_layout::constants::{PLACEHOLDER_DASH, PLACEHOLDER_STROKE};
use mt_layout::{Box as LBox, LayoutStyle};

use metrics::Faces;
use outline::{Path, glyph_path, stroke_path};
use raster::Mask;

/// How the tree is turned into pixels or points.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RenderOptions {
    /// Device pixels per point, e.g. `3.0` for a 216 dpi export.
    pub scale: f64,
    /// Padding around the ink box, in em of the full size.
    pub padding_em: f64,
    /// Ink colour, RGBA.
    pub foreground: [u8; 4],
    /// Background colour, RGBA; `None` leaves the background transparent.
    pub background: Option<[u8; 4]>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            padding_em: 0.3,
            foreground: [0, 0, 0, 255],
            background: None,
        }
    }
}

impl RenderOptions {
    /// The default options: one pixel per point, no background, black ink.
    pub fn new() -> Self {
        Self::default()
    }

    /// The options at `scale` device pixels per point.
    pub fn with_scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    /// The padding around the ink, in em of the full size.
    pub fn with_padding_em(mut self, padding_em: f64) -> Self {
        self.padding_em = padding_em;
        self
    }

    /// The ink colour.
    pub fn with_foreground(mut self, foreground: [u8; 4]) -> Self {
        self.foreground = foreground;
        self
    }

    /// The background colour, or `None` for a transparent background.
    pub fn with_background(mut self, background: Option<[u8; 4]>) -> Self {
        self.background = background;
        self
    }

    /// The padding this value stands for, the same on both axes.
    pub fn padding(&self) -> Padding {
        Padding::uniform(self.padding_em)
    }
}

/// Padding around the ink box, in em of the full size, per axis.
///
/// [`RenderOptions`] carries one value for both axes. A picture placed inline needs no side
/// padding while keeping the vertical air that places its baseline, so the functions that take a
/// [`Padding`] let the caller set the two axes apart, and [`Padding::sides`] sets the four sides
/// one by one for a picture that must fill a frame of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Padding {
    /// Padding left and right of the ink box, when [`Padding::sides_em`] is `None`. A padding
    /// built by [`Padding::sides`] carries its left and right sides in [`Padding::sides_em`]
    /// instead, and this stays at zero.
    pub horizontal_em: f64,
    /// Padding above and below the ink box, when [`Padding::sides_em`] is `None`. A padding
    /// built by [`Padding::sides`] carries its top and bottom sides in [`Padding::sides_em`]
    /// instead, and this stays at zero.
    pub vertical_em: f64,
    /// Padding of each side on its own, as `(left, top, right, bottom)` in em, when the sides
    /// differ; `None` keeps the two-axis padding above.
    pub sides_em: Option<(f64, f64, f64, f64)>,
}

impl Padding {
    /// The padding on each axis, in em of the full size.
    pub fn new(horizontal_em: f64, vertical_em: f64) -> Self {
        Self {
            horizontal_em,
            vertical_em,
            sides_em: None,
        }
    }

    /// The same padding on both axes.
    pub fn uniform(em: f64) -> Self {
        Self::new(em, em)
    }

    /// The padding of each side, `(left, top, right, bottom)`, in em of the full size.
    pub fn sides(left_em: f64, top_em: f64, right_em: f64, bottom_em: f64) -> Self {
        Self {
            horizontal_em: 0.0,
            vertical_em: 0.0,
            sides_em: Some((left_em, top_em, right_em, bottom_em)),
        }
    }

    /// The horizontal padding: both sides of a two-axis padding, or the left and right sides of a
    /// per-side padding.
    pub fn with_horizontal(mut self, em: f64) -> Self {
        if let Some((left, _, right, _)) = self.sides_em.as_mut() {
            *left = em;
            *right = em;
        } else {
            self.horizontal_em = em;
        }
        self
    }

    /// The vertical padding: both sides of a two-axis padding, or the top and bottom sides of a
    /// per-side padding.
    pub fn with_vertical(mut self, em: f64) -> Self {
        if let Some((_, top, _, bottom)) = self.sides_em.as_mut() {
            *top = em;
            *bottom = em;
        } else {
            self.vertical_em = em;
        }
        self
    }
}

/// A rendered image: `width * height` RGBA pixels, row-major from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA bytes, `width * height * 4` long.
    pub rgba: Vec<u8>,
}

/// Why a render could not be encoded.
#[derive(Debug)]
#[non_exhaustive]
pub enum RenderError {
    /// PNG encoding failed.
    Png(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::Png(message) => write!(f, "PNG encoding failed: {message}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// One drawable piece collected from the tree.
pub(crate) enum Item {
    /// A glyph outline in layout point coordinates.
    Glyph { path: Path },
    /// A rule or its dashed placeholder.
    Rule {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        depth: f64,
        dashed: bool,
    },
}

impl Item {
    /// The polygons of this item, in layout point coordinates.
    fn polygons(&self) -> Vec<Vec<[f64; 2]>> {
        match self {
            Item::Glyph { path } => path.flatten(16),
            Item::Rule {
                x,
                y,
                width,
                height,
                depth,
                dashed,
            } => rule_polygons(*x, *y, *width, *height, *depth, *dashed),
        }
    }

    /// Extend `bbox` with this item's control-point extent.
    fn extend(&self, bbox: &mut (f64, f64, f64, f64)) {
        match self {
            Item::Glyph { path } => {
                if let Some((x0, y0, x1, y1)) = path.bbox {
                    bbox.0 = bbox.0.min(x0);
                    bbox.1 = bbox.1.min(y0);
                    bbox.2 = bbox.2.max(x1);
                    bbox.3 = bbox.3.max(y1);
                }
            }
            Item::Rule {
                x,
                y,
                width,
                height,
                depth,
                ..
            } => {
                bbox.0 = bbox.0.min(*x);
                bbox.1 = bbox.1.min(*y - height);
                bbox.2 = bbox.2.max(*x + width);
                bbox.3 = bbox.3.max(*y + depth);
            }
        }
    }
}

/// Collect every glyph outline and rule in draw order.
fn collect(tree: &LBox, faces: &Faces) -> Vec<Item> {
    let mut items = Vec::new();
    tree.visit(&mut |node| match node {
        LBox::Glyph {
            ch,
            font,
            x,
            y,
            size,
            yscale,
            xscale,
            variant,
        } => {
            let Some((face, glyph)) = faces.glyph_variant(*ch, *font, *variant) else {
                return;
            };
            if let Some(path) = glyph_path(face, glyph, *x, *y, *size, *yscale, *xscale) {
                items.push(Item::Glyph { path });
            }
        }
        LBox::FenceGlyph {
            face,
            ch,
            x,
            y,
            size,
        } => {
            let Some((face, glyph)) = faces.piece_glyph(*face, *ch) else {
                return;
            };
            if let Some(path) = glyph_path(face, glyph, *x, *y, *size, 1.0, 1.0) {
                items.push(Item::Glyph { path });
            }
        }
        LBox::Stroke { points, thickness } => {
            if let Some(path) = stroke_path(points, *thickness) {
                items.push(Item::Glyph { path });
            }
        }
        LBox::Rule {
            x,
            y,
            width,
            height,
            depth,
            dashed,
        } => {
            items.push(Item::Rule {
                x: *x,
                y: *y,
                width: *width,
                height: *height,
                depth: *depth,
                dashed: *dashed,
            });
        }
        // Containers and spacing boxes have no ink of their own, and a box variant this version
        // does not know draws nothing either; the visited leaves carry all the ink.
        _ => {}
    });
    items
}

/// The ink rectangle of already-collected `items`, `(x0, y0, x1, y1)`, in points, padded by `pad`.
///
/// It is the root box's own extent, grown by every glyph outline and rule that sticks out of it.
fn ink_bounds(items: &[Item], tree: &LBox, pad: f64) -> (f64, f64, f64, f64) {
    let mut bbox = (0.0, -tree.height(), tree.width(), tree.depth());
    for item in items {
        item.extend(&mut bbox);
    }
    (bbox.0 - pad, bbox.1 - pad, bbox.2 + pad, bbox.3 + pad)
}

/// The rectangle the image covers, `(x0, y0, x1, y1)`, in points.
///
/// It is the root box's own extent, grown by every glyph outline and rule that sticks out of it,
/// then padded by [`RenderOptions::padding_em`] on all four sides.
pub fn image_bounds(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> (f64, f64, f64, f64) {
    image_bounds_with_padding(tree, style, faces, options.padding())
}

/// The rectangle the image covers, `(x0, y0, x1, y1)`, in points, with `padding` around the ink.
pub fn image_bounds_with_padding(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    padding: Padding,
) -> (f64, f64, f64, f64) {
    let items = collect(tree, faces);
    padded_bounds(&items, tree, style, padding)
}

/// The ink rectangle of `items` grown by `padding`, in points.
fn padded_bounds(
    items: &[Item],
    tree: &LBox,
    style: &LayoutStyle,
    padding: Padding,
) -> (f64, f64, f64, f64) {
    let (x0, y0, x1, y1) = ink_bounds(items, tree, 0.0);
    let size = style.size;
    let (left, top, right, bottom) = match padding.sides_em {
        Some((left, top, right, bottom)) => (left * size, top * size, right * size, bottom * size),
        None => {
            let pad_x = padding.horizontal_em * size;
            let pad_y = padding.vertical_em * size;
            (pad_x, pad_y, pad_x, pad_y)
        }
    };
    (x0 - left, y0 - top, x1 + right, y1 + bottom)
}

/// The picture a render produces: its size and where the equation's baseline sits inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageMetrics {
    /// Width in device pixels.
    pub width: u32,
    /// Height in device pixels.
    pub height: u32,
    /// Distance from the picture's bottom edge up to the equation's baseline, in points. Those
    /// below-baseline points are exactly how far a host that puts the bottom edge on the text
    /// baseline has to lower the picture.
    pub baseline: f64,
}

/// The size and baseline of the picture `options` produce, without rendering.
pub fn image_metrics(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> ImageMetrics {
    image_metrics_with_padding(tree, style, faces, options, options.padding())
}

/// The size and baseline of the picture `options` produce with `padding`, without rendering.
pub fn image_metrics_with_padding(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
    padding: Padding,
) -> ImageMetrics {
    let (x0, y0, x1, y1) = image_bounds_with_padding(tree, style, faces, padding);
    let scale = options.scale.max(0.0);
    ImageMetrics {
        width: ((x1 - x0) * scale).ceil().max(1.0) as u32,
        height: ((y1 - y0) * scale).ceil().max(1.0) as u32,
        baseline: y1,
    }
}

/// Image dimensions in device pixels for `options`, without rendering.
pub fn image_size(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> (u32, u32) {
    let metrics = image_metrics(tree, style, faces, options);
    (metrics.width, metrics.height)
}

/// Rasterize `tree` into an RGBA image.
pub fn render(tree: &LBox, style: &LayoutStyle, faces: &Faces, options: &RenderOptions) -> Image {
    render_with_padding(tree, style, faces, options, options.padding())
}

/// Rasterize `tree` into an RGBA image with `padding` around the ink.
pub fn render_with_padding(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
    padding: Padding,
) -> Image {
    let items = collect(tree, faces);
    let bounds = padded_bounds(&items, tree, style, padding);
    let (bx0, by0, _, _) = bounds;
    let scale = options.scale.max(0.0);
    let (width, height) = (
        (((bounds.2 - bounds.0) * scale).ceil()).max(1.0) as u32,
        (((bounds.3 - bounds.1) * scale).ceil()).max(1.0) as u32,
    );

    let mut image = Image {
        width,
        height,
        rgba: vec![0u8; width as usize * height as usize * 4],
    };
    if let Some(bg) = options.background {
        for pixel in image.rgba.chunks_exact_mut(4) {
            pixel.copy_from_slice(&bg);
        }
    }

    // Rules first so glyph ink wins where the two overlap.
    for pass in 0..2 {
        for item in &items {
            let is_rule = matches!(item, Item::Rule { .. });
            if (pass == 0) != is_rule {
                continue;
            }
            let polys = to_pixels(&item.polygons(), bx0, by0, scale);
            if let Some(mask) = raster::rasterize(&polys, width, height) {
                blit(&mut image, &mask, options.foreground);
            }
        }
    }
    image
}

/// Encode `tree` as a PNG.
pub fn render_png(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    render_png_with_padding(tree, style, faces, options, options.padding())
}

/// Encode `tree` as a PNG with `padding` around the ink.
pub fn render_png_with_padding(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
    padding: Padding,
) -> Result<Vec<u8>, RenderError> {
    let image = render_with_padding(tree, style, faces, options, padding);
    let mut buffer = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buffer, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| RenderError::Png(e.to_string()))?;
        writer
            .write_image_data(&image.rgba)
            .map_err(|e| RenderError::Png(e.to_string()))?;
    }
    Ok(buffer)
}

/// Serialise `tree` as an EPS document.
///
/// Coordinates are points and independent of [`RenderOptions::scale`]; the padding and the
/// foreground colour are honoured, the background is not (EPS has no page colour).
pub fn render_eps(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> String {
    let items = collect(tree, faces);
    let bounds = padded_bounds(&items, tree, style, options.padding());
    eps::render(&items, bounds, options.foreground)
}

/// Serialise `tree` as a self-contained SVG document.
///
/// Glyphs are written as filled outline paths, not as text, so the picture carries the MathType
/// letter shapes without the fonts being installed on the viewing machine. `scale` is ignored:
/// the document uses points and scales in the viewer. The padding and the colours are
/// honoured.
pub fn render_svg(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> String {
    let items = collect(tree, faces);
    let bounds = padded_bounds(&items, tree, style, options.padding());
    svg::render(&items, bounds, options.foreground, options.background)
}

/// Serialise `tree` as an Enhanced Metafile.
///
/// The picture carries the same vector shapes as the EPS: glyph outlines as Bézier paths and
/// rules as polygons, filled with the foreground colour. Device units carry a fraction of a
/// point, so narrow strokes survive a picture laid out at a small size, while the frame and the
/// declared physical size still match [`image_size`] at `scale` 1. The padding and the foreground
/// colour are honoured, the background is not.
pub fn render_emf(
    tree: &LBox,
    style: &LayoutStyle,
    faces: &Faces,
    options: &RenderOptions,
) -> Vec<u8> {
    let items = collect(tree, faces);
    let bounds = padded_bounds(&items, tree, style, options.padding());
    emf::render(&items, bounds, options.foreground)
}

/// Map layout-point polygons to image pixels.
fn to_pixels(polys: &[Vec<[f64; 2]>], bx0: f64, by0: f64, scale: f64) -> Vec<Vec<[f64; 2]>> {
    polys
        .iter()
        .map(|poly| {
            poly.iter()
                .map(|p| [(p[0] - bx0) * scale, (p[1] - by0) * scale])
                .collect()
        })
        .collect()
}

/// Blend a foreground colour through a coverage mask into `image`.
fn blit(image: &mut Image, mask: &Mask, fg: [u8; 4]) {
    for row in 0..mask.h {
        let py = mask.y0 + row as i32;
        if py < 0 || py as u32 >= image.height {
            continue;
        }
        for column in 0..mask.w {
            let px = mask.x0 + column as i32;
            if px < 0 || px as u32 >= image.width {
                continue;
            }
            let coverage = mask.cov[row as usize * mask.w as usize + column as usize];
            if coverage <= 0.0 {
                continue;
            }
            let index = (py as u32 * image.width + px as u32) as usize * 4;
            blend_pixel(&mut image.rgba[index..index + 4], fg, coverage.min(1.0));
        }
    }
}

/// Composite `fg` at coverage `coverage` over one RGBA pixel, source-over.
fn blend_pixel(dst: &mut [u8], fg: [u8; 4], coverage: f64) {
    let src_a = coverage * fg[3] as f64 / 255.0;
    if src_a <= 0.0 {
        return;
    }
    let dst_a = dst[3] as f64 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    for channel in 0..3 {
        let src = fg[channel] as f64;
        let back = dst[channel] as f64;
        let value = (src * src_a + back * dst_a * (1.0 - src_a)) / out_a;
        dst[channel] = value.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Polygons for a rule: a filled rectangle, or dashes around its outline.
fn rule_polygons(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    depth: f64,
    dashed: bool,
) -> Vec<Vec<[f64; 2]>> {
    let top = y - height;
    let bottom = y + depth;
    if !dashed {
        return vec![vec![
            [x, top],
            [x + width, top],
            [x + width, bottom],
            [x, bottom],
        ]];
    }

    let corners = [[x, top], [x + width, top], [x + width, bottom], [x, bottom]];
    let edges = [(0, 1), (1, 2), (2, 3), (3, 0)];
    let cycle = 2.0 * PLACEHOLDER_DASH;
    let half = PLACEHOLDER_STROKE / 2.0;
    let mut out = Vec::new();
    let mut travelled = 0.0;
    for (a, b) in edges {
        let start = corners[a];
        let end = corners[b];
        let length = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2)).sqrt();
        if length <= 0.0 {
            continue;
        }
        let dir = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
        let mut t = 0.0;
        while t < length {
            let phase = (travelled + t) % cycle;
            if phase < PLACEHOLDER_DASH {
                let segment = (PLACEHOLDER_DASH - phase).min(length - t);
                let p = [start[0] + dir[0] * t, start[1] + dir[1] * t];
                let q = [p[0] + dir[0] * segment, p[1] + dir[1] * segment];
                out.push(thick_segment(p, q, half));
                t += segment;
            } else {
                t += (cycle - phase).min(length - t);
            }
        }
        travelled += length;
    }
    out
}

/// A four-corner rectangle around the segment `p .. q`, `half` points thick on each side.
fn thick_segment(p: [f64; 2], q: [f64; 2], half: f64) -> Vec<[f64; 2]> {
    let dx = q[0] - p[0];
    let dy = q[1] - p[1];
    let length = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = if length > 0.0 {
        (-dy / length * half, dx / length * half)
    } else {
        (0.0, 0.0)
    };
    vec![
        [p[0] + nx, p[1] + ny],
        [q[0] + nx, q[1] + ny],
        [q[0] - nx, q[1] - ny],
        [p[0] - nx, p[1] - ny],
    ]
}
