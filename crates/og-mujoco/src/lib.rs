//! MuJoCo, the physics embodied characters are trained in, run by the
//! engine as is: a [`Model`] loaded from its MJCF and a [`Data`] stepped
//! with `mj_step`, its arrays (`qpos`, `ctrl`, `xpos`, `xquat`, ...) read and
//! written in place. MuJoCo's world stays its own (Z up); a caller turns
//! poses into the engine's frame where it draws them.
//!
//! The library is MuJoCo 3.11.0, the version training pins (mjlab 1.6.1),
//! opened at run time ([`open`]): from `MUJOCO_DIR/lib`, beside the module
//! og-mujoco is linked into (og, or the engine's native addon), beside the
//! running executable, or where `scripts/mujoco.sh` puts it. A library of another
//! version is refused. Deterministic as MuJoCo is: the same library on the
//! same machine steps the same bits from the same state.

use std::ffi::{CStr, c_char, c_int};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Arc, OnceLock};

/// The MuJoCo version the headers and the library are, as `mj_version`
/// gives it.
pub const VERSION: i32 = 3_011_000;
/// The library's file name.
#[cfg(target_os = "linux")]
pub const LIBRARY: &str = "libmujoco.so.3.11.0";
#[cfg(target_os = "macos")]
pub const LIBRARY: &str = "libmujoco.3.11.0.dylib";
#[cfg(target_os = "windows")]
pub const LIBRARY: &str = "mujoco.dll";
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub const LIBRARY: &str = "mujoco";

#[repr(C)]
struct MjModel {
    _opaque: [u8; 0],
}
#[repr(C)]
struct MjData {
    _opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Dims {
    nq: c_int,
    nv: c_int,
    nu: c_int,
    nbody: c_int,
    njnt: c_int,
    nsensor: c_int,
    nsensordata: c_int,
    timestep: f64,
}

/// The shim's functions (`src/shim.c`): linked natively; on the web, where
/// [`open`] refuses, never reached.
macro_rules! shim {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
        #[cfg(not(target_arch = "wasm32"))]
        unsafe extern "C" {
            $(fn $name($($arg: $ty),*) $(-> $ret)?;)*
        }
        $(
            #[cfg(target_arch = "wasm32")]
            #[allow(unused_variables)]
            unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
                unreachable!("MuJoCo is not in the web build")
            }
        )*
    };
}

shim! {
    fn og_mj_open(path: *const c_char, err: *mut c_char, err_len: c_int) -> c_int;
    fn og_mj_header_version() -> c_int;
    fn og_mj_self() -> *const c_char;
    fn og_mj_load(xml: *const c_char, n: c_int, err: *mut c_char, err_len: c_int)
    -> *mut MjModel;
    fn og_mj_delete_model(m: *mut MjModel);
    fn og_mj_make_data(m: *const MjModel) -> *mut MjData;
    fn og_mj_copy_data(m: *const MjModel, d: *const MjData) -> *mut MjData;
    fn og_mj_delete_data(d: *mut MjData);
    fn og_mj_step(m: *const MjModel, d: *mut MjData);
    fn og_mj_forward(m: *const MjModel, d: *mut MjData);
    fn og_mj_com(m: *const MjModel, d: *mut MjData, pos: *mut f64, vel: *mut f64);
    fn og_mj_sphere_low(m: *const MjModel, d: *const MjData, body: c_int) -> f64;
    fn og_mj_round_low(m: *const MjModel, d: *mut MjData) -> f64;
    fn og_mj_reset(m: *const MjModel, d: *mut MjData);
    fn og_mj_dims_of(m: *const MjModel) -> Dims;
    fn og_mj_name(m: *const MjModel, kind: c_int, id: c_int) -> *const c_char;
    fn og_mj_id(m: *const MjModel, kind: c_int, name: *const c_char) -> c_int;
    fn og_mj_quat2mat(mat: *mut f64, quat: *const f64);
    fn og_mj_rt_vec(res: *mut f64, r: *const f64, v: *const f64);
    fn og_mj_rt_mat(res: *mut f64, r: *const f64, m: *const f64);
    fn og_mj_sensor_adr(m: *const MjModel) -> *const c_int;
    fn og_mj_sensor_dim(m: *const MjModel) -> *const c_int;
    fn og_mj_body_parentid(m: *const MjModel) -> *const c_int;
    fn og_mj_jnt_type(m: *const MjModel) -> *const c_int;
    fn og_mj_jnt_qposadr(m: *const MjModel) -> *const c_int;
    fn og_mj_jnt_dofadr(m: *const MjModel) -> *const c_int;
    fn og_mj_jnt_bodyid(m: *const MjModel) -> *const c_int;
    fn og_mj_actuator_trnid(m: *const MjModel) -> *const c_int;
    fn og_mj_qpos0(m: *const MjModel) -> *const f64;
    fn og_mj_time(d: *const MjData) -> f64;
    fn og_mj_qpos(d: *mut MjData) -> *mut f64;
    fn og_mj_qvel(d: *mut MjData) -> *mut f64;
    fn og_mj_ctrl(d: *mut MjData) -> *mut f64;
    fn og_mj_xpos(d: *const MjData) -> *const f64;
    fn og_mj_xquat(d: *const MjData) -> *const f64;
    fn og_mj_xmat(d: *const MjData) -> *const f64;
    fn og_mj_sensordata(d: *const MjData) -> *const f64;
    fn og_mj_cvel(d: *const MjData) -> *const f64;
    fn og_mj_resets(d: *const MjData) -> c_int;
}

/// MuJoCo's rotation matrix (`mju_quat2Mat`, row major) of a quaternion
/// `w, x, y, z`, the same bits as MuJoCo's own; [`open`] first.
pub fn quat_to_mat(q: [f64; 4]) -> [f64; 9] {
    open().expect("MuJoCo is open where a model was loaded");
    let mut m = [0.0; 9];
    // SAFETY: nine numbers out, four in, the library open.
    unsafe { og_mj_quat2mat(m.as_mut_ptr(), q.as_ptr()) };
    m
}

/// Rᵀ·v for a row-major 3×3 R, by MuJoCo's own `mju_mulMatTVec`: the
/// same bits as MuJoCo's; [`open`] first.
pub fn rt_vec(r: &[f64; 9], v: [f64; 3]) -> [f64; 3] {
    open().expect("MuJoCo is open where a model was loaded");
    let mut out = [0.0; 3];
    // SAFETY: three numbers out, nine and three in, the library open.
    unsafe { og_mj_rt_vec(out.as_mut_ptr(), r.as_ptr(), v.as_ptr()) };
    out
}

/// Rᵀ·M for row-major 3×3 matrices, by MuJoCo's own `mju_mulMatTMat`.
pub fn rt_mat(r: &[f64; 9], m: &[f64; 9]) -> [f64; 9] {
    open().expect("MuJoCo is open where a model was loaded");
    let mut out = [0.0; 9];
    // SAFETY: nine numbers out, nine and nine in, the library open.
    unsafe { og_mj_rt_mat(out.as_mut_ptr(), r.as_ptr(), m.as_ptr()) };
    out
}

/// Where the library is looked for, in order.
fn candidates() -> Vec<PathBuf> {
    let mut at = Vec::new();
    if let Some(dir) = std::env::var_os("MUJOCO_DIR") {
        at.push(PathBuf::from(dir).join("lib").join(LIBRARY));
    }
    // Beside the module og-mujoco is linked into (og, or the engine's
    // native addon inside whatever program hosts it), then beside the
    // program.
    // SAFETY: a NUL-terminated module path, or null.
    let module = unsafe { og_mj_self() };
    if !module.is_null() {
        // SAFETY: we checked for null and copy the path before another call.
        let path = PathBuf::from(
            unsafe { CStr::from_ptr(module) }
                .to_string_lossy()
                .into_owned(),
        );
        if let Some(dir) = path.parent() {
            at.push(dir.join(LIBRARY));
        }
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(PathBuf::from))
    {
        at.push(dir.join(LIBRARY));
    }
    if let Some(home) = std::env::var_os("HOME") {
        at.push(
            PathBuf::from(home)
                .join(".cache/og/mujoco/mujoco-3.11.0/lib")
                .join(LIBRARY),
        );
    }
    at.dedup();
    at
}

/// Opens the library once per process: Ok once it is open, else why not
/// (each place looked, and what was wrong).
pub fn open() -> Result<(), String> {
    static OPENED: OnceLock<Result<(), String>> = OnceLock::new();
    OPENED
        .get_or_init(|| {
            if cfg!(target_arch = "wasm32") {
                return Err("MuJoCo is not in the web build".to_string());
            }
            // SAFETY: a plain function of the compiled headers.
            debug_assert_eq!(unsafe { og_mj_header_version() }, VERSION);
            let mut why = Vec::new();
            for path in candidates() {
                if !path.is_file() {
                    why.push(format!("{}: absent", path.display()));
                    continue;
                }
                let c = std::ffi::CString::new(path.to_string_lossy().as_bytes())
                    .map_err(|e| e.to_string())?;
                let mut err = [0 as c_char; 512];
                // SAFETY: a NUL-terminated path and a buffer of its length.
                if unsafe { og_mj_open(c.as_ptr(), err.as_mut_ptr(), err.len() as c_int) } == 0 {
                    return Ok(());
                }
                why.push(message(&err));
            }
            Err(format!(
                "MuJoCo 3.11.0 ({LIBRARY}) is not here; run scripts/mujoco.sh or set MUJOCO_DIR. {}",
                why.join("; ")
            ))
        })
        .clone()
}

fn message(err: &[c_char]) -> String {
    // SAFETY: the shim writes a NUL-terminated message within the buffer.
    unsafe { CStr::from_ptr(err.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

/// A compiled MJCF model: read only once loaded, shared by its [`Data`]s.
pub struct Model {
    ptr: NonNull<MjModel>,
    dims: Dims,
}

// SAFETY: nothing writes a model after mj_loadXML; MuJoCo reads it from
// any thread.
unsafe impl Send for Model {}
// SAFETY: as Send: shared reads only.
unsafe impl Sync for Model {}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: made by og_mj_load, dropped once.
        unsafe { og_mj_delete_model(self.ptr.as_ptr()) }
    }
}

/// A joint's kind, MuJoCo's `mjtJoint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Free,
    Ball,
    Slide,
    Hinge,
}

impl Model {
    /// The model an MJCF document describes, compiled; its assets are
    /// MuJoCo's primitives (no files beside it).
    pub fn from_xml(xml: &[u8]) -> Result<Model, String> {
        open()?;
        let n = c_int::try_from(xml.len()).map_err(|_| "the model is too large".to_string())?;
        let mut err = [0 as c_char; 1000];
        // SAFETY: the library is open; the buffer outlives the call.
        let m = unsafe { og_mj_load(xml.as_ptr().cast(), n, err.as_mut_ptr(), err.len() as c_int) };
        let ptr = NonNull::new(m).ok_or_else(|| message(&err))?;
        // SAFETY: a model just made.
        let dims = unsafe { og_mj_dims_of(ptr.as_ptr()) };
        Ok(Model { ptr, dims })
    }

    fn raw(&self) -> *const MjModel {
        self.ptr.as_ptr()
    }

    fn ints(&self, p: *const c_int, n: c_int) -> &[i32] {
        // SAFETY: an array of the model's of `n` ints, living as long as it.
        unsafe { std::slice::from_raw_parts(p, n as usize) }
    }

    /// The physics step, s (`opt.timestep`).
    pub fn timestep(&self) -> f64 {
        self.dims.timestep
    }
    pub fn nq(&self) -> usize {
        self.dims.nq as usize
    }
    pub fn nv(&self) -> usize {
        self.dims.nv as usize
    }
    /// Actuators: `ctrl`'s length.
    pub fn nu(&self) -> usize {
        self.dims.nu as usize
    }
    /// Bodies, the world (body 0) included.
    pub fn nbody(&self) -> usize {
        self.dims.nbody as usize
    }
    pub fn njnt(&self) -> usize {
        self.dims.njnt as usize
    }

    fn name(&self, kind: c_int, id: usize) -> Option<&str> {
        // SAFETY: id within the kind's count, checked by MuJoCo; the name
        // lives as long as the model.
        let p = unsafe { og_mj_name(self.raw(), kind, id as c_int) };
        (!p.is_null())
            // SAFETY: a NUL-terminated name, checked not null.
            .then(|| unsafe { CStr::from_ptr(p) }.to_str().ok())
            .flatten()
            .filter(|s| !s.is_empty())
    }

    fn id(&self, kind: c_int, name: &str) -> Option<usize> {
        let c = std::ffi::CString::new(name).ok()?;
        // SAFETY: a loaded model and a NUL-terminated name.
        let id = unsafe { og_mj_id(self.raw(), kind, c.as_ptr()) };
        usize::try_from(id).ok()
    }

    /// The body named `name`.
    pub fn body(&self, name: &str) -> Option<usize> {
        self.id(0, name)
    }

    /// The sensor named `name`: its first index in `sensordata` and its width.
    pub fn sensor(&self, name: &str) -> Option<(usize, usize)> {
        let s = self.id(3, name)?;
        // SAFETY: nsensor ints each.
        let adr = self.ints(unsafe { og_mj_sensor_adr(self.raw()) }, self.dims.nsensor)[s];
        // SAFETY: as above.
        let dim = self.ints(unsafe { og_mj_sensor_dim(self.raw()) }, self.dims.nsensor)[s];
        Some((adr as usize, dim as usize))
    }

    pub fn body_name(&self, body: usize) -> Option<&str> {
        self.name(0, body)
    }
    pub fn joint_name(&self, joint: usize) -> Option<&str> {
        self.name(1, joint)
    }
    pub fn actuator_name(&self, actuator: usize) -> Option<&str> {
        self.name(2, actuator)
    }

    /// Each body's parent (the world's is itself, 0).
    pub fn body_parent(&self) -> &[i32] {
        // SAFETY: nbody ints.
        self.ints(unsafe { og_mj_body_parentid(self.raw()) }, self.dims.nbody)
    }

    pub fn joint_kind(&self, joint: usize) -> Joint {
        // SAFETY: njnt ints.
        match self.ints(unsafe { og_mj_jnt_type(self.raw()) }, self.dims.njnt)[joint] {
            0 => Joint::Free,
            1 => Joint::Ball,
            2 => Joint::Slide,
            _ => Joint::Hinge,
        }
    }

    /// A joint's first index in `qpos`.
    pub fn joint_qpos(&self, joint: usize) -> usize {
        // SAFETY: njnt ints.
        self.ints(unsafe { og_mj_jnt_qposadr(self.raw()) }, self.dims.njnt)[joint] as usize
    }

    /// A joint's first index in `qvel`.
    pub fn joint_dof(&self, joint: usize) -> usize {
        // SAFETY: njnt ints.
        self.ints(unsafe { og_mj_jnt_dofadr(self.raw()) }, self.dims.njnt)[joint] as usize
    }

    /// The body a joint moves.
    pub fn joint_body(&self, joint: usize) -> usize {
        // SAFETY: njnt ints.
        self.ints(unsafe { og_mj_jnt_bodyid(self.raw()) }, self.dims.njnt)[joint] as usize
    }

    /// The joint an actuator drives (its transmission's first id).
    pub fn actuator_joint(&self, actuator: usize) -> usize {
        // SAFETY: 2·nu ints.
        self.ints(
            unsafe { og_mj_actuator_trnid(self.raw()) },
            2 * self.dims.nu,
        )[2 * actuator] as usize
    }

    /// `qpos` at the model's default pose.
    pub fn qpos0(&self) -> &[f64] {
        // SAFETY: nq numbers living as long as the model.
        unsafe { std::slice::from_raw_parts(og_mj_qpos0(self.raw()), self.nq()) }
    }
}

/// A state of a [`Model`]: stepped in place, cloned whole.
pub struct Data {
    model: Arc<Model>,
    ptr: NonNull<MjData>,
}

// SAFETY: a Data is used by one thread at a time (&mut to step).
unsafe impl Send for Data {}
// SAFETY: &Data only reads its arrays.
unsafe impl Sync for Data {}

impl Drop for Data {
    fn drop(&mut self) {
        // SAFETY: made by og_mj_make_data or og_mj_copy_data, dropped once.
        unsafe { og_mj_delete_data(self.ptr.as_ptr()) }
    }
}

impl Clone for Data {
    fn clone(&self) -> Data {
        // SAFETY: both of the same model.
        let d = unsafe { og_mj_copy_data(self.model.raw(), self.ptr.as_ptr()) };
        Data {
            model: self.model.clone(),
            ptr: NonNull::new(d).expect("MuJoCo could not allocate data"),
        }
    }
}

impl Data {
    /// The model's default state, its derived quantities (body poses)
    /// computed.
    pub fn new(model: Arc<Model>) -> Data {
        // SAFETY: a loaded model.
        let d = unsafe { og_mj_make_data(model.raw()) };
        let mut data = Data {
            model,
            ptr: NonNull::new(d).expect("MuJoCo could not allocate data"),
        };
        data.forward();
        data
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }

    /// One `timestep` of physics (`mj_step`).
    pub fn step(&mut self) {
        // SAFETY: this data is of this model.
        unsafe { og_mj_step(self.model.raw(), self.ptr.as_ptr()) }
    }

    /// The derived quantities (body poses, ...) of the state as it is,
    /// without stepping (`mj_forward`): after writing `qpos`.
    pub fn forward(&mut self) {
        // SAFETY: as step.
        unsafe { og_mj_forward(self.model.raw(), self.ptr.as_ptr()) }
    }

    /// Whole model centre of mass and linear velocity after `forward`.
    pub fn centre_of_mass(&mut self) -> ([f64; 3], [f64; 3]) {
        let (mut p, mut v) = ([0.; 3], [0.; 3]);
        // SAFETY: the two outputs each hold three doubles, data belongs to this model.
        unsafe {
            og_mj_com(
                self.model.raw(),
                self.ptr.as_ptr(),
                p.as_mut_ptr(),
                v.as_mut_ptr(),
            )
        };
        (p, v)
    }

    /// Lowest sphere surface on this body after `forward`, or infinity if none.
    pub fn sphere_low(&self, body: usize) -> f64 {
        assert!(body < self.model.nbody());
        // SAFETY: the body index is in this model and data belongs to it.
        unsafe { og_mj_sphere_low(self.model.raw(), self.ptr.as_ptr(), body as c_int) }
    }

    /// Run kinematics and return the minimum world z of spheres and capsules,
    /// or infinity when the model has neither.
    pub fn round_low(&mut self) -> f64 {
        // SAFETY: as step.
        unsafe { og_mj_round_low(self.model.raw(), self.ptr.as_ptr()) }
    }

    /// Back to the default state (`mj_resetData`), poses computed.
    pub fn reset(&mut self) {
        // SAFETY: as step.
        unsafe { og_mj_reset(self.model.raw(), self.ptr.as_ptr()) }
        self.forward();
    }

    /// s.
    pub fn time(&self) -> f64 {
        // SAFETY: as step.
        unsafe { og_mj_time(self.ptr.as_ptr()) }
    }

    fn nums(&self, p: *const f64, n: usize) -> &[f64] {
        // SAFETY: an array of this data's of `n` numbers, living as long as it.
        unsafe { std::slice::from_raw_parts(p, n) }
    }

    fn nums_mut(&mut self, p: *mut f64, n: usize) -> &mut [f64] {
        // SAFETY: as nums, borrowed mutably with the data.
        unsafe { std::slice::from_raw_parts_mut(p, n) }
    }

    pub fn qpos(&self) -> &[f64] {
        // SAFETY: nq numbers.
        self.nums(unsafe { og_mj_qpos(self.ptr.as_ptr()) }, self.model.nq())
    }
    pub fn qpos_mut(&mut self) -> &mut [f64] {
        let n = self.model.nq();
        // SAFETY: nq numbers.
        self.nums_mut(unsafe { og_mj_qpos(self.ptr.as_ptr()) }, n)
    }
    pub fn qvel(&self) -> &[f64] {
        // SAFETY: nv numbers.
        self.nums(unsafe { og_mj_qvel(self.ptr.as_ptr()) }, self.model.nv())
    }
    pub fn qvel_mut(&mut self) -> &mut [f64] {
        let n = self.model.nv();
        // SAFETY: nv numbers.
        self.nums_mut(unsafe { og_mj_qvel(self.ptr.as_ptr()) }, n)
    }
    pub fn ctrl(&self) -> &[f64] {
        // SAFETY: nu numbers.
        self.nums(unsafe { og_mj_ctrl(self.ptr.as_ptr()) }, self.model.nu())
    }
    /// The actuators' inputs: for a position actuator its target.
    pub fn ctrl_mut(&mut self) -> &mut [f64] {
        let n = self.model.nu();
        // SAFETY: nu numbers.
        self.nums_mut(unsafe { og_mj_ctrl(self.ptr.as_ptr()) }, n)
    }

    /// Each body's frame origin in the world, the world's included.
    pub fn xpos(&self) -> &[[f64; 3]] {
        let n = self.model.nbody();
        // SAFETY: nbody × 3 numbers living as long as the data, read as
        // nbody arrays of 3.
        unsafe { std::slice::from_raw_parts(og_mj_xpos(self.ptr.as_ptr()).cast(), n) }
    }

    /// Each body's frame rotation in the world, `w, x, y, z`.
    pub fn xquat(&self) -> &[[f64; 4]] {
        let n = self.model.nbody();
        // SAFETY: nbody × 4 numbers living as long as the data, read as
        // nbody arrays of 4.
        unsafe { std::slice::from_raw_parts(og_mj_xquat(self.ptr.as_ptr()).cast(), n) }
    }

    /// Each body's frame rotation in the world, row major.
    pub fn xmat(&self) -> &[[f64; 9]] {
        let n = self.model.nbody();
        // SAFETY: nbody × 9 numbers living as long as the data, read as
        // nbody arrays of 9.
        unsafe { std::slice::from_raw_parts(og_mj_xmat(self.ptr.as_ptr()).cast(), n) }
    }

    /// The sensors' readings (see [`Model::sensor`]).
    pub fn sensordata(&self) -> &[f64] {
        let n = self.model.dims.nsensordata as usize;
        // SAFETY: nsensordata numbers.
        self.nums(unsafe { og_mj_sensordata(self.ptr.as_ptr()) }, n)
    }

    /// Each body's velocity about its subtree's centre of mass, angular
    /// then linear (`cvel`).
    pub fn cvel(&self) -> &[[f64; 6]] {
        let n = self.model.nbody();
        // SAFETY: nbody × 6 numbers living as long as the data, read as
        // nbody arrays of 6.
        unsafe { std::slice::from_raw_parts(og_mj_cvel(self.ptr.as_ptr()).cast(), n) }
    }

    /// Times the state went bad and MuJoCo reset it (`mjWARN_BADQACC`).
    pub fn resets(&self) -> u32 {
        // SAFETY: as step.
        unsafe { og_mj_resets(self.ptr.as_ptr()) }.max(0) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box on a hinge under a free base, one position servo, a floor.
    const XML: &str = r#"<mujoco><option timestep="0.005"/><worldbody>
      <geom type="plane" size="0 0 .1"/>
      <body name="trunk" pos="0 0 0.5"><freejoint/><geom type="box" size=".2 .1 .05" mass="5"/>
        <body name="3" pos="0.2 0 0"><joint name="hip" axis="0 1 0" range="-1 1"/>
          <geom type="capsule" fromto="0 0 0 0 0 -.3" size=".03" mass=".5"/></body></body>
      </worldbody><actuator><position joint="hip" kp="50" kv="2"/></actuator></mujoco>"#;

    #[test]
    fn loads_steps_and_reads_in_place() {
        if let Err(why) = open() {
            eprintln!("skipped: {why}");
            return;
        }
        let m = Arc::new(Model::from_xml(XML.as_bytes()).expect("the model"));
        assert_eq!((m.nq(), m.nv(), m.nu(), m.nbody()), (8, 7, 1, 3));
        assert_eq!(m.timestep(), 0.005);
        assert_eq!(m.body_name(1), Some("trunk"));
        assert_eq!(m.body_parent(), &[0, 0, 1]);
        assert_eq!(m.joint_kind(0), Joint::Free);
        assert_eq!(m.actuator_joint(0), 1);
        assert_eq!(m.joint_qpos(1), 7);
        let mut d = Data::new(m.clone());
        // Poses are there before the first step; xquat is w first.
        assert_eq!(d.xpos()[1], [0.0, 0.0, 0.5]);
        assert_eq!(d.xquat()[1], [1.0, 0.0, 0.0, 0.0]);
        d.ctrl_mut()[0] = 0.5;
        for _ in 0..200 {
            d.step();
        }
        assert!((d.time() - 1.0).abs() < 1e-9);
        // Where training's MuJoCo has it: the Python package `mujoco`
        // 3.11.0, the same model and control, 200 mj_step calls (the leg
        // rests on the floor, the trunk tipped onto it).
        assert!((d.qpos()[7] - 0.048_288_874_754_822_56).abs() < 1e-9);
        assert!((d.xpos()[1][2] - 0.159_293_56).abs() < 1e-6);
        // A clone steps the same bits as the original.
        let mut e = d.clone();
        d.step();
        e.step();
        assert_eq!(d.qpos(), e.qpos());
        assert_eq!(d.resets(), 0);
        assert!(Model::from_xml(b"<mujoco><nonsense/></mujoco>").is_err());
    }
}
