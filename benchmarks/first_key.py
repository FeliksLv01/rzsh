"""Compare login prompt and first highlight latency in fresh macOS Zsh PTYs."""
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import statistics
import sys
import tempfile
import time

clock = time.monotonic
home = Path.home()
old, new = [Path(arg).resolve() for arg in sys.argv[1:3]]
rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 20


def sample(profile, binary):
    env = dict(os.environ, ZDOTDIR=str(profile), TERM='xterm-256color',
               SHELL_SESSIONS_DISABLE='1', XDG_CACHE_HOME=str(profile/'cache'),
               RZSH_CONFIG=str(Path('examples/default.toml').resolve()), RZSH_BIN=str(binary))
    start = clock()
    pid, fd = pty.fork()
    if not pid:
        os.chdir(home)
        os.execve('/bin/zsh', ['zsh', '-il'], env)

    def until(marker):
        data = b''
        end = clock() + 8
        while marker not in data:
            if not select.select([fd], [], [], max(0, end-clock()))[0]:
                raise RuntimeError((marker, data[-180:]))
            data += os.read(fd, 8192)
        return clock()

    try:
        ready = until(b'\x1b[?2004h')
        key = clock()
        os.write(fd, b'g')
        painted = until(b'\x1b[32m')
        return (ready-start)*1000, (painted-key)*1000
    finally:
        os.kill(pid, signal.SIGHUP)
        os.close(fd)
        os.waitpid(pid, 0)


with tempfile.TemporaryDirectory() as d:
    results = {'before': [], 'after': []}
    variants = [('before', old), ('after', new)]
    for label, binary in variants:
        profile = Path(d)/label
        profile.mkdir()
        for name in ('.zshenv', '.zprofile'):
            if (home/name).is_file():
                shutil.copy(home/name, profile/name)
        script = (Path('benchmarks/extras.zsh').read_text().split('# Optional reference')[0])
        (profile/'.zshrc').write_text('HISTFILE=$ZDOTDIR/.zsh_history\nsource "' +
            str(Path('src/loader.zsh').resolve()) + '"\n' + script)
    for i in range(-2, rounds):
        for label, binary in variants[::1 if i % 2 else -1]:
            pair = sample(Path(d)/label, binary)
            if i >= 0:
                results[label].append(pair)
    for label, rows in results.items():
        for key, values in zip(('editor', 'first key'), zip(*rows)):
            print(label, key, 'median %.3f ms p95 %.3f ms' % (
                statistics.median(values), sorted(values)[(95*len(values)-1)//100]))
