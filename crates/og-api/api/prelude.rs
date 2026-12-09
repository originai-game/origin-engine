#![og::package("@origingame/engine")]
//! The Origin Engine API. Game code declares components and systems, and reads the world through typed views over engine memory.
//! Every failure is a returned Result; desc objects may omit any field; nothing reads the wall clock inside a tick.

/// metres
#[og::unit]
pub struct m;

/// seconds of simulation time
#[og::unit]
pub struct s;

/// milliseconds
#[og::unit]
pub struct ms;

/// radians: every rotation, heading, yaw, joint or steering limit, arc, uv rotation and cone; a cone is given as its half-angle
#[og::unit]
pub struct rad;

/// degrees: a field of view (the full angle), a slope, the sky's angles (the sun's path, disc sizes, the aurora), camera roll, and the angles of post effects, styles and the art contract
#[og::unit]
pub struct deg;

/// ticks or cycles per second
#[og::unit]
pub struct hz;

/// fixed simulation steps
#[og::unit]
pub struct ticks;

/// a tick number (og.Time.tick) that marks when something happened or happens; a world checked against a fresh start (playtest restart) compares it as an offset from its own og.Time.tick, and the same value on both sides (0 for none, a never-written default such as 4294967295) as the same
#[og::unit]
pub struct tick;

/// a world time in seconds (og.Time.elapsed) that marks when something happened or happens; a world checked against a fresh start (playtest restart) compares it as an offset from its own og.Time.elapsed, and the same value on both sides as the same
#[og::unit]
pub struct time;

/// CSS pixels of the play surface, origin at the top left
#[og::unit]
pub struct cssPx;

/// pixels of an image, origin at its top left
#[og::unit]
pub struct px;

/// a fraction between 0 and 1
#[og::unit]
pub struct ratio;

/// bytes
#[og::unit]
pub struct bytes;

/// kilograms
#[og::unit]
pub struct kg;

/// newtons: the force that gives a kilogram one metre per second squared
#[og::unit]
pub struct newton;

/// newton-seconds: an impulse, the momentum that changes a kilogram's velocity by one metre per second
#[og::unit]
pub struct newtonSecond;

/// newton-metres: a torque, a newton pushing one metre from the axis it turns about
#[og::unit]
pub struct newtonMetre;

/// metres per second
#[og::unit]
pub struct mps;

/// metres per second squared
#[og::unit]
pub struct mps2;

/// radians per second
#[og::unit]
pub struct radps;

/// revolutions per minute
#[og::unit]
pub struct rpm;

/// a rate per second: the fraction of a value that decays in one second
#[og::unit]
pub struct perSecond;

/// kilograms per cubic metre (per square metre in the 2D profile)
#[og::unit]
pub struct kgPerM3;

/// square metres
#[og::unit]
pub struct m2;

/// cubic metres
#[og::unit]
pub struct m3;

/// pascals: newtons per square metre, a stress
#[og::unit]
pub struct pascal;

/// newton-seconds per square metre: an impulse spread over an area
#[og::unit]
pub struct newtonSecondPerM2;

/// decibels
#[og::unit]
pub struct db;

/// exposure stops (EV) per second of simulation time
#[og::unit]
pub struct evPerSecond;

/// beats per minute
#[og::unit]
pub struct bpm;

/// Open OGWire data: natural JavaScript values, with exact floats and typed arrays.
#[og::module(core(WireValue))]
pub mod wire {
    /// A recursive open value carried directly by OGWire's primitive tags, never a wrapper object.
    #[og::union(primitive)]
    pub enum WireValue {
        /// No value.
        Null,
        /// True or false.
        Bool(bool),
        /// An IEEE-754 number, including NaN, infinities and negative zero.
        Number(f64),
        /// UTF-8 text.
        String(String),
        /// An ordered list of open values.
        Array(List<WireValue>),
        /// Open values keyed by strings.
        Object(Map<WireValue>),
        /// A compact two-component vector, exposed as `{ x, y }`.
        Vector2(Vector2),
        /// A compact three-component vector, exposed as `{ x, y, z }`.
        Vector3(Vector3),
        /// A compact quaternion, exposed as `{ x, y, z, w }`.
        Quaternion(Quaternion),
        /// Unsigned bytes, kept distinct from an ordinary list.
        U8(Uint8Array),
        /// Signed 32-bit integers.
        I32(Int32Array),
        /// Unsigned 32-bit integers.
        U32(Uint32Array),
        /// IEEE-754 32-bit floats.
        F32(Float32Array),
        /// IEEE-754 64-bit floats.
        F64(Float64Array),
    }
}
