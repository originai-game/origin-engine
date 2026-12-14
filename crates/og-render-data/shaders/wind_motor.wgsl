// og_env::air::Motor::at, with delta measured from the motor to the sample.
fn motor_push(delta: vec3f, axis: vec3f, direction: vec3f, kind: f32, radius: f32, strength: f32, band: f32) -> vec3f {
  let dist = length(delta);
  if (dist >= radius) { return vec3f(0.0); }
  var fall = (1.0 - dist / radius) * (1.0 - dist / radius);
  if (band > 0.0) {
    let t = min((radius - dist) / min(band, radius), 1.0);
    fall = 4.0 * t * (1.0 - t);
  }
  var dir = vec3f(0.0);
  if (dist > 1e-4) { dir = delta / dist; }
  if (kind > 1.5) {
    dir = cross(axis, dir);
  } else if (kind > 0.5) {
    dir = direction;
  }
  return dir * (strength * fall);
}
