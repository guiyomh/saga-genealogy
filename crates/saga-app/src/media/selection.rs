//! Port of the rules of gramps/gui/widgets/selectionwidget.py and of the rectangle of gramps/gui/editors/editmediaref.py that do not need GTK: the zoom steps and limits of `SelectionWidget`, `scale_to_fit`, `order_coordinates`, `minimum_region`, the `Region` tests, the conversions between pixels and Gramps' proportional coordinates (`_proportional_to_real`, `_real_to_proportional`). The rule of `EditMediaRef` that an empty or whole-image rectangle is no region is `saga_usecases::media::valid_rectangle`.
//!
//! The widgets themselves are `n/a` (the interface is new); the document view of D5 (`crate::media::document_view`) draws the image and its regions with these rules.

use saga_usecases::media::valid_rectangle;

/// `RESIZE_RATIO`: one zoom step.
pub const RESIZE_RATIO: f64 = 1.5;
/// The largest zoom, in screen pixels for one pixel of the image. Saga's, in place of Gramps' `MAX_SIZE`, which stops an image at 2000 pixels on screen: a scan of 4000 pixels could not be read at half its size (`port/notes.md`, M7).
pub const MAX_SCALE: f64 = 8.0;
/// `MIN_SIZE`: zooming out stops before the image is this small.
pub const MIN_SIZE: f64 = 50.0;
/// `MIN_SELECTION_SIZE`: a drag shorter than this, in screen pixels, is a click, not a region.
pub const MIN_SELECTION_SIZE: f64 = 10.0;

/// `scale_to_fit`: the scale that fits `orig_x` × `orig_y` into `target_x` × `target_y` with its proportions kept.
pub fn scale_to_fit(orig_x: f64, orig_y: f64, target_x: f64, target_y: f64) -> f64 {
    let orig_aspect = orig_x / orig_y;
    let target_aspect = target_x / target_y;
    if orig_aspect > target_aspect {
        target_x / orig_x
    } else {
        target_y / orig_y
    }
}

/// `order_coordinates`: the rectangle (x1, y1, x2, y2) of two corners, with x1 ≤ x2 and y1 ≤ y2.
pub fn order_coordinates<T: PartialOrd + Copy>(point1: (T, T), point2: (T, T)) -> [T; 4] {
    let min = |a: T, b: T| if b < a { b } else { a };
    let max = |a: T, b: T| if b > a { b } else { a };
    [
        min(point1.0, point2.0),
        min(point1.1, point2.1),
        max(point1.0, point2.0),
        max(point1.1, point2.1),
    ]
}

/// `minimum_region`: whether the rectangle of two corners (screen pixels) is large enough to be a region.
pub fn minimum_region(point1: (f64, f64), point2: (f64, f64)) -> bool {
    (point1.0 - point2.0).abs() >= MIN_SELECTION_SIZE
        && (point1.1 - point2.1).abs() >= MIN_SELECTION_SIZE
}

/// `Region`'s tests on a rectangle (x1, y1, x2, y2) with x1 ≤ x2 and y1 ≤ y2.
pub fn contains(region: &[i32; 4], x: i32, y: i32) -> bool {
    region[0] <= x && x <= region[2] && region[1] <= y && y <= region[3]
}

/// `Region.area`.
pub fn area(region: &[i32; 4]) -> i64 {
    i64::from((region[0] - region[2]).abs()) * i64::from((region[1] - region[3]).abs())
}

/// `SelectionWidget._find_region`: the smallest region that contains the point, by index.
pub fn find_region(regions: &[[i32; 4]], x: i32, y: i32) -> Option<usize> {
    regions
        .iter()
        .enumerate()
        .filter(|(_, r)| contains(r, x, y))
        .min_by_key(|(_, r)| area(r))
        .map(|(i, _)| i)
}

/// `_proportional_to_real`: proportional coordinates (0 to 100) in pixels of an image of `size`.
pub fn proportional_to_real(size: (u32, u32), coord: (i32, i32)) -> (i64, i64) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    (
        round_half_even(f64::from(coord.0) * w / 100.0),
        round_half_even(f64::from(coord.1) * h / 100.0),
    )
}

/// `_real_to_proportional`: pixels of an image of `size` in proportional coordinates (0 to 100).
pub fn real_to_proportional(size: (u32, u32), coord: (f64, f64)) -> (i32, i32) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    (
        round_half_even(coord.0 * 100.0 / w) as i32,
        round_half_even(coord.1 * 100.0 / h) as i32,
    )
}

/// Python's `round` of a float: halves to the even neighbour.
fn round_half_even(value: f64) -> i64 {
    let rounded = value.round();
    if (value - value.trunc()).abs() == 0.5 && rounded as i64 % 2 != 0 {
        (rounded - value.signum()) as i64
    } else {
        rounded as i64
    }
}

/// `can_zoom_in`, with Saga's limit: the image is under [`MAX_SCALE`].
pub fn can_zoom_in(scale: f64) -> bool {
    scale < MAX_SCALE
}

/// What a scroll of `delta` screen pixels multiplies the scale by: a notch of a wheel is about a fifth, a trackpad is smooth.
pub fn wheel_ratio(delta: f32) -> f64 {
    (f64::from(delta) * 0.01).exp().clamp(0.5, 2.0)
}

/// What a pinch multiplies the scale by, from the change of its magnification.
pub fn pinch_ratio(delta: f32) -> f64 {
    (1.0 + f64::from(delta)).clamp(0.5, 2.0)
}

/// The pan, on one axis, that keeps the point of the image under `anchor` in its place when the scale is multiplied by `ratio`; both are measured from the centre of the frame.
pub fn pan_about(pan: f32, anchor: f32, ratio: f64) -> f32 {
    anchor - (anchor - pan) * ratio as f32
}

/// `can_zoom_out`: kept from Gramps, which tests the size one step larger, not smaller.
pub fn can_zoom_out(size: (u32, u32), scale: f64) -> bool {
    let (x, y) = (
        f64::from(size.0) * scale * RESIZE_RATIO,
        f64::from(size.1) * scale * RESIZE_RATIO,
    );
    x >= MIN_SIZE && y >= MIN_SIZE
}

/// The region of a drag on an image of `size` pixels from `start` to `end` (image pixels), when the drag on screen (`screen_start` to `screen_end`) is a region (`minimum_region`): its corners ordered, in proportional coordinates kept within the image, and not empty nor whole (`valid_rectangle`).
pub fn drag_region(
    size: (u32, u32),
    start: (f64, f64),
    end: (f64, f64),
    screen_start: (f64, f64),
    screen_end: (f64, f64),
) -> Option<[i32; 4]> {
    if !minimum_region(screen_start, screen_end) {
        return None;
    }
    let clamp = |p: (f64, f64)| {
        (
            p.0.clamp(0.0, f64::from(size.0)),
            p.1.clamp(0.0, f64::from(size.1)),
        )
    };
    let rect = order_coordinates(clamp(start), clamp(end));
    let (x1, y1) = real_to_proportional(size, (rect[0], rect[1]));
    let (x2, y2) = real_to_proportional(size, (rect[2], rect[3]));
    valid_rectangle(Some([x1, y1, x2, y2]))
}
