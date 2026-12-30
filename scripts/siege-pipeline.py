"""Run from a Linux GPU host: python3 scripts/siege-pipeline.py ENGINE_CHECKOUT."""

import csv
import os
import re
import shutil
import statistics
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path


WINDOWS = [(1112, 1304), (1305, 1429)]
MODES = ("present",)
RUN = """
const {run} = await import(process.env.OG_ENGINE_PACKAGE + '/src/node/run.ts');
const [mode, ...args] = process.argv.slice(1);
const control = {
  beforeFrame(engine) {
    const step = mode === 'serial' ? engine.frame.bind(engine) : () => engine.present(performance.now());
    engine.frame = elapsed => {
      const answer = step(elapsed);
      if (answer.ok && answer.rendered === false) throw Error('Missing renderer');
      return answer;
    };
    delete control.beforeFrame;
  }
};
process.exit(await run(args, process, control));
"""


def prepare(root):
    os.chdir(root)
    engine = root / 'packages/engine'
    game = root / 'showcase/siege-night'
    target = Path(os.environ.get('CARGO_TARGET_DIR', 'target')).resolve()
    os.environ['PATH'] = f'{Path.home()}/.cargo/bin:{Path.home()}/.bun/bin:' + os.environ['PATH']
    # GPU hosts install the pinned compiler without the web and Windows components.
    os.environ['RUSTUP_TOOLCHAIN'] = re.search(r'channel = "([^"]+)"', (root / 'rust-toolchain.toml').read_text())[1]
    os.environ.update(OG_ENGINE_PACKAGE=str(engine), OG_GFX_BACKEND='vulkan')
    subprocess.run(['bun', 'scripts/assets.ts', 'ensure', 'templates', str(game)], check=True)
    subprocess.run(['cargo', 'run', '-q', '-p', 'og-idl', '--bin', 'og-idl-gen'], check=True)
    out = target / 'evidence/siege-steps'
    out.mkdir(parents=True, exist_ok=True)
    if not os.environ.get('SIEGE_EXPECT_END'):
        subprocess.run(['cargo', 'build', '--release', '-p', 'og-host-node'], check=True)
        shutil.copyfile(target / 'release/libog_host_node.so', out / 'control.node')
    subprocess.run(['cargo', 'build', '--release', '-p', 'og-host-node', '-p', 'og-cli',
                    '--features', 'og-runtime/frame-bench'], check=True)
    addon = out / 'engine.node'
    shutil.copyfile(target / 'release/libog_host_node.so', addon)
    os.environ['OG_NATIVE_ADDON'] = str(addon)
    build = subprocess.check_output(['bun', '-e', 'console.log(require(process.env.OG_NATIVE_ADDON).og_node_build())'], text=True).strip()
    os.environ['OG_ENGINE_BUILD'] = build
    out = out / build
    out.mkdir(exist_ok=True)
    subprocess.run([target / 'release/og', 'cook', '.'], cwd=game, check=True)
    subprocess.run(['bun', engine / 'src/node/build.ts', '--entry', game / 'src/main.ts',
                    '--out', out / 'game.js', '--target', 'native'], cwd=game, check=True)
    return game, out


def read(log, mode):
    # Each boundary closes the preceding host call, including any join after
    # the frame returned. Associate its costs with that call's tick and steps.
    start = host = end = None
    rows = []
    for line in log.read_text().splitlines():
        if line.startswith('@boundary '):
            now, script, checks, wait = map(float, line.split()[1:])
            if host is not None:
                tick, steps, pending = host
                interval = now - start
                rows.append((tick, steps, pending, interval, script, checks, wait, interval - script - checks))
            start, host = now, None
        elif line.startswith('@host '):
            _, tick, steps, pending = line.split()
            host = int(tick), int(steps), pending == 'true'
        elif match := re.match(r'tick (\d+) hash ([0-9a-f]+) entities ', line):
            end = match.groups()
        elif 'vulkan-cpu' in line:
            raise ValueError('software renderer')
    if not end or int(end[0]) <= WINDOWS[-1][1]:
        raise ValueError(f'{log}: missing endpoint')
    if mode == 'control':
        return rows, ':'.join(end)
    for lo, hi in WINDOWS:
        window = [r for r in rows if lo <= r[0] <= hi]
        if not window or any(r[2] != (mode != 'serial') for r in window):
            raise ValueError(f'{log}: missing window or wrong render path at {lo}')
    return rows, ':'.join(end)


def table(results):
    lines = ['run | ticks | n | steps:frames | interval | script | checks | finish_render | minus tests | end:hash',
             'All times in ms, median/p95. Pooled rows use all frames.']
    for mode in MODES:
        runs = [(name, rows, end) for name, (rows, end) in results.items() if name.startswith(mode)]
        runs.append((mode + '-all', [r for _, rows, _ in runs for r in rows], '-'))
        for name, rows, end in runs:
            for lo, hi in WINDOWS:
                window = [r for r in rows if lo <= r[0] <= hi]
                counts = Counter(r[1] for r in window)
                steps = ' '.join(f'{n}:{counts[n]}' for n in sorted(counts))
                fields = [name, f'{lo}-{hi}', str(len(window)), steps]
                for col in range(3, 8):
                    values = sorted(r[col] for r in window)
                    p95 = values[int((len(values) - 1) * .95 + .5)]
                    fields.append(f'{statistics.median(values):.2f}/{p95:.2f}')
                lines.append(' | '.join(fields + [end]))
    lines.append('Endpoint match: ' + ('yes' if len({end for _, end in results.values()}) == 1 else 'NO'))
    return '\n'.join(lines) + '\n'


def timeline(log):
    spans = defaultdict(lambda: defaultdict(list))
    sites = {}
    with log.with_suffix('.csv').open('w') as f:
        writer = csv.writer(f)
        writer.writerow(['tick', 'thread', 'start_ms', 'end_ms', 'stage', 'thread_cpu_ms'])
        for line in log.read_text().splitlines():
            if line.startswith('@join '):
                _, tick, caller = line.split(maxsplit=2)
                sites[int(tick)] = caller
            if line.startswith('@span '):
                _, tick, thread, start, end, stage = line.split(maxsplit=5)
                cpu, sep, label = stage.partition('|')
                if sep:
                    stage = label
                    spans[int(tick)][stage + '_cpu'].append((0, float(cpu)))
                writer.writerow([tick, thread, start, end, stage, cpu if sep else ''])
                if stage.startswith(('system ', 'part ')):
                    continue
                key = thread + '_' + stage if stage.startswith('lane_') else stage
                spans[int(tick)][key].append((float(start), float(end)))
    report = []
    for lo, hi in WINDOWS:
        ticks = sorted(t for t in spans if lo <= t <= hi)
        totals = defaultdict(list)
        for i, t in enumerate(ticks):
            frame = spans[t]
            for stage, pairs in frame.items():
                totals[stage].append(sum(b-a for a, b in pairs))
            # A worker submitted at N can run beside the NEXT simulation.
            # A join inside that simulation is blocked time, not overlap.
            if frame.get('worker') and i + 1 < len(ticks):
                nxt = spans[ticks[i + 1]]
                a, b = frame['worker'][0]
                c, d = nxt['simulation'][0]
                left, right = max(a, c), min(b, d)
                blocked = sum(max(0, min(y, right)-max(x, left)) for x, y in nxt['join'])
                totals['overlap'].append(max(0, right-left-blocked))
                if nxt['join']:
                    totals['join_at'].append(nxt['join'][0][0] - a)
        callers = Counter(sites[t] for t in ticks if t in sites)
        values = ' '.join(f'{k}={statistics.median(v):.3f}' for k, v in sorted(totals.items()) if v)
        report.append(f'{log.stem} {lo} median ms: {values} joins={dict(callers)}')
    return '\n'.join(report)


def category(stage):
    if stage in ('join', 'script', 'checks'):
        return {'join': 'blocked', 'script': 'test_script', 'checks': 'checks'}[stage]
    if stage == 'particle_history':
        return 'debris_fx'
    if not stage.startswith('system '):
        return None
    name = stage[7:]
    if not name.startswith('og.'):
        return 'game_script'
    if name.startswith('og.physics'):
        return 'physics'
    if name.startswith(('og.nav', 'og.crowd')):
        return 'nav_crowd'
    if name.startswith(('og.anim', 'og.boneAttachments', 'og.skeleton', 'og.flipbook')):
        return 'animation'
    if name.startswith(('og.destruction', 'og.debris', 'og.particles', 'og.vfx')):
        return 'debris_fx'
    return 'other'


# Nested waits take priority over the callbacks in which they occurred.
BUCKETS = ('blocked', 'test_script', 'checks', 'game_script', 'physics',
           'nav_crowd', 'animation', 'debris_fx', 'other')


def costs(frame, start, end):
    events = []
    for stage, a, b in frame:
        key = category(stage)
        if key and min(b, end) > max(a, start):
            events.extend([(max(a, start), key, 1), (min(b, end), key, -1)])
    active = Counter(other=1)
    totals = dict.fromkeys(BUCKETS, 0.)
    last = start
    for at, key, delta in sorted(events) + [(end, 'other', -1)]:
        totals[next(k for k in BUCKETS if active[k])] += at - last
        active[key] += delta
        last = at
    return dict(active_ms=end-start-totals['blocked'], **totals)


def breakdown(out, results):
    frames, steps, parts = [], [], []
    for run, (rows, _) in results.items():
        spans = defaultdict(list)
        with (out / f'{run}.csv').open() as f:
            for r in csv.DictReader(f):
                spans[int(r['tick'])].append((r['stage'], float(r['start_ms']), float(r['end_ms'])))
        occurrence = Counter()
        for tick, n, _, interval, *_ in rows:
            if not any(lo <= tick <= hi for lo, hi in WINDOWS):
                continue
            frame = spans[tick]
            # A zero-step present can repeat a tick. Both queues preserve order.
            seq = occurrence[tick]
            occurrence[tick] += 1
            a, b = [(x, y) for s, x, y in frame if s == 'simulation'][seq]
            ranges = sorted((x, y) for s, x, y in frame if s == 'step' and a <= x <= y <= b)
            if len(ranges) != n or any(not any(s.startswith('system ') and x <= t < y for s, t, _ in frame) for x, y in ranges):
                raise ValueError(f'{run}:{tick}: missing simulation steps or systems')
            base = dict(run=run, tick=tick, occurrence=seq, steps=n, interval_ms=interval)
            total = costs(frame, a, b)
            per_step = [costs(frame, x, y) for x, y in ranges]
            for i, step in enumerate(per_step):
                steps.append(dict(**base, step_end_tick=tick-n+i+1, **step))
            inside = sum(step['active_ms'] for step in per_step)
            frames.append(dict(**base, **total, between_ms=total['active_ms']-inside,
                               mean_step_ms=inside/n if n else None))
            previous = 'Start'
            batch = -1
            for s, x, y in frame:
                if s.startswith('part '):
                    _, index, cut, draws = s.split()
                    if index == '0':
                        batch += 1
                    if batch != seq:
                        continue
                    parts.append(dict(run=run, tick=tick, occurrence=seq, index=int(index), segment=f'{previous}:{cut}',
                                      draws=int(draws), start_ms=x, end_ms=y, finish_ms=y-x))
                    previous = cut
            if previous != 'End':
                raise ValueError(f'{run}:{tick}: missing encoder finish')
    report = ['Times in ms. Middle frame(s) and slowest ceil(5%) by host interval, pooled across runs.',
              'Medians by column. active_ms excludes blocked; between_ms is the subset outside p.frame steps.',
              'Finish segments belong to their dispatch tick, not the next host that may wait for them.']
    for lo, hi in WINDOWS:
        pool = sorted((r for r in frames if lo <= r['tick'] <= hi), key=lambda r: r['interval_ms'])
        mid = len(pool)//2
        for label, group in [('middle', pool[(len(pool)-1)//2:mid+1]), ('slow5', pool[-((len(pool)+19)//20):]), ('all', pool)]:
            counts = Counter(r['steps'] for r in group)
            report.append(f'{lo}-{hi} {label} steps:frames={dict(sorted(counts.items()))}')
            ids = {(r['run'], r['tick'], r['occurrence']) for r in group}
            selected = [s for s in steps if (s['run'], s['tick'], s['occurrence']) in ids]
            for kind, rows, keys in [('frame', group, ('interval_ms', 'between_ms', 'mean_step_ms')),
                                     ('step', selected, ())]:
                values = []
                for k in (*keys, 'active_ms', *BUCKETS):
                    samples = [r[k] for r in rows if r[k] is not None]
                    if samples:
                        values.append(f'{k}={statistics.median(samples):.3f}')
                report.append(f'  {kind} n={len(rows)} ' + ' '.join(values))
            if label != 'all':
                for r in group:
                    r['group'] = label
        segments = defaultdict(list)
        for p in parts:
            if lo <= p['tick'] <= hi:
                segments[p['segment']].append(p)
        for segment, rows in segments.items():
            ms = sorted(p['finish_ms'] for p in rows)
            report.append(f'  {segment} n={len(ms)} draws={statistics.median(p["draws"] for p in rows)} '
                          f'finish p50/p95={statistics.median(ms):.3f}/{ms[round(.95*(len(ms)-1))]:.3f}')
    for name, rows in [('frames', frames), ('steps', steps), ('finish', parts)]:
        with (out / f'{name}.csv').open('w') as f:
            writer = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for row in rows for k in row)))
            writer.writeheader()
            writer.writerows(rows)
    summary = '\n'.join(report) + '\n'
    (out / 'breakdown.txt').write_text(summary)
    print(summary)


def measure(game, out):
    results = {}
    summaries = []
    expected = os.environ.get('SIEGE_EXPECT_END')
    for name in ([] if expected else ['control']) + [f'present-{i}' for i in range(1, 4)]:
        mode = name.split('-')[0]
        log = out / f'{name}.log'
        if not log.exists():
            env = os.environ.copy()
            if mode == 'control':
                env['OG_NATIVE_ADDON'] = str(out.parent / 'control.node')
                env['OG_ENGINE_BUILD'] = subprocess.check_output(['bun', '-e', 'console.log(require(process.env.OG_NATIVE_ADDON).og_node_build())'], text=True, env=env).strip()
            partial = log.with_suffix('.partial')
            print('Running:', partial, flush=True)
            with partial.open('w') as f:
                subprocess.run(['bun', '-e', RUN, '--', mode, '--entry', out / 'game.js', '--root', game,
                                '--realtime', '--size', '1920x1080', '--audio', 'null', '--out', out / name,
                                '--commands', 'wait:15;ui:activate:#newgame;wait:1;play:night:26;quit'],
                               env=env, cwd=game, stdout=f, stderr=subprocess.STDOUT, check=True)
            read(partial, mode)
            partial.replace(log)
        if mode == 'control':
            _, expected = read(log, mode)
            print('Uninstrumented endpoint:', expected, flush=True)
            continue
        results[name] = read(log, mode)
        summaries.append(timeline(log))
        print(summaries[-1], flush=True)
    (out / 'timeline.txt').write_text('\n'.join(summaries) + '\n')
    report = table(results)
    (out / 'table.txt').write_text(report)
    print(report, end='')
    if len({end for _, end in results.values()}) != 1:
        raise ValueError('Endpoint mismatch')
    if any(end != expected for _, end in results.values()):
        raise ValueError(f'Endpoint differs from control {expected}')
    breakdown(out, results)
    print('Results:', out)
    print('ALL DONE')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    measure(*prepare(Path(sys.argv[1]).resolve()))
