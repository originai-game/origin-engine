"""Run from a Linux GPU host: python3 scripts/siege-pipeline.py ENGINE_CHECKOUT."""

import os
import re
import shutil
import statistics
import subprocess
import sys
from collections import Counter
from pathlib import Path


WINDOWS = [(1035, 1227), (1339, 1503)]
MODES = ("serial", "present")
RUN = """
const {run} = await import(process.env.OG_ENGINE_PACKAGE + '/src/node/run.ts');
const [mode, ...args] = process.argv.slice(1);
const control = {
  beforeFrame(engine) {
    const step = mode === 'present' ? () => engine.present(performance.now()) : engine.frame.bind(engine);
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
    subprocess.run(['cargo', 'build', '--release', '-p', 'og-host-node', '-p', 'og-cli',
                    '--features', 'og-runtime/frame-bench'], check=True)
    out = target / 'evidence/siege-pipeline'
    out.mkdir(parents=True, exist_ok=True)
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
    for lo, hi in WINDOWS:
        window = [r for r in rows if lo <= r[0] <= hi]
        if not window or any(r[2] != (mode == 'present') for r in window):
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


def measure(game, out):
    results = {}
    for i in range(1, 4):
        for mode in MODES:
            name = f'{mode}-{i}'
            log = out / f'{name}.log'
            if log.exists():
                print('Resume:', log, flush=True)
                results[name] = read(log, mode)
                continue
            partial = log.with_suffix('.partial')
            print('Running:', partial, flush=True)
            with partial.open('w') as f:
                subprocess.run(['bun', '-e', RUN, '--', mode, '--entry', out / 'game.js', '--root', game,
                                '--realtime', '--size', '1920x1080', '--audio', 'null', '--out', out / name,
                                '--commands', 'wait:15;ui:activate:#newgame;wait:1;play:night:26;quit'],
                               cwd=game, stdout=f, stderr=subprocess.STDOUT, check=True)
            results[name] = read(partial, mode)
            partial.replace(log)
    report = table(results)
    (out / 'table.txt').write_text(report)
    print(report, end='')
    print('ALL DONE')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    measure(*prepare(Path(sys.argv[1]).resolve()))
