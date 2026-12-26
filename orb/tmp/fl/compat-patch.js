// diagnostics: a compatibility-mode device on any adapter, so the browser validates by that mode's rules
{ const ra = GPU.prototype.requestAdapter, rd = GPUAdapter.prototype.requestDevice;
  GPU.prototype.requestAdapter = function (o) { return ra.call(this, { ...o, featureLevel: "compatibility" }); };
  GPUAdapter.prototype.requestDevice = async function (d) {
    const got = {}; for (const k of ["maxSampledTexturesPerShaderStage","maxSamplersPerShaderStage","maxStorageTexturesInFragmentStage","maxStorageBuffersInFragmentStage","maxBindingsPerBindGroup"]) got[k] = [d?.requiredLimits?.[k], this.limits[k]];
    const e = { ...Object.fromEntries(["label","requiredLimits","defaultQueue"].filter((k) => d?.[k] !== undefined).map((k) => [k, d[k]])), requiredFeatures: [...(d?.requiredFeatures ?? [])].filter((f) => f !== "core-features-and-limits") };
    const dev = await rd.call(this, e);
    console.warn("COMPAT-PATCH adapter core " + this.features.has("core-features-and-limits") + ", device core " + dev.features.has("core-features-and-limits") + ", asked " + [...(d?.requiredFeatures ?? [])].join(" ") + " limits " + JSON.stringify(got) + " device tex " + dev.limits.maxSampledTexturesPerShaderStage + "/" + dev.limits.maxSamplersPerShaderStage);
    return dev; };   const ARR = new Set(/*ARR*/[]);
  const ct = GPUDevice.prototype.createTexture;
  GPUDevice.prototype.createTexture = function (d) {
    const n = d.size?.depthOrArrayLayers ?? d.size?.[2];
    if (n === 6 && /sky|cube|ibl|irradiance|prefilter|environment/i.test(d.label ?? "")) d.textureBindingViewDimension = "cube";
    if (ARR.has(d.label)) d.textureBindingViewDimension = "2d-array";
    return ct.call(this, d); };
}
