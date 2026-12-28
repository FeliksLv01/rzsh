"""Run against a rzsh binary or upstream zsh-autosuggestions.zsh in a real ZLE."""
import os
from pathlib import Path
import pty
import re
import select
import signal
import sys
import tempfile
import time

target = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/release/rzsh').resolve()


def until(token):
    data = b''
    deadline = time.monotonic() + 5
    while token not in re.sub(rb'\x1b\[[0-9;]*m', b'', data):
        assert select.select([fd], [], [], max(0, deadline - time.monotonic()))[0], (token, data)
        data += os.read(fd, 8192)
    return data


with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    (home / '.config').mkdir()
    (home / '.config/rzsh.toml').write_text(
        'modules = ["completion","key-bindings","shell","highlighting","autosuggestions"]\n')
    (home / '.zsh_history').write_text('cd Example\necho foo/bar-baz\ncat unique-history\n')
    (home / 'unique-file').touch()
    (home / '.zshrc').write_text(r'''
HISTFILE=$HOME/.zsh_history
fc -R "$HISTFILE"
bindkey -e
if [[ $TARGET == *.zsh ]]; then
  source "$TARGET"
else
  eval "$("$TARGET" init zsh)"
fi
WORDCHARS=''
bindkey '^[[1;5C' forward-word
probe() { print -r -- "$BUFFER" >> ~/result; print -rn -- PROBED }
zle -N probe
bindkey '^X' probe
enter_vi() { bindkey -A viins main; zle -K viins }
zle -N enter_vi
bindkey '^T' enter_vi
KEYTIMEOUT=5
vi_probe() { print -r -- "$KEYMAP $CURSOR $BUFFER" >> ~/result; print -rn -- CHECKED }
zle -N vi_probe
for map in viins vicmd; do
  bindkey -M "$map" '^X' vi_probe
done
PS1='READY> '
''')
    pid, fd = pty.fork()
    if not pid:
        os.chdir(tmp)
        os.execve('/bin/zsh', ['zsh', '-di'], dict(
            HOME=tmp, ZDOTDIR=tmp, TARGET=str(target), TERM='xterm-256color',
            LANG='en_US.UTF-8', PATH='/usr/bin:/bin', SHELL_SESSIONS_DISABLE='1'))
    try:
        until(b'\x1b[?2004h')
        os.write(fd, b'cd')
        until(b'Example')
        os.write(fd, b'\r')
        redraw = until(b'\x1b[?2004h').split(b'\n')[0]
        # Erase the eight cells of " Example" before advancing to the next line.
        assert b'\x1b[K' in redraw or b'        ' in re.sub(rb'\x1b\[[0-9;]*m', b'', redraw), redraw
        for key, expected in [
            (b'\x01\x05', 'echo fo'),
            (b'\x01\x05\x05', 'echo foo/bar-baz'),
            (b'\x05', 'echo foo/bar-baz'),
            (b'\x1b[C', 'echo foo/bar-baz'),
            (b'\x1bf', 'echo foo/'),
            (b'\x1b[1;5C', 'echo foo/'),
            (b'\t', 'cat unique-file'),
        ]:
            os.write(fd, b'cat uni' if key == b'\t' else b'echo fo')
            until(b'history' if key == b'\t' else b'bar-baz')
            os.write(fd, key + b'\x18')
            until(b'PROBED')
            actual = (home / 'result').read_text().splitlines()[-1].rstrip()
            assert actual == expected, (key, actual, expected)
            os.write(fd, b'\x15')
            time.sleep(0.12)
        os.write(fd, b'\x14echo fo')
        until(b'bar-baz')
        for keys, expected in [
            (b'\x1b0$', 'vicmd 6 echo fo'),
            (b'0A', 'main 7 echo fo'),
            (b'\x1be', 'vicmd 7 echo foo'),
            (b'$', 'vicmd 15 echo foo/bar-baz'),
        ]:
            for k in keys:
                os.write(fd, bytes([k]))
                time.sleep(0.1)
            os.write(fd, b'\x18')
            until(b'CHECKED')
            actual = (home / 'result').read_text().splitlines()[-1]
            assert actual == expected, (keys, actual, expected)
        print(target.name, 'Enter, Ctrl-E, Right, Alt-F, Ctrl-Right, Tab and Vi motions passed')
    finally:
        os.kill(pid, signal.SIGHUP)
        os.close(fd)
        os.waitpid(pid, 0)
