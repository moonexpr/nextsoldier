//! The engine's `nb_debug` output for what the binary does in the engine's place (an NPC's
//! vision, an actor's head): the lines its own NextBot code prints in colour, word for word, and
//! the shapes it draws (`NDebugOverlay`'s, as `debugoverlay_shared.cpp` builds them from lines and
//! triangles). Plain Rust over [`Debugger`], which the binding answers over the engine
//! (`engine::nextbot_debug_bind`). A caller asks [`Debugger::is_debugging`] first, at the moment the
//! stock code does, and writes nothing more when the answer is no.

use crate::nb_player::component::{Entity, Vector};

/// `NextBotDebugType`'s bit for `nb_debug LOOK_AT` (`NextBotDebug.h`).
pub const NEXTBOT_LOOK_AT: u32 = 0x0002;
/// `NextBotDebugType`'s bit for `nb_debug VISION`.
pub const NEXTBOT_VISION: u32 = 0x0020;

/// A colour: red, green, blue and alpha, as Source's `Color` lays it out.
pub type Rgba = [u8; 4];

/// What the stock vision prints a sighting in.
pub const GREEN: Rgba = [0, 255, 0, 255];
/// What it prints a lost sight and a refused look in.
pub const RED: Rgba = [255, 0, 0, 255];
/// What `PlayerBody` prints a look it takes in.
pub const ORANGE: Rgba = [255, 100, 0, 255];

/// What the engine's debug output asks of the engine.
pub trait Debugger {
    /// `INextBot::IsDebugging`: whether `bot` is debugged for any of `kinds` (`nb_debug`, and
    /// `nb_debug_filter` where it names others).
    fn is_debugging(&self, bot: Entity, kinds: u32) -> bool;
    /// `INextBot::GetDebugIdentifier`: "classname(#index)".
    fn identifier(&self, bot: Entity) -> String;
    /// `CBaseEntity::GetClassname`.
    fn classname(&self, entity: Entity) -> String;
    /// `CBaseEntity::entindex`.
    fn index(&self, entity: Entity) -> i32;
    /// `ConColorMsg`: a line to the server's console in `color`, with its newline.
    fn print(&self, color: Rgba, text: &str);
    /// `NDebugOverlay::Line`: drawn for `seconds` where a host's client can see it, else nothing.
    fn line(&self, from: Vector, to: Vector, color: Rgba, no_depth_test: bool, seconds: f32);
    /// `NDebugOverlay::Triangle`, as [`Debugger::line`].
    fn triangle(&self, corners: [Vector; 3], color: Rgba, no_depth_test: bool, seconds: f32);
}

fn add(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]])
}

fn sub(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]])
}

fn scale(a: Vector, by: f32) -> Vector {
    Vector([a.0[0] * by, a.0[1] * by, a.0[2] * by])
}

fn normalized(a: Vector) -> Vector {
    let length = (a.0[0] * a.0[0] + a.0[1] * a.0[1] + a.0[2] * a.0[2]).sqrt();
    if length > 0.0 {
        scale(a, 1.0 / length)
    } else {
        a
    }
}

fn cross(a: Vector, b: Vector) -> Vector {
    Vector([
        a.0[1] * b.0[2] - a.0[2] * b.0[1],
        a.0[2] * b.0[0] - a.0[0] * b.0[2],
        a.0[0] * b.0[1] - a.0[1] * b.0[0],
    ])
}

/// `NDebugOverlay::Cross3D`: three lines `size` either way of `at` along the axes.
pub fn cross3d(
    debug: &dyn Debugger,
    at: Vector,
    size: f32,
    color: Rgba,
    no_depth_test: bool,
    seconds: f32,
) {
    for axis in 0..3 {
        let mut reach = [0.0; 3];
        reach[axis] = size;
        let reach = Vector(reach);
        debug.line(
            add(at, reach),
            sub(at, reach),
            color,
            no_depth_test,
            seconds,
        );
    }
}

/// `NDebugOverlay::HorzArrow`: a flat arrow `width` wide from `from` to `to`, outlined, and filled
/// both ways where `color`'s alpha is more than none.
pub fn horz_arrow(
    debug: &dyn Debugger,
    from: Vector,
    to: Vector,
    width: f32,
    color: Rgba,
    no_depth_test: bool,
    seconds: f32,
) {
    let along = normalized(sub(to, from));
    let side = cross(along, Vector([0.0, 0.0, 1.0]));
    let radius = width / 2.0;
    let head = sub(to, scale(along, width));
    let p1 = sub(from, scale(side, radius));
    let p2 = sub(head, scale(side, radius));
    let p3 = sub(head, scale(side, width));
    let p4 = to;
    let p5 = add(head, scale(side, width));
    let p6 = add(head, scale(side, radius));
    let p7 = add(from, scale(side, radius));
    for (a, b) in [(p1, p2), (p2, p3), (p3, p4), (p4, p5), (p5, p6), (p6, p7)] {
        debug.line(a, b, color, no_depth_test, seconds);
    }
    if color[3] > 0 {
        for corners in [
            [p5, p4, p3],
            [p1, p7, p6],
            [p6, p2, p1],
            [p3, p4, p5],
            [p6, p7, p1],
            [p1, p2, p6],
        ] {
            debug.triangle(corners, color, no_depth_test, seconds);
        }
    }
}

/// `NDebugOverlay::Circle` of 16 segments about `at`, in the plane across `facing` (the stock
/// faces the host's own view; the caller gives the way it is seen from), fanned in where `color`'s
/// alpha is more than none.
pub fn circle(
    debug: &dyn Debugger,
    at: Vector,
    facing: Vector,
    radius: f32,
    color: Rgba,
    no_depth_test: bool,
    seconds: f32,
) {
    const SEGMENTS: u32 = 16;
    let facing = normalized(facing);
    // the stock's y/z plane of the view's matrix: its up, then its left
    let flat = normalized(cross(Vector([0.0, 0.0, 1.0]), facing));
    let left = if flat.0 == [0.0; 3] {
        Vector([0.0, 1.0, 0.0])
    } else {
        flat
    };
    let up = cross(facing, left);
    let start = add(at, scale(up, radius));
    let mut last;
    let mut point = start;
    for i in 1..=SEGMENTS {
        last = point;
        let angle = std::f32::consts::TAU / SEGMENTS as f32 * i as f32;
        let (sin, cos) = angle.sin_cos();
        point = add(at, add(scale(up, cos * radius), scale(left, sin * radius)));
        debug.line(last, point, color, no_depth_test, seconds);
        if color[3] > 0 && i > 1 {
            debug.triangle([start, last, point], color, no_depth_test, seconds);
        }
    }
}

/// C's `%g`: six significant digits, trailing zeros dropped, in an exponent's form below 1e-4 or
/// from 1e6.
pub fn g(value: f32) -> String {
    let value = f64::from(value);
    if value == 0.0 || !value.is_finite() {
        return format!("{value}");
    }
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let trim = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text.to_string()
        }
    };
    if !(-4..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.abs())
    } else {
        let decimals = (5 - exponent).max(0) as usize;
        trim(&format!("{value:.decimals$}"))
    }
}

/// The stock vision's line for a sighting (`IVision::UpdateKnownEntities`), green.
pub fn caught_sight(now: f64, identifier: &str, classname: &str, index: i32) -> String {
    format!("{now:3.2}: {identifier} caught sight of {classname}(#{index})\n")
}

/// Its line for a sight lost, red.
pub fn lost_sight(now: f64, identifier: &str, classname: &str, index: i32) -> String {
    format!("{now:3.2}: {identifier} Lost sight of {classname}(#{index})\n")
}

/// What a change of sight writes under `nb_debug VISION`: `who` seen at `at`, or lost (none).
/// The stock's line, and for a sighting its yellow line from `me`'s eye (asked only then) to
/// where `who` was seen, for 0.2 s. Nothing unless `me` is debugged for it.
pub fn tell_sight(
    debug: &dyn Debugger,
    now: f64,
    me: Entity,
    who: Entity,
    at: Option<Vector>,
    eye: impl FnOnce() -> Option<Vector>,
) {
    if !debug.is_debugging(me, NEXTBOT_VISION) {
        return;
    }
    let (identifier, classname, index) =
        (debug.identifier(me), debug.classname(who), debug.index(who));
    let Some(at) = at else {
        debug.print(RED, &lost_sight(now, &identifier, &classname, index));
        return;
    };
    debug.print(GREEN, &caught_sight(now, &identifier, &classname, index));
    if let Some(eye) = eye() {
        debug.line(eye, at, [255, 255, 0, 255], false, 0.2);
    }
}
