// @bun
// tests/web/pf-tmp.ts
import { mkdirSync as mkdirSync3, writeFileSync as writeFileSync3 } from "fs";
import { basename, dirname, join as join5, resolve as resolve2 } from "path";
import { fileURLToPath as fileURLToPath2 } from "url";

// src/web/webgpu.ts
function adapterName(info, software = false) {
  const vendor = typeof info?.vendor === "string" ? info.vendor : "";
  const architecture = typeof info?.architecture === "string" ? info.architecture : "";
  const name = vendor || architecture ? `${vendor || "unknown"}/${architecture || "unknown"}` : "unknown";
  return software || info?.isFallbackAdapter === true || /swiftshader|llvmpipe|lavapipe/i.test(name) ? `${name} (software)` : name;
}

// tests/web/cdp.ts
import { existsSync as existsSync2, readdirSync as readdirSync2, readFileSync as readFileSync2, rmSync as rmSync2 } from "fs";
import { join as join2 } from "path";

// tests/support/temp.ts
import { mkdirSync, mkdtempSync } from "fs";
import { join, resolve } from "path";
import { fileURLToPath } from "url";
function testTempDir(prefix) {
  const root = fileURLToPath(new URL("../../../../.og/tmp/", import.meta.url));
  const inherited = process.env.TMPDIR;
  const base = inherited && resolve(inherited).startsWith(join(root, "run.")) ? inherited : root;
  mkdirSync(base, { recursive: true });
  return mkdtempSync(join(base, prefix));
}

// src/node/device.ts
import { existsSync, mkdirSync as mkdirSync2, mkdtempSync as mkdtempSync2, readdirSync, readFileSync, rmSync, writeFileSync } from "fs";
var argv = process.argv.slice(2);
function webGpuSwitches(headless, platform = process.platform, gpu = existsSync("/dev/dri") || existsSync("/dev/nvidia0")) {
  if (platform === "linux" && headless && process.env.OG_WEB_GPU === "nvidia") {
    return ["--use-angle=vulkan", "--enable-features=WebGPU,Vulkan", "--disable-vulkan-surface"];
  }
  if (platform === "linux" && (headless || !gpu))
    return ["--use-angle=vulkan", "--use-vulkan=swiftshader", "--enable-features=WebGPU,Vulkan"];
  return ["--enable-features=WebGPU"];
}
if (false) {}

// tests/web/cdp.ts
var MOUSE = `(() => {
  const media = window.matchMedia.bind(window);
  const yes = "(min-width: 0px)", no = "(min-width: 99999999px)";
  const mouse = { "pointer:fine": yes, "pointer:coarse": no, "pointer:none": no, "hover:hover": yes, "hover:none": no };
  window.matchMedia = (q) => media(String(q).replace(/\\(\\s*(any-)?(pointer|hover)\\s*:\\s*([a-z]+)\\s*\\)/g, (all, _any, f, v) => mouse[f + ":" + v] ?? all));
})()`;
function chromePath(argv = process.argv) {
  const i = argv.indexOf("--chrome");
  const path = (i >= 0 ? argv[i + 1] : undefined) ?? process.env.CHROME ?? agentBrowserChrome();
  if (!path || !existsSync2(path))
    throw new Error(`no Chrome at ${path ?? "~/.agent-browser/browsers/chrome-*"}: pass --chrome <path> or set CHROME`);
  return path;
}
function agentBrowserChrome() {
  const dir = join2(process.env.HOME ?? "", ".agent-browser", "browsers");
  const version = (name) => name.slice("chrome-".length).split(".").map(Number);
  const newest = (existsSync2(dir) ? readdirSync2(dir) : []).filter((n) => /^chrome-\d+(\.\d+)*$/.test(n)).sort((a, b) => {
    const x = version(a), y = version(b);
    for (let i = 0;i < Math.max(x.length, y.length); i++)
      if ((x[i] ?? 0) !== (y[i] ?? 0))
        return (y[i] ?? 0) - (x[i] ?? 0);
    return 0;
  })[0];
  if (!newest)
    return;
  return process.platform === "darwin" ? join2(dir, newest, "Google Chrome for Testing.app", "Contents", "MacOS", "Google Chrome for Testing") : join2(dir, newest, "chrome");
}
function thrown(d) {
  return d.exception?.description ?? (d.exception?.value === undefined ? d.text ?? "an exception" : String(d.exception.value));
}
function androidOf(argv = process.argv) {
  const i = argv.indexOf("--android");
  if (i < 0)
    return;
  const next = argv[i + 1];
  return { serial: next && !next.startsWith("--") ? next : null };
}
function adb(serial, ...args) {
  const r = Bun.spawnSync(["adb", ...serial ? ["-s", serial] : [], ...args], { stdout: "pipe", stderr: "pipe" });
  if (r.exitCode !== 0)
    throw new Error(`adb ${args.join(" ")} failed: ${new TextDecoder().decode(r.stderr).trim()} (is the phone unlocked and USB debugging allowed?)`);
  return new TextDecoder().decode(r.stdout).trim();
}

class Browser {
  #ws;
  #proc;
  #profile;
  #android;
  #targets = new Set;
  #pending = new Map;
  #listeners = new Set;
  #next = 1;
  device;
  constructor(ws, proc, profile, android = null) {
    this.#ws = ws;
    this.#proc = proc;
    this.#profile = profile;
    this.#android = android;
    this.device = android ? `${android.model} (${android.serial})` : null;
    ws.addEventListener("message", (e) => {
      const m = JSON.parse(String(e.data));
      if (m.id !== undefined) {
        const p = this.#pending.get(m.id);
        this.#pending.delete(m.id);
        if (m.error)
          p?.reject(new Error(m.error.message));
        else
          p?.resolve(m.result);
      } else if (m.method)
        for (const l of this.#listeners)
          l(m.method, m.params ?? {}, m.sessionId);
    });
  }
  static async launch(o = {}) {
    const chrome = o.chrome ?? chromePath();
    const profile = testTempDir("og-cdp-");
    let proc;
    try {
      proc = Bun.spawn([
        chrome,
        "--headless=new",
        "--no-first-run",
        "--no-default-browser-check",
        `--user-data-dir=${profile}`,
        "--disable-features=MacAppCodeSignClone",
        "--lang=en-US",
        "--accept-lang=en-US",
        `--window-size=${o.width ?? 1280},${o.height ?? 720}`,
        "--hide-scrollbars",
        ...process.platform === "darwin" ? ["--use-angle=metal"] : [],
        ...o.webgpu === false ? [] : ["--enable-unsafe-webgpu", ...webGpuSwitches(true)],
        "--ignore-gpu-blocklist",
        "--disable-gpu-vsync",
        ...process.getuid?.() === 0 ? ["--no-sandbox"] : [],
        "--autoplay-policy=user-gesture-required",
        "--remote-debugging-port=0",
        ...o.flags ?? [],
        "about:blank"
      ], {
        stdout: "ignore",
        stderr: "ignore",
        env: { ...process.env, ...process.platform === "linux" ? { TMPDIR: "/tmp" } : {} }
      });
      const portFile = join2(profile, "DevToolsActivePort");
      const t0 = performance.now();
      let lines = [];
      while (lines.length < 2) {
        if (performance.now() - t0 > 20000)
          throw new Error("Chrome did not open its DevTools port in 20 s");
        await new Promise((r) => setTimeout(r, 50));
        try {
          lines = readFileSync2(portFile, "utf8").trim().split(`
`);
        } catch {}
      }
      const [port, path] = lines;
      const ws = new WebSocket(`ws://127.0.0.1:${port}${path}`);
      await new Promise((resolve, reject) => {
        ws.addEventListener("open", () => resolve());
        ws.addEventListener("error", () => reject(new Error("cannot connect to Chrome's DevTools socket")));
      });
      return new Browser(ws, proc, profile);
    } catch (error) {
      if (proc) {
        proc.kill();
        await proc.exited;
      }
      rmSync2(profile, { recursive: true, force: true });
      throw error;
    }
  }
  static async android(o) {
    const devices = adb(null, "devices").split(`
`).slice(1).map((l) => l.trim().split(/\s+/)).filter((p) => p[1] === "device").map((p) => p[0]);
    if (devices.length === 0)
      throw new Error("no Android device: connect one with USB debugging on and accept the prompt (`adb devices` lists it as device)");
    if (o.serial && !devices.includes(o.serial))
      throw new Error(`no Android device ${o.serial}: adb lists ${devices.join(", ") || "none"}`);
    if (!o.serial && devices.length > 1)
      throw new Error(`several Android devices (${devices.join(", ")}): pass --android <serial>`);
    const serial = o.serial ?? devices[0];
    for (const p of o.reverse)
      adb(serial, "reverse", `tcp:${p}`, `tcp:${p}`);
    adb(serial, "shell", "am", "start", "-n", "com.android.chrome/com.google.android.apps.chrome.Main", "-d", "about:blank");
    const forwarded = Number(adb(serial, "forward", "tcp:0", "localabstract:chrome_devtools_remote"));
    let url;
    for (let i = 0;i < 50 && !url; i++) {
      try {
        url = (await (await fetch(`http://127.0.0.1:${forwarded}/json/version`)).json()).webSocketDebuggerUrl;
      } catch {
        await new Promise((r) => setTimeout(r, 200));
      }
    }
    if (!url)
      throw new Error(`Chrome on ${serial} does not answer DevTools: unlock the phone and open Chrome once`);
    const ws = new WebSocket(url.replace(/^ws:\/\/[^/]+/, `ws://127.0.0.1:${forwarded}`));
    await new Promise((resolve, reject) => {
      ws.addEventListener("open", () => resolve());
      ws.addEventListener("error", () => reject(new Error(`cannot connect to the DevTools socket of Chrome on ${serial}`)));
    });
    const model = adb(serial, "shell", "getprop", "ro.product.model");
    return new Browser(ws, null, "", { serial, forwarded, reversed: o.reverse, model });
  }
  static async from(argv, o) {
    const phone = androidOf(argv);
    return phone ? Browser.android({ serial: phone.serial, reverse: o.reverse }) : Browser.launch(o);
  }
  reverse(port) {
    if (!this.#android || this.#android.reversed.includes(port))
      return;
    adb(this.#android.serial, "reverse", `tcp:${port}`, `tcp:${port}`);
    this.#android.reversed.push(port);
  }
  send(method, params = {}, sessionId) {
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      this.#ws.send(JSON.stringify({ id, method, params, ...sessionId ? { sessionId } : {} }));
    });
  }
  on(fn) {
    this.#listeners.add(fn);
    return () => this.#listeners.delete(fn);
  }
  async open(url, log = [], o = {}) {
    const { targetId } = await this.send("Target.createTarget", { url: "about:blank" });
    this.#targets.add(targetId);
    const { sessionId } = await this.send("Target.attachToTarget", { targetId, flatten: true });
    const page = new Page(this, sessionId, log);
    await page.send("Page.enable");
    await page.send("Runtime.enable");
    if (this.#android && !o.touch)
      await page.send("Page.addScriptToEvaluateOnNewDocument", { source: MOUSE });
    await page.attachFrames();
    await page.send("Page.navigate", { url });
    return page;
  }
  async close() {
    if (this.#android) {
      const a = this.#android;
      for (const t of this.#targets)
        await Promise.race([this.send("Target.closeTarget", { targetId: t }).catch(() => {}), new Promise((r) => setTimeout(r, 2000))]);
      try {
        this.#ws.close();
      } catch {}
      Bun.spawnSync(["adb", "-s", a.serial, "forward", "--remove", `tcp:${a.forwarded}`], { stdout: "ignore", stderr: "ignore" });
      for (const p of a.reversed)
        Bun.spawnSync(["adb", "-s", a.serial, "reverse", "--remove", `tcp:${p}`], { stdout: "ignore", stderr: "ignore" });
      return;
    }
    const closed = await Promise.race([
      this.send("Browser.close").then(() => this.#proc.exited).then(() => true, () => false),
      new Promise((r) => setTimeout(() => r(false), 5000))
    ]);
    try {
      this.#ws.close();
    } catch {}
    if (!closed)
      this.#proc.kill();
    await this.#proc.exited;
    for (let tries = 0;; tries++) {
      try {
        rmSync2(this.#profile, { recursive: true, force: true });
        return;
      } catch (e) {
        if (e.code !== "EBUSY" || tries >= 50)
          throw e;
        await new Promise((r) => setTimeout(r, 100));
      }
    }
  }
}

class Page {
  #browser;
  session;
  log;
  contexts = new Map;
  children = new Map;
  constructor(browser, session, log) {
    this.#browser = browser;
    this.session = session;
    this.log = log;
    browser.on((method, params, s) => {
      if (s !== session)
        return;
      if (method === "Runtime.consoleAPICalled") {
        const args = params["args"] ?? [];
        log.push(`${params["type"]}: ${args.map((a) => a.value !== undefined ? String(a.value) : a.description ?? "").join(" ")}`);
      } else if (method === "Runtime.exceptionThrown") {
        const d = params["exceptionDetails"];
        log.push(`exception: ${thrown(d)}`);
      } else if (method === "Target.attachedToTarget") {
        const info = params["targetInfo"];
        const child = params["sessionId"];
        if (info.type === "iframe" || info.type === "page")
          this.children.set(child, info.url);
        browser.send("Runtime.runIfWaitingForDebugger", {}, child).catch(() => {});
      } else if (method === "Runtime.executionContextCreated") {
        const c = params["context"];
        if (c.auxData?.isDefault && c.auxData.frameId)
          this.contexts.set(c.auxData.frameId, c.id);
      }
    });
  }
  send(method, params = {}) {
    return this.#browser.send(method, params, this.session);
  }
  async attachFrames() {
    await this.send("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: false, flatten: true });
  }
  async evalChild(part, expression) {
    let session;
    for (const child of this.children.keys()) {
      const r = await this.#browser.send("Runtime.evaluate", { expression: "location.href", returnByValue: true }, child).catch(() => null);
      if (r?.result.value?.includes(part))
        session = child;
    }
    if (!session) {
      const frame = (await this.frames()).find((f) => f.url.includes(part));
      const context = frame ? this.contexts.get(frame.id) : undefined;
      if (!context)
        throw new Error(`no frame at ${part} (attached: ${[...this.children.values()].join(", ") || "none"})`);
      return this.eval(expression, context);
    }
    const r = await this.#browser.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }, session);
    if (r.exceptionDetails)
      throw new Error(thrown(r.exceptionDetails));
    return r.result.value;
  }
  async eval(expression, contextId) {
    const r = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
      ...contextId ? { contextId } : {}
    });
    if (r.exceptionDetails)
      throw new Error(thrown(r.exceptionDetails));
    return r.result.value;
  }
  async until(expression, timeoutMs = 30000, contextId) {
    const t0 = performance.now();
    for (;; ) {
      try {
        const v = await this.eval(expression, contextId);
        if (v)
          return v;
      } catch {}
      if (performance.now() - t0 > timeoutMs)
        throw new Error(`timed out after ${timeoutMs} ms waiting for ${expression}`);
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  async afterFrames(n) {
    await this.eval(`new Promise((r) => { let k = 0; const f = () => (++k >= ${n} ? r(true) : requestAnimationFrame(f)); requestAnimationFrame(f); })`);
  }
  async held(expression, what, o = {}) {
    const t0 = performance.now();
    const timeoutMs = o.timeoutMs ?? 30000;
    let seen = [];
    for (;; ) {
      const a = await this.eval(expression);
      await this.afterFrames(o.frames ?? 30);
      const b = await this.eval(expression);
      if (JSON.stringify(a) === JSON.stringify(b))
        return b;
      seen = [a, b];
      if (performance.now() - t0 > timeoutMs)
        throw new Error(`timed out after ${timeoutMs} ms waiting for ${what} to hold (last ${JSON.stringify(seen)})`);
    }
  }
  async screenshot() {
    const { data } = await this.send("Page.captureScreenshot", { format: "png" });
    return Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
  }
  async tap(x, y, id = 0) {
    await this.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y, id }] });
    await this.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  }
  async click(x, y) {
    for (const type of ["mousePressed", "mouseReleased"])
      await this.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  }
  async key(code, key = code) {
    for (const type of ["keyDown", "keyUp"])
      await this.send("Input.dispatchKeyEvent", { type, code, key });
  }
  async frames() {
    const { frameTree } = await this.send("Page.getFrameTree");
    return (frameTree.childFrames ?? []).map((c) => c.frame);
  }
}

// tests/web/bidi.ts
import { existsSync as existsSync3, readFileSync as readFileSync3, rmSync as rmSync3, writeFileSync as writeFileSync2 } from "fs";
import { join as join3 } from "path";
function firefoxPath(argv = process.argv) {
  const i = argv.indexOf("--firefox");
  const given = i >= 0 ? argv[i + 1] : undefined;
  const path = (given && !given.startsWith("--") ? given : undefined) ?? process.env.FIREFOX ?? (process.platform === "win32" ? "C:/Program Files/Mozilla Firefox/firefox.exe" : process.platform === "darwin" ? "/Applications/Firefox.app/Contents/MacOS/firefox" : "/usr/bin/firefox");
  if (!existsSync3(path))
    throw new Error(`no Firefox at ${path}: pass --firefox <path> or set FIREFOX`);
  return path;
}

class Firefox {
  #ws;
  #proc;
  #profile;
  #pending = new Map;
  #listeners = new Set;
  #next = 1;
  constructor(ws, proc, profile) {
    this.#ws = ws;
    this.#proc = proc;
    this.#profile = profile;
    ws.addEventListener("message", (e) => {
      const m = JSON.parse(String(e.data));
      if (m.id !== undefined) {
        const p = this.#pending.get(m.id);
        this.#pending.delete(m.id);
        if (m.type === "error")
          p?.reject(new Error(`${m.error}: ${m.message}`));
        else
          p?.resolve(m.result);
      } else if (m.method)
        for (const l of this.#listeners)
          l(m.method, m.params ?? {});
    });
  }
  static async launch(o = {}) {
    const firefox = o.firefox ?? firefoxPath();
    const profile = testTempDir("og-cdp-firefox-");
    let proc;
    try {
      writeFileSync2(join3(profile, "user.js"), [
        ["browser.shell.checkDefaultBrowser", false],
        ["browser.aboutwelcome.enabled", false],
        ["datareporting.policy.dataSubmissionEnabled", false],
        ["app.update.disabledForTesting", true]
      ].map(([k, v]) => `user_pref(${JSON.stringify(k)}, ${JSON.stringify(v)});`).join(`
`));
      proc = Bun.spawn([firefox, ...o.headless === false ? [] : ["--headless"], "--no-remote", "--profile", profile, "--remote-debugging-port=0", "about:blank"], { stdout: "ignore", stderr: "ignore" });
      const info = join3(profile, "WebDriverBiDiServer.json");
      const t0 = performance.now();
      let url = "";
      while (!url) {
        if (performance.now() - t0 > 30000)
          throw new Error("Firefox did not open its WebDriver BiDi port in 30 s");
        await new Promise((r) => setTimeout(r, 50));
        try {
          const j = JSON.parse(readFileSync3(info, "utf8"));
          url = `ws://${j.ws_host}:${j.ws_port}/session`;
        } catch {}
      }
      const ws = new WebSocket(url);
      await new Promise((resolve, reject) => {
        ws.addEventListener("open", () => resolve());
        ws.addEventListener("error", () => reject(new Error("cannot connect to Firefox's WebDriver BiDi socket")));
      });
      const browser = new Firefox(ws, proc, profile);
      await browser.send("session.new", { capabilities: {} });
      await browser.send("session.subscribe", { events: ["log.entryAdded"] });
      return browser;
    } catch (error) {
      if (proc) {
        proc.kill();
        await proc.exited;
      }
      rmSync3(profile, { recursive: true, force: true });
      throw error;
    }
  }
  send(method, params = {}) {
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      this.#ws.send(JSON.stringify({ id, method, params }));
    });
  }
  on(fn) {
    this.#listeners.add(fn);
    return () => this.#listeners.delete(fn);
  }
  async open(url, log = []) {
    const { context } = await this.send("browsingContext.create", { type: "tab" });
    const page = new FirefoxPage(this, context, log);
    if (url !== "about:blank")
      await page.send("Page.navigate", { url });
    return page;
  }
  async close() {
    const closed = await Promise.race([
      this.send("browser.close").then(() => this.#proc.exited).then(() => true, () => false),
      new Promise((r) => setTimeout(() => r(false), 5000))
    ]);
    try {
      this.#ws.close();
    } catch {}
    if (!closed)
      this.#proc.kill();
    await this.#proc.exited;
    for (let tries = 0;; tries++) {
      try {
        rmSync3(this.#profile, { recursive: true, force: true });
        return;
      } catch (e) {
        if (e.code !== "EBUSY" || tries >= 50)
          throw e;
        await new Promise((r) => setTimeout(r, 100));
      }
    }
  }
}

class FirefoxPage {
  #browser;
  context;
  log;
  constructor(browser, context, log) {
    this.#browser = browser;
    this.context = context;
    this.log = log;
    browser.on((method, params) => {
      if (method !== "log.entryAdded" || params["source"]?.context !== context)
        return;
      const text = String(params["text"] ?? "");
      log.push(params["type"] === "javascript" ? `exception: ${text}` : `${params["method"] ?? params["level"]}: ${text}`);
    });
  }
  async send(method, params = {}) {
    if (method === "Emulation.setDeviceMetricsOverride") {
      await this.#browser.send("browsingContext.setViewport", {
        context: this.context,
        viewport: { width: params["width"], height: params["height"] },
        devicePixelRatio: params["deviceScaleFactor"] ?? 1
      });
    } else if (method === "Page.navigate") {
      await this.#browser.send("browsingContext.navigate", { context: this.context, url: params["url"], wait: "none" });
    } else if (method === "Page.reload") {
      await this.#browser.send("browsingContext.reload", { context: this.context, wait: "none" });
    } else if (method === "Page.close") {
      await this.#browser.send("browsingContext.close", { context: this.context });
    } else
      throw new Error(`bidi.ts: no ${method} (cdp.ts's Page has it)`);
  }
  async eval(expression, context = this.context) {
    const r = await this.#browser.send("script.evaluate", {
      expression: `(async () => JSON.stringify(await (${expression})))()`,
      target: { context },
      awaitPromise: true,
      resultOwnership: "none"
    });
    if (r.type === "exception")
      throw new Error(r.exceptionDetails?.text ?? "exception");
    return r.result?.type === "string" ? JSON.parse(r.result.value) : undefined;
  }
  async until(expression, timeoutMs = 30000) {
    const t0 = performance.now();
    for (;; ) {
      try {
        const v = await this.eval(`(async () => { const v = await (${expression}); if (!v) return null; try { return JSON.stringify(v) === undefined ? true : v; } catch { return true; } })()`);
        if (v)
          return v;
      } catch {}
      if (performance.now() - t0 > timeoutMs)
        throw new Error(`timed out after ${timeoutMs} ms waiting for ${expression}`);
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  async evalChild(part, expression) {
    const { contexts } = await this.#browser.send("browsingContext.getTree", { root: this.context });
    const all = [];
    const walk = (n) => {
      all.push(n);
      for (const c of n.children ?? [])
        walk(c);
    };
    for (const c of contexts)
      for (const k of c.children ?? [])
        walk(k);
    const child = all.find((n) => n.url.includes(part));
    if (!child)
      throw new Error(`no frame at ${part} (frames: ${all.map((n) => n.url).join(", ") || "none"})`);
    return this.eval(expression, child.context);
  }
  async#inputTarget(at) {
    const { contexts } = await this.#browser.send("browsingContext.getTree", { root: this.context });
    let node = contexts[0];
    let x = at?.x ?? 0, y = at?.y ?? 0;
    for (;; ) {
      const kids = node.children ?? [];
      if (kids.length === 0)
        break;
      const frames = await this.eval(`[...document.querySelectorAll("iframe")].map((f) => { const r = f.getBoundingClientRect(); return { src: f.src, left: r.left + f.clientLeft, top: r.top + f.clientTop, right: r.right, bottom: r.bottom, focused: document.activeElement === f }; })`, node.context);
      const hit = frames.find((f) => at ? x >= f.left && x < f.right && y >= f.top && y < f.bottom : f.focused);
      const kid = hit && kids.find((k) => k.url.split("#")[0] === hit.src.split("#")[0]);
      if (!hit || !kid)
        break;
      x -= hit.left;
      y -= hit.top;
      node = kid;
    }
    return { context: node.context, x: Math.round(x), y: Math.round(y) };
  }
  async#pointer(pointerType, x, y) {
    const t = await this.#inputTarget({ x, y });
    await this.#browser.send("input.performActions", {
      context: t.context,
      actions: [{ type: "pointer", id: pointerType, parameters: { pointerType }, actions: [{ type: "pointerMove", x: t.x, y: t.y }, { type: "pointerDown", button: 0 }, { type: "pointerUp", button: 0 }] }]
    });
  }
  tap(x, y) {
    return this.#pointer("touch", x, y);
  }
  click(x, y) {
    return this.#pointer("mouse", x, y);
  }
  async key(code, key = code) {
    const value = WEBDRIVER_KEYS[key] ?? (key.length === 1 ? key : undefined);
    if (value === undefined)
      throw new Error(`bidi.ts: no WebDriver value for key ${key} (code ${code})`);
    await this.#browser.send("input.performActions", {
      context: (await this.#inputTarget()).context,
      actions: [{ type: "key", id: "keyboard", actions: [{ type: "keyDown", value }, { type: "keyUp", value }] }]
    });
  }
}
var WEBDRIVER_KEYS = {
  Enter: "\uE007",
  Escape: "\uE00C",
  Tab: "\uE004",
  Backspace: "\uE003",
  ArrowLeft: "\uE012",
  ArrowUp: "\uE013",
  ArrowRight: "\uE014",
  ArrowDown: "\uE015",
  Shift: "\uE008",
  Control: "\uE009"
};

// tests/web/webdriver.ts
import { existsSync as existsSync5 } from "fs";

// tests/web/serve.ts
import { existsSync as existsSync4, readFileSync as readFileSync4 } from "fs";
import { join as join4 } from "path";
import { posix } from "path";
var TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".png": "image/png"
};
function readHeaders(dist) {
  const file = join4(dist, "_headers");
  if (!existsSync4(file))
    return [];
  const rules = [];
  for (const line of readFileSync4(file, "utf8").split(`
`)) {
    if (!line.trim())
      continue;
    if (!line.startsWith(" "))
      rules.push({ pattern: line.trim(), headers: {} });
    else {
      const [k, ...v] = line.trim().split(":");
      rules[rules.length - 1].headers[k.trim()] = v.join(":").trim();
    }
  }
  return rules;
}
var preloads = new Map;
var PRELOAD = "/__og_preload.js";
var matches = (pattern, path) => pattern === path || pattern.endsWith("*") && path.startsWith(pattern.slice(0, -1)) || pattern.startsWith("/*.") && path.endsWith(pattern.slice(2));
function serve(o) {
  const rules = readHeaders(o.dist);
  return Bun.serve({
    port: 0,
    hostname: "127.0.0.1",
    async fetch(req) {
      const url = new URL(req.url);
      o.onRequest?.(url.pathname);
      const headers = { "cache-control": "no-store" };
      const isolation = o.isolate ? { "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp", "cross-origin-resource-policy": "cross-origin" } : {};
      if (url.pathname === "/result") {
        o.onResult?.(await req.json());
        return new Response("ok", { headers });
      }
      const preload = preloads.get(Number(url.port));
      if (url.pathname === PRELOAD)
        return new Response((preload ?? []).join(`;
`), { headers: { ...headers, ...isolation, "content-type": TYPES[".js"] } });
      const first = (html) => preload?.length ? html.replace(/<head[^>]*>/i, (h) => `${h}<script src="${PRELOAD}"></script>`) : html;
      const page = o.extra?.[url.pathname];
      if (page !== undefined)
        return new Response(first(page), { headers: { ...headers, ...isolation, ...o.headers, "content-type": TYPES[".html"] } });
      if (!url.pathname.startsWith("/game/"))
        return new Response("not found", { status: 404, headers });
      let rel = posix.normalize(decodeURIComponent(url.pathname.slice("/game".length)));
      if (rel.endsWith("/"))
        rel += "index.html";
      const path = join4(o.dist, rel);
      if (!path.startsWith(o.dist) || !await Bun.file(path).exists())
        return new Response("not found", { status: 404, headers });
      for (const r of rules)
        if (matches(r.pattern, rel))
          Object.assign(headers, Object.fromEntries(Object.entries(r.headers).map(([k, v]) => [k.toLowerCase(), v])));
      if (o.isolate)
        Object.assign(headers, isolation);
      else {
        delete headers["cross-origin-opener-policy"];
        delete headers["cross-origin-embedder-policy"];
      }
      headers["cache-control"] = "no-store";
      Object.assign(headers, o.headers);
      const ext = rel.slice(rel.lastIndexOf("."));
      headers["content-type"] = TYPES[ext] ?? "application/octet-stream";
      if (rel === "/index.html" && o.told) {
        const told = o.told();
        let html = readFileSync4(path, "utf8");
        if (told !== null)
          html = html.replace("<head>", `<head><script>window.__OG_STAGE_HOST__=${JSON.stringify(told)}</script>`);
        return new Response(first(html), { headers });
      }
      if (ext === ".html" && preload?.length)
        return new Response(first(readFileSync4(path, "utf8")), { headers });
      const slow = o.throttle && (ext === ".wasm" || rel.startsWith("/cooked/"));
      if (!slow)
        return new Response(Bun.file(path), { headers });
      const bytes = new Uint8Array(readFileSync4(path));
      const chunk = 32 * 1024;
      const delay = chunk / o.throttle * 1000;
      let at = 0;
      const body = new ReadableStream({
        async pull(c) {
          if (at >= bytes.length)
            return c.close();
          await new Promise((r) => setTimeout(r, delay));
          c.enqueue(bytes.subarray(at, at + chunk));
          at += chunk;
        }
      });
      headers["content-length"] = String(bytes.length);
      return new Response(body, { headers });
    }
  });
}

// tests/web/webdriver.ts
function safariDriverPath(argv = process.argv) {
  const i = argv.indexOf("--safari");
  const given = i >= 0 ? argv[i + 1] : undefined;
  const path = (given && !given.startsWith("--") ? given : undefined) ?? process.env.SAFARIDRIVER ?? "/usr/bin/safaridriver";
  if (!existsSync5(path))
    throw new Error(`no safaridriver at ${path}: Safari's WebDriver ships with macOS (pass --safari <path> or set SAFARIDRIVER)`);
  return path;
}
var ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
var KEYS = {
  ArrowUp: "\uE013",
  ArrowDown: "\uE015",
  ArrowLeft: "\uE012",
  ArrowRight: "\uE014",
  Enter: "\uE007",
  Escape: "\uE00C",
  Tab: "\uE004",
  Backspace: "\uE003",
  Space: "\uE00D",
  ShiftLeft: "\uE008",
  ControlLeft: "\uE009",
  AltLeft: "\uE00A",
  MetaLeft: "\uE03D"
};
var HOOK = `(() => {
  if (globalThis.__og_wd_log__) return;
  const buf = (globalThis.__og_wd_log__ = []);
  const text = (a) => { try { return a instanceof Error ? (String(a) + (a.stack ? "\\n" + a.stack : "")) : typeof a === "object" ? JSON.stringify(a) : String(a); } catch { return String(a); } };
  for (const level of ["error", "warn"]) {
    const was = console[level].bind(console);
    console[level] = (...a) => { buf.push(level + ": " + a.map(text).join(" ")); was(...a); };
  }
  addEventListener("error", (e) => buf.push("exception: " + (e.error ? text(e.error) : e.message)));
  addEventListener("unhandledrejection", (e) => buf.push("exception: " + text(e.reason)));
})()`;

class Safari {
  #base;
  #proc;
  #session;
  #current = "";
  simulator;
  capabilities;
  constructor(base, proc, session, capabilities, simulator) {
    this.#base = base;
    this.#proc = proc;
    this.#session = session;
    this.capabilities = capabilities;
    this.simulator = simulator;
  }
  static async launch(o = {}) {
    const probe = Bun.serve({ port: 0, fetch: () => new Response("") });
    const port = probe.port;
    probe.stop();
    const proc = Bun.spawn([o.driver ?? safariDriverPath(), "-p", String(port)], { stdout: "ignore", stderr: "ignore" });
    const base = `http://127.0.0.1:${port}`;
    const t0 = performance.now();
    for (;; ) {
      const up = await fetch(`${base}/status`).then((r) => r.ok, () => false);
      if (up)
        break;
      if (performance.now() - t0 > 20000) {
        proc.kill();
        throw new Error("safaridriver did not answer on its port in 20 s");
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    const caps = o.simulator ? { browserName: "safari", platformName: "iOS", "safari:useSimulator": true, "safari:deviceUDID": o.simulator } : { browserName: "safari", platformName: "mac" };
    let created;
    for (let tries = 0;; tries++) {
      created = await (await fetch(`${base}/session`, { method: "POST", body: JSON.stringify({ capabilities: { alwaysMatch: caps } }) })).json();
      if (created.value.sessionId)
        break;
      if (tries >= 2) {
        proc.kill();
        throw new Error(`safaridriver did not create a session: ${created.value.error}: ${created.value.message} (quit a Safari already open: one safaridriver did not launch rejects every session and the request times out; once: sudo safaridriver --enable)`);
      }
      await new Promise((r) => setTimeout(r, 3000));
    }
    const browser = new Safari(base, proc, created.value.sessionId, created.value.capabilities ?? {}, !!o.simulator);
    await browser.send("POST", "/timeouts", { script: 30 * 60000, pageLoad: 5 * 60000, implicit: 0 });
    browser.#current = await browser.send("GET", "/window");
    if (!o.simulator && o.width && o.height)
      await browser.send("POST", "/window/rect", { x: 0, y: 0, width: o.width, height: o.height + 100 });
    return browser;
  }
  async send(method, path, body) {
    const r = await fetch(`${this.#base}/session/${this.#session}${path}`, { method, ...method === "POST" ? { body: JSON.stringify(body ?? {}) } : {} });
    const j = await r.json();
    if (!r.ok)
      throw new Error(`WebDriver ${method} ${path}: ${j.value?.error}: ${j.value?.message}`);
    return j.value;
  }
  async focus(handle) {
    if (this.#current === handle)
      return;
    await this.send("POST", "/window", { handle });
    this.#current = handle;
  }
  #first = true;
  async open(url, log = []) {
    let handle;
    if (this.#first) {
      this.#first = false;
      handle = this.#current;
    } else {
      handle = (await this.send("POST", "/window/new", { type: "tab" })).handle;
    }
    const page = new SafariPage(this, handle, log);
    if (url !== "about:blank")
      await page.send("Page.navigate", { url });
    return page;
  }
  async closed(handle) {
    if (this.#current !== handle)
      return;
    const left = await this.send("GET", "/window/handles").catch(() => []);
    this.#current = "";
    if (left[0])
      await this.focus(left[0]);
  }
  reverse(_port) {}
  async close() {
    await Promise.race([this.send("DELETE", "").catch(() => {}), new Promise((r) => setTimeout(r, 1e4))]);
    this.#proc.kill();
    await this.#proc.exited;
  }
}

class SafariPage {
  #browser;
  handle;
  log;
  #init = [];
  constructor(browser, handle, log) {
    this.#browser = browser;
    this.handle = handle;
    this.log = log;
  }
  async#cmd(method, path, body) {
    await this.#browser.focus(this.handle);
    return this.#browser.send(method, path, body);
  }
  async send(method, params = {}) {
    if (method === "Emulation.setDeviceMetricsOverride") {
      if (this.#browser.simulator)
        return;
      const want = { w: Number(params["width"]), h: Number(params["height"]) };
      for (let i = 0;i < 3; i++) {
        const rect = await this.#cmd("GET", "/window/rect");
        const inner = await this.eval("({ w: innerWidth, h: innerHeight })");
        if (inner.w === want.w && inner.h === want.h)
          return;
        await this.#cmd("POST", "/window/rect", { width: rect.width + want.w - inner.w, height: rect.height + want.h - inner.h });
      }
    } else if (method === "Page.addScriptToEvaluateOnNewDocument") {
      this.#init.push(String(params["source"]));
    } else if (method === "Emulation.setTouchEmulationEnabled") {} else if (method === "Page.navigate") {
      const port = Number(new URL(String(params["url"])).port);
      if (this.#init.length && port)
        preloads.set(port, [...preloads.get(port) ?? [], ...this.#init.splice(0)]);
      await this.#cmd("POST", "/url", { url: params["url"] });
      await this.#hook();
    } else if (method === "Page.reload") {
      await this.#cmd("POST", "/refresh");
      await this.#hook();
    } else if (method === "Page.close") {
      const all = await this.#cmd("GET", "/window/handles");
      if (all.length <= 1)
        return void await this.#cmd("POST", "/url", { url: "about:blank" });
      await this.#cmd("DELETE", "/window");
      await this.#browser.closed(this.handle);
    } else
      throw new Error(`webdriver.ts: no ${method} (cdp.ts's Page has it)`);
  }
  async#hook() {
    await this.#cmd("POST", "/execute/sync", { script: `${HOOK}; return true;`, args: [] }).catch(() => {});
  }
  async eval(expression) {
    const script = `const done = arguments[arguments.length - 1];
      const drain = () => { const b = globalThis.__og_wd_log__; return b ? b.splice(0) : []; };
      Promise.resolve().then(() => (${expression}
)).then(
        (v) => done({ v: v === undefined ? undefined : typeof v === "function" ? "{}" : JSON.stringify(v), log: drain() }),
        (e) => done({ e: String((e && (e.stack ? (e.message + "\\n" + e.stack) : e.message)) || e), log: drain() }));`;
    const r = await this.#cmd("POST", "/execute/async", { script, args: [] });
    if (r?.log?.length)
      this.log.push(...r.log);
    if (r?.e !== undefined)
      throw new Error(r.e);
    return r?.v === undefined || r.v === null ? undefined : JSON.parse(r.v);
  }
  async until(expression, timeoutMs = 30000) {
    const t0 = performance.now();
    for (;; ) {
      try {
        const v = await this.eval(expression);
        if (v)
          return v;
      } catch {}
      if (performance.now() - t0 > timeoutMs)
        throw new Error(`timed out after ${timeoutMs} ms waiting for ${expression}`);
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  async afterFrames(n) {
    await this.eval(`new Promise((r) => { let k = 0; const f = () => (++k >= ${n} ? r(true) : requestAnimationFrame(f)); requestAnimationFrame(f); })`);
  }
  async held(expression, what, o = {}) {
    const t0 = performance.now();
    const timeoutMs = o.timeoutMs ?? 30000;
    let seen = [];
    for (;; ) {
      const a = await this.eval(expression);
      await this.afterFrames(o.frames ?? 30);
      const b = await this.eval(expression);
      if (JSON.stringify(a) === JSON.stringify(b))
        return b;
      seen = [a, b];
      if (performance.now() - t0 > timeoutMs)
        throw new Error(`timed out after ${timeoutMs} ms waiting for ${what} to hold (last ${JSON.stringify(seen)})`);
    }
  }
  async evalChild(part, expression) {
    const frame = await this.#cmd("POST", "/execute/sync", {
      script: "return [...document.querySelectorAll('iframe')].find((f) => f.src.includes(arguments[0])) || null;",
      args: [part]
    });
    if (!frame?.[ELEMENT])
      throw new Error(`no frame at ${part}`);
    await this.#cmd("POST", "/frame", { id: frame });
    try {
      await this.#hook();
      return await this.eval(expression);
    } finally {
      await this.#cmd("POST", "/frame/parent");
    }
  }
  async screenshot() {
    const data = await this.#cmd("GET", "/screenshot");
    return Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
  }
  async#pointer(type, x, y) {
    await this.#cmd("POST", "/actions", {
      actions: [{ type: "pointer", id: type, parameters: { pointerType: type }, actions: [
        { type: "pointerMove", x: Math.round(x), y: Math.round(y), origin: "viewport", duration: 0 },
        { type: "pointerDown", button: 0 },
        { type: "pointerUp", button: 0 }
      ] }]
    });
    await this.#cmd("DELETE", "/actions").catch(() => {});
  }
  async tap(x, y) {
    await this.#pointer(this.#browser.simulator ? "touch" : "mouse", x, y);
  }
  async click(x, y) {
    await this.#pointer("mouse", x, y);
  }
  async key(code, key = code) {
    const value = KEYS[code] ?? (key.length === 1 ? key : undefined);
    if (value === undefined)
      throw new Error(`webdriver.ts: no WebDriver key for ${code}`);
    await this.#cmd("POST", "/actions", { actions: [{ type: "key", id: "keyboard", actions: [{ type: "keyDown", value }, { type: "keyUp", value }] }] });
    await this.#cmd("DELETE", "/actions").catch(() => {});
  }
}

// src/node/png.ts
function zlib() {
  return globalThis.process.getBuiltinModule("node:zlib");
}
function decodePng(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 8;
  let width = 0;
  let height = 0;
  let channels = 4;
  const idat = [];
  while (at < bytes.length) {
    const len = view.getUint32(at);
    const type = String.fromCharCode(...bytes.subarray(at + 4, at + 8));
    const data = bytes.subarray(at + 8, at + 8 + len);
    if (type === "IHDR") {
      width = view.getUint32(at + 8);
      height = view.getUint32(at + 12);
      const depth = data[8];
      const color = data[9];
      if (depth !== 8 || color !== 6 && color !== 2 || data[12] !== 0)
        throw new Error(`unsupported PNG (depth ${depth}, colour ${color}, interlace ${data[12]})`);
      channels = color === 6 ? 4 : 3;
    } else if (type === "IDAT")
      idat.push(data);
    else if (type === "IEND")
      break;
    at += 12 + len;
  }
  const joined = new Uint8Array(idat.reduce((n, d) => n + d.length, 0));
  idat.reduce((at, d) => (joined.set(d, at), at + d.length), 0);
  const raw = zlib().inflateSync(joined);
  const stride = width * channels;
  const out = new Uint8Array(width * height * 4);
  const prev = new Uint8Array(stride);
  const cur = new Uint8Array(stride);
  for (let y = 0;y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let i = 0;i < stride; i++) {
      const a = i >= channels ? cur[i - channels] : 0;
      const b = prev[i];
      const c = i >= channels ? prev[i - channels] : 0;
      let v = line[i];
      if (filter === 1)
        v += a;
      else if (filter === 2)
        v += b;
      else if (filter === 3)
        v += a + b >> 1;
      else if (filter === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      cur[i] = v & 255;
    }
    for (let x = 0;x < width; x++) {
      for (let k = 0;k < 4; k++)
        out[(y * width + x) * 4 + k] = k < channels ? cur[x * channels + k] : 255;
    }
    prev.set(cur);
  }
  return { width, height, rgba: out };
}
var CRC = (() => {
  const t = new Uint32Array(256);
  for (let n = 0;n < 256; n++) {
    let c = n;
    for (let k = 0;k < 8; k++)
      c = c & 1 ? 3988292384 ^ c >>> 1 : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

// tests/support/png.ts
import { readFileSync as readFileSync5 } from "fs";
var compareSource = readFileSync5(new URL("../../../../crates/og-tests/src/harness/compare.rs", import.meta.url), "utf8");
function parse(what, pattern) {
  const got = compareSource.match(pattern)?.[1];
  if (got === undefined)
    throw new Error(`png.ts could not read ${what} out of crates/og-tests/src/harness/compare.rs`);
  return got;
}
function field(block, name) {
  const got = block.match(new RegExp(`\\b${name}\\s*:\\s*([0-9.]+)`))?.[1];
  if (got === undefined)
    throw new Error(`png.ts could not read ${name} out of compare.rs`);
  return Number(got);
}
var defaultBlock = parse("Tolerance::default", /fn default\(\) -> Self \{\s*Tolerance \{([\s\S]*?)\}/);
var TOLERANCE = {
  channel: field(defaultBlock, "channel"),
  outliers: field(defaultBlock, "max_outlier_fraction"),
  rmse: field(defaultBlock, "rmse"),
  bias: field(defaultBlock, "max_bias")
};
var RECORDING = parse("RECORDING_TIER", /pub const RECORDING_TIER: &str = "([^"]+)"/);
function deviation(image) {
  let sum = 0, squares = 0;
  const n = image.width * image.height;
  for (let p = 0;p < image.rgba.length; p += 4) {
    const y = (0.2126 * image.rgba[p] + 0.7152 * image.rgba[p + 1] + 0.0722 * image.rgba[p + 2]) / 255;
    sum += y;
    squares += y * y;
  }
  return Math.sqrt(Math.max(0, squares / n - (sum / n) ** 2));
}
var BLANK = 0.004;
function blankFrame(actual) {
  if (actual.width * actual.height === 0)
    return "the frame has no pixels";
  const sd = deviation(actual);
  return sd < BLANK ? `the frame is effectively blank/one colour (luminance deviation ${sd.toFixed(5)})` : undefined;
}

// tests/web/pf-tmp.ts
var args = process.argv.slice(2);
var opt = (name) => args.includes(name) ? args[args.indexOf(name) + 1] : undefined;
var here = dirname(fileURLToPath2(import.meta.url));
var pkg = join5(here, "..", "..");
var repo = "/";
var projectArg = opt("--project");
var playtestArg = opt("--playtest");
if (!projectArg || !playtestArg)
  throw new Error("write --project <dir> (relative to the repository) and --playtest <file> (relative to the project)");
var project = join5(repo, projectArg);
var android = androidOf(args);
var safari = args.includes("--safari") ? safariDriverPath(args) : undefined;
if (opt("--tier") !== undefined && opt("--tier") !== "compat")
  throw new Error(`--tier ${opt("--tier")}: the only tier to ask for is compat`);
var compat = opt("--tier") === "compat";
var label = `${android ? "chrome-android" : safari ? "safari" : args.includes("--firefox") ? "firefox" : "chrome"}${compat ? "-compat" : ""}`;
var work = join5(pkg, "dist", "test-playtest-frames");
var out = resolve2(opt("--out") ?? join5(work, basename(project)));
var TICK_RATE = 60;
var playtest = JSON.parse(process.env.PF_SCRIPT);
var [WIDTH, HEIGHT] = (opt("--size") ?? playtest.size ?? "1280x720").split("x").map(Number);
if (!(WIDTH > 0 && HEIGHT > 0))
  throw new Error(`--size ${opt("--size")}: write WIDTHxHEIGHT`);
var SCRIPT = playtest.script;
var SHOTS = playtest.shots;
if (args.includes("--print")) {
  console.log(JSON.stringify({ project, size: `${WIDTH}x${HEIGHT}`, script: SCRIPT, shots: SHOTS.map((s) => `${s.name}@${s.tick}`) }, null, 1));
  process.exit(0);
}
var firefox = args.includes("--firefox") ? firefoxPath(args) : undefined;
var chrome = firefox || android || safari ? "" : chromePath(args);
var dist = process.env.PF_DIST;
var html = `<!doctype html><html><head><meta charset="utf-8"><title>playtest frames</title>
<style>html,body{margin:0;background:#14161b}canvas{display:block;width:${WIDTH}px;height:${HEIGHT}px}</style></head>
<body><canvas></canvas><script type="module" src="/game/driven-page.js"></script></body></html>`;
var server = serve({ dist, isolate: true, extra: { "/playtest-frames.html": html } });
var browser = firefox ? await Firefox.launch({ firefox, headless: false }) : safari ? await Safari.launch({ driver: safari, width: WIDTH, height: HEIGHT }) : await Browser.from(args, { chrome, width: WIDTH, height: HEIGHT, reverse: [server.port] });
var log = [];
var dir = join5(out, label);
mkdirSync3(dir, { recursive: true });
var result = { browser: label, size: `${WIDTH}x${HEIGHT}`, script: SCRIPT, shots: {} };
if (browser instanceof Browser && browser.device)
  result["device"] = browser.device;
var failures = 0;
var t0 = performance.now();
var tab;
try {
  tab = await browser.open("about:blank", log);
  await tab.send("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
  await tab.send("Page.navigate", { url: `http://127.0.0.1:${server.port}/playtest-frames.html?project=${encodeURIComponent(JSON.stringify(JSON.parse(process.env.PF_STARTUP ?? "{}")))}${compat ? "&tier=compat" : ""}` });
  await tab.until("globalThis.__og_shell__ || globalThis.__og_shell_error__", 90000);
  const failed = await tab.eval("globalThis.__og_shell_error__");
  if (failed)
    throw new Error(`the engine did not start: ${failed}
${(await tab.eval("globalThis.__og_log__ ?? []")).slice(-20).join(`
`)}`);
  result["renderer"] = await tab.eval("__og_shell__.tier");
  const adapterInfo = await tab.eval(`navigator.gpu.requestAdapter({ powerPreference: "high-performance", featureLevel: "compatibility" }).then((a) => a && a.info && { vendor: a.info.vendor, architecture: a.info.architecture, isFallbackAdapter: a.info.isFallbackAdapter }).catch(() => null)`).catch(() => null);
  result["adapter"] = adapterName(adapterInfo);
  result["software"] = Boolean(adapterInfo?.isFallbackAdapter);
  result["textureFormat"] = await tab.eval("__og_shell__.ready.textureFormat");
  result["textures"] = await tab.eval("__og_shell__.ready.textures");
  const refused = await tab.eval(`__og_shell__.call("probe", "commands", { script: ${JSON.stringify(SCRIPT)} }).then((v) => "answered " + JSON.stringify(v), (e) => String(e && e.message || e))`);
  if (refused !== "probe.commands: script must be a string, not object")
    throw new Error(`commands with an object: ${refused}`);
  result["refused"] = refused;
  const scheduled = await tab.eval(`__og_shell__.call("probe", "commands", ${JSON.stringify(SCRIPT)})`);
  if (!scheduled?.scheduled)
    throw new Error(`the playtest's script was not scheduled: ${JSON.stringify(scheduled)}`);
  const frames = await tab.eval(`(async () => {
    const shell = globalThis.__og_shell__;
    const ticks = ${JSON.stringify(SHOTS.map((s) => s.tick))};
    const shots = [];
    let tick = 0;
    for (const want of ticks) {
      while (tick < want) {
        const answer = await shell.call("frame", 1000 / ${TICK_RATE});
        if (!answer || answer.ok === false) throw new Error("frame refused at tick " + tick + ": " + JSON.stringify(answer));
        tick = answer.tick ?? tick + 1;
      }
      globalThis.__og_shots__ = shots;
      // The web's capture is deferred: null means the frame's readback has
      // not landed yet, ask again; the clock is held,
      // so no tick passes between the asks.
      let shot = await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      for (let again = 0; !shot && again < 240; again++) {
        await new Promise((r) => setTimeout(r, 16));
        shot = await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      }
      shots.push(shot);
    }
    globalThis.__og_shots__ = shots;
    return tick;
  })()`);
  result["ticks"] = frames;
  const timed = Number(opt("--time") ?? 0);
  if (timed > 0) {
    const t = await tab.eval(`(async () => {
      const shell = globalThis.__og_shell__;
      const each = [];
      const start = performance.now();
      for (let i = 0; i < ${timed}; i++) {
        const t = performance.now();
        const answer = await shell.call("frame", 1000 / ${TICK_RATE});
        if (!answer || answer.ok === false) throw new Error("frame refused: " + JSON.stringify(answer));
        each.push(performance.now() - t);
      }
      await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      return { each, total: performance.now() - start };
    })()`);
    const sorted = [...t.each].sort((a, b) => a - b);
    const at = (q) => +sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))].toFixed(2);
    const frameMs = { frames: timed, median: at(0.5), p95: at(0.95), withGpu: +(t.total / timed).toFixed(2) };
    result["frameMs"] = frameMs;
    console.log(`frame time (${label}, ${timed} frames after tick ${frames}): median ${frameMs.median} ms, p95 ${frameMs.p95} ms, ${frameMs.withGpu} ms each with the GPU's work (the frames and one capture)`);
  }
  const shots = await tab.eval("globalThis.__og_shots__");
  for (const [i, s] of SHOTS.entries()) {
    const shot = shots[i];
    if (!shot?.png)
      throw new Error(`${s.name}: the capture answered ${JSON.stringify(shot)?.slice(0, 200)}`);
    const bytes = Uint8Array.from(atob(shot.png), (c) => c.charCodeAt(0));
    const file = join5(dir, `${s.name}.png`);
    writeFileSync3(file, bytes);
    const row = { tick: shot.tick, size: `${shot.width}x${shot.height}` };
    result["shots"][s.name] = row;
    const problem = shot.width !== WIDTH || shot.height !== HEIGHT ? `captured ${shot.width}x${shot.height}, not ${WIDTH}x${HEIGHT}` : blankFrame(decodePng(bytes));
    if (problem) {
      failures++;
      row["error"] = problem;
    }
    console.log(`${problem ? `FAIL ${s.name} (${label}, tick ${shot.tick}): ${problem}` : `ok   ${s.name} (${label}, tick ${shot.tick})`}: ${file}`);
  }
  const stopped = await tab.eval("__og_shell__.error");
  if (stopped)
    throw new Error(`the engine stopped: ${JSON.stringify(stopped)}`);
  const engine = await tab.eval("globalThis.__og_log__ ?? []");
  result["engine"] = engine.slice(-40);
  const errors = [...engine.filter((l) => l.startsWith("error:")), ...log.filter((l) => l.startsWith("exception:"))];
  if (errors.length > 0)
    throw new Error(`${errors.length} error(s) in the Worker's console or the page:
${errors.slice(0, 5).join(`
`)}`);
} catch (e) {
  failures++;
  const engine = await tab?.eval("globalThis.__og_log__ ?? []").catch(() => []) ?? [];
  result["error"] = [String(e instanceof Error ? e.stack : e), ...engine.slice(-20)].join(`
`);
  console.log(`FAIL ${result["error"]}`);
} finally {
  await browser.close();
  server.stop();
}
result["ms"] = Math.round(performance.now() - t0);
result["log"] = log.slice(-40);
var report = join5(out, `playtest-frames-${label}.json`);
writeFileSync3(report, JSON.stringify(result, null, 2) + `
`);
console.log(`${failures === 0 ? "PASS" : "FAIL"} ${project} ${playtestArg} on ${label}: ${SHOTS.length} frame(s) in ${result["ms"]} ms, written to ${dir} to look at; ${report}`);
process.exit(failures === 0 ? 0 : 1);
