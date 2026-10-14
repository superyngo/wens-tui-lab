"""Drive the real binary in a pty: send keys / SGR mouse, print the emulated screen."""
import os, pty, sys, time, select, json, pyte

def show(screen):
    """Like pyte's Screen.display, but tolerant of orphaned wide-glyph continuation cells
    (pyte stores "" there and crashes when the glyph's first half was overwritten)."""
    from wcwidth import wcwidth
    rows = []
    for y in range(screen.lines):
        line, skip = [], False
        for x in range(screen.columns):
            ch = screen.buffer[y][x].data
            if skip:
                skip = False
                continue
            if not ch:
                line.append("?")  # orphan: visible marker so tests can spot it
                continue
            line.append(ch)
            skip = wcwidth(ch[0]) == 2
        rows.append("".join(line))
    return rows

def run(args, steps, cols=80, rows=24, env_extra=None):
    pid, fd = pty.fork()
    if pid == 0:
        env = dict(os.environ, TERM="xterm-256color", **(env_extra or {}))
        os.execvpe(args[0], args, env)
    import fcntl, termios, struct
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    screen = pyte.Screen(cols, rows); stream = pyte.ByteStream(screen)
    def pump(t=0.4):
        end = time.time() + t
        while time.time() < end:
            r, _, _ = select.select([fd], [], [], 0.05)
            if r:
                try: stream.feed(os.read(fd, 65536))
                except OSError: return
    pump(0.8)
    for step in steps:
        if step[0] == "shot":
            print(f"----- {step[1]}"); print("\n".join(show(screen)))
            continue
        if step[0] == "key": os.write(fd, step[1].encode())
        elif step[0] == "mouse":  # (kind, button, x, y) 0-based cells
            _, b, x, y, up = step
            os.write(fd, f"\x1b[<{b};{x+1};{y+1}{'m' if up else 'M'}".encode())
        elif step[0] == "tap":  # Termux tap: press + release on one cell
            _, x, y = step
            os.write(fd, f"\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m".encode())
        elif step[0] == "wheel":  # Termux swipe: a burst of wheel events (64 up, 65 down)
            _, b, x, y, n = step
            os.write(fd, f"\x1b[<{b};{x+1};{y+1}M".encode() * n)
        elif step[0] == "resize":  # e.g. soft keyboard opening on a phone
            _, cols, rows = step
            fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
            screen.resize(rows, cols)
            os.kill(pid, __import__("signal").SIGWINCH)
        pump()
    os.write(fd, b"\x1b"); pump(0.2); os.write(fd, b"q"); pump(0.3)
    done, _ = os.waitpid(pid, os.WNOHANG)
    if not done:
        os.kill(pid, 9); os.waitpid(pid, 0); print("!! did not exit on esc,q")

if __name__ == "__main__":
    spec = json.load(open(sys.argv[1]))
    run(spec["args"], spec["steps"], spec.get("cols", 80), spec.get("rows", 24))
