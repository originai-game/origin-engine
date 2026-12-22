// og-mujoco's accessors: MuJoCo's library opened at run time and
// its structs read here, compiled against the headers of the version it
// must be (third_party/mujoco), so Rust restates no layout. Every array
// returned points into the model or data, never a copy.

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#define OG_MJ_LOOKUP GetProcAddress
#else
#define _GNU_SOURCE
#include <dlfcn.h>
#define OG_MJ_LOOKUP dlsym
#endif
#include <math.h>
#include <stdio.h>
#include <string.h>

#include <mujoco/mujoco.h>

#define OG_MJ_FNS(X)                                                       \
  X(int, mj_version, (void))                                               \
  X(void, mj_defaultVFS, (mjVFS*))                                         \
  X(int, mj_addBufferVFS, (mjVFS*, const char*, const void*, int))         \
  X(void, mj_deleteVFS, (mjVFS*))                                          \
  X(mjModel*, mj_loadXML, (const char*, const mjVFS*, char*, int))         \
  X(void, mj_deleteModel, (mjModel*))                                      \
  X(mjData*, mj_makeData, (const mjModel*))                                \
  X(mjData*, mj_copyData, (mjData*, const mjModel*, const mjData*))        \
  X(void, mj_deleteData, (mjData*))                                        \
  X(void, mj_step, (const mjModel*, mjData*))                              \
  X(void, mj_forward, (const mjModel*, mjData*))                           \
  X(void, mj_subtreeVel, (const mjModel*, mjData*))                        \
  X(void, mj_kinematics, (const mjModel*, mjData*))                        \
  X(void, mj_resetData, (const mjModel*, mjData*))                         \
  X(const char*, mj_id2name, (const mjModel*, int, int))                   \
  X(int, mj_name2id, (const mjModel*, int, const char*))                   \
  X(void, mju_quat2Mat, (mjtNum*, const mjtNum*))                          \
  X(void, mju_mulMatTVec, (mjtNum*, const mjtNum*, const mjtNum*, int, int)) \
  X(void, mju_mulMatTMat, (mjtNum*, const mjtNum*, const mjtNum*, int, int, int))

#define OG_MJ_PTR(ret, name, args) static ret(*p_##name) args;
OG_MJ_FNS(OG_MJ_PTR)

static void og_mj_quiet(const char* msg) { (void)msg; }

// Opens the library at `path` once; 0 when it is MuJoCo of this header's
// version, else an error written to `err`.
int og_mj_open(const char* path, char* err, int err_len) {
  if (p_mj_step) return 0;
#ifdef _WIN32
  // Rust passes UTF-8. Keep paths outside the active Windows code page usable.
  WCHAR wide[32768];
  if (!MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide, ARRAYSIZE(wide))) {
    snprintf(err, err_len, "invalid MuJoCo path (Windows error %lu)", GetLastError());
    return 1;
  }
  HMODULE lib = LoadLibraryExW(wide, NULL, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
  if (!lib) {
    snprintf(err, err_len, "cannot load %s (Windows error %lu)", path, GetLastError());
    return 1;
  }
#else
  void* lib = dlopen(path, RTLD_NOW | RTLD_LOCAL);
  if (!lib) {
    snprintf(err, err_len, "%s", dlerror());
    return 1;
  }
#endif
#define OG_MJ_SYM(ret, name, args)                              \
  p_##name = (ret(*) args)OG_MJ_LOOKUP(lib, #name);            \
  if (!p_##name) {                                             \
    snprintf(err, err_len, "%s has no %s", path, #name);        \
    p_mj_step = NULL;                                          \
    return 1;                                                   \
  }
  OG_MJ_FNS(OG_MJ_SYM)
  int version = p_mj_version();
  if (version != mjVERSION_HEADER) {
    snprintf(err, err_len, "%s is MuJoCo %d, not %d", path, version, mjVERSION_HEADER);
    p_mj_step = NULL;
    return 1;
  }
  // Warnings are counted in mjData.warning; the default prints to stdout.
  void (**warning)(const char*) = (void (**)(const char*))OG_MJ_LOOKUP(lib, "mju_user_warning");
  if (warning) *warning = og_mj_quiet;
  return 0;
}

int og_mj_header_version(void) { return mjVERSION_HEADER; }

// The file of the module this code is linked into (og, or the engine's
// native addon), or NULL.
const char* og_mj_self(void) {
#ifdef _WIN32
  // The module can be either the executable or the addon's DLL. This is
  // called only by the OnceLock initializer in open(), which copies the path.
  HMODULE module;
  if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                             GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                         (LPCWSTR)og_mj_header_version, &module)) return NULL;
  WCHAR wide[32768];
  DWORD n = GetModuleFileNameW(module, wide, ARRAYSIZE(wide));
  if (!n || n >= ARRAYSIZE(wide)) return NULL;
  static char path[3 * ARRAYSIZE(wide)];
  return WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, wide, -1, path,
                             sizeof(path), NULL, NULL) ? path : NULL;
#else
  Dl_info info;
  return dladdr((void*)og_mj_header_version, &info) ? info.dli_fname : NULL;
#endif
}

// The model in `xml` (n bytes); NULL with an error written to `err`.
mjModel* og_mj_load(const char* xml, int n, char* err, int err_len) {
  mjVFS vfs;
  p_mj_defaultVFS(&vfs);
  mjModel* m = NULL;
  if (p_mj_addBufferVFS(&vfs, "model.xml", xml, n) != 0) {
    snprintf(err, err_len, "the model could not be read");
  } else {
    m = p_mj_loadXML("model.xml", &vfs, err, err_len);
  }
  p_mj_deleteVFS(&vfs);
  return m;
}

void og_mj_delete_model(mjModel* m) { p_mj_deleteModel(m); }
mjData* og_mj_make_data(const mjModel* m) { return p_mj_makeData(m); }
mjData* og_mj_copy_data(const mjModel* m, const mjData* d) {
  mjData* copy = p_mj_makeData(m);
  return copy ? p_mj_copyData(copy, m, d) : NULL;
}
void og_mj_delete_data(mjData* d) { p_mj_deleteData(d); }
void og_mj_step(const mjModel* m, mjData* d) { p_mj_step(m, d); }
void og_mj_forward(const mjModel* m, mjData* d) { p_mj_forward(m, d); }
void og_mj_com(const mjModel* m, mjData* d, double* pos, double* vel) {
  p_mj_subtreeVel(m, d);
  memcpy(pos, d->subtree_com, 3*sizeof(double));
  memcpy(vel, d->subtree_linvel, 3*sizeof(double));
}
double og_mj_sphere_low(const mjModel* m, const mjData* d, int body) {
  double low = INFINITY;
  for (int i = m->body_geomadr[body], end = i + m->body_geomnum[body]; i < end; ++i) {
    if (m->geom_type[i] == mjGEOM_SPHERE)
      low = fmin(low, d->geom_xpos[3*i+2] - m->geom_size[3*i]);
  }
  return low;
}
double og_mj_round_low(const mjModel* m, mjData* d) {
  p_mj_kinematics(m, d);
  double low = INFINITY;
  for (int i = 0; i < m->ngeom; ++i) {
    int type = m->geom_type[i];
    if (type != mjGEOM_CAPSULE && type != mjGEOM_SPHERE) continue;
    double z = d->geom_xpos[3*i+2] - m->geom_size[3*i];
    if (type == mjGEOM_CAPSULE) z -= fabs(d->geom_xmat[9*i+8]) * m->geom_size[3*i+1];
    if (z < low) low = z;
  }
  return low;
}
void og_mj_reset(const mjModel* m, mjData* d) { p_mj_resetData(m, d); }

typedef struct {
  int nq, nv, nu, nbody, njnt, nsensor, nsensordata;
  double timestep;
} og_mj_dims;

og_mj_dims og_mj_dims_of(const mjModel* m) {
  og_mj_dims s = {m->nq,      m->nv,          m->nu,          m->nbody,
                  m->njnt,    m->nsensor,     m->nsensordata, m->opt.timestep};
  return s;
}

// Kinds: 0 a body, 1 a joint, 2 an actuator, 3 a sensor.
static int og_mj_type(int kind) {
  return kind == 0 ? mjOBJ_BODY : kind == 1 ? mjOBJ_JOINT : kind == 2 ? mjOBJ_ACTUATOR : mjOBJ_SENSOR;
}

// A name; NULL for none.
const char* og_mj_name(const mjModel* m, int kind, int id) {
  return p_mj_id2name(m, og_mj_type(kind), id);
}

// An id by name; -1 for none.
int og_mj_id(const mjModel* m, int kind, const char* name) {
  return p_mj_name2id(m, og_mj_type(kind), name);
}

// MuJoCo's own rotation matrix of a quaternion (w, x, y, z), row major.
void og_mj_quat2mat(double* mat, const double* quat) { p_mju_quat2Mat(mat, quat); }

// MuJoCo's own Rᵀ·v and Rᵀ·M for a 3×3 R (row major).
void og_mj_rt_vec(double* res, const double* r, const double* v) { p_mju_mulMatTVec(res, r, v, 3, 3); }
void og_mj_rt_mat(double* res, const double* r, const double* m) { p_mju_mulMatTMat(res, r, m, 3, 3, 3); }

const int* og_mj_sensor_adr(const mjModel* m) { return m->sensor_adr; }
const int* og_mj_sensor_dim(const mjModel* m) { return m->sensor_dim; }

const int* og_mj_body_parentid(const mjModel* m) { return m->body_parentid; }
const int* og_mj_jnt_type(const mjModel* m) { return m->jnt_type; }
const int* og_mj_jnt_qposadr(const mjModel* m) { return m->jnt_qposadr; }
const int* og_mj_jnt_dofadr(const mjModel* m) { return m->jnt_dofadr; }
const int* og_mj_jnt_bodyid(const mjModel* m) { return m->jnt_bodyid; }
// Each actuator's (transmission id, second id): its joint for a joint one.
const int* og_mj_actuator_trnid(const mjModel* m) { return m->actuator_trnid; }
const double* og_mj_qpos0(const mjModel* m) { return m->qpos0; }

double og_mj_time(const mjData* d) { return d->time; }
double* og_mj_qpos(mjData* d) { return d->qpos; }
double* og_mj_qvel(mjData* d) { return d->qvel; }
double* og_mj_ctrl(mjData* d) { return d->ctrl; }
const double* og_mj_xpos(const mjData* d) { return d->xpos; }
const double* og_mj_xquat(const mjData* d) { return d->xquat; }
const double* og_mj_xmat(const mjData* d) { return d->xmat; }
const double* og_mj_sensordata(const mjData* d) { return d->sensordata; }
// Body velocities about their centres of mass (rotation, then translation).
const double* og_mj_cvel(const mjData* d) { return d->cvel; }
// Times the state went bad and MuJoCo reset it (mjWARN_BADQACC).
int og_mj_resets(const mjData* d) { return d->warning[mjWARN_BADQACC].number; }
