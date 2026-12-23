"""python tests/collection.py <folder of games> <report folder> [pictures] [one game out of N] [regular expression]
Plays every game: crashes, blank or frozen screens, silence. Four cores are left to the user."""
import os, queue, re, subprocess, sys, threading, time
from pathlib import Path

games, out = Path(sys.argv[1]), Path(sys.argv[2])
pictures, every = (int(a) for a in (sys.argv[3:5] + ["1500", "1"][len(sys.argv[3:5]):]))
wanted = re.compile(sys.argv[5] if len(sys.argv) > 5 else "", re.I)
exe = Path(__file__).parent.parent / "target/release/segamark3native.exe"
out.mkdir(parents=True, exist_ok=True)
for old in out.glob("*.bmp"): old.unlink()
roms = [p for p in subprocess.run([exe, "--list", games], capture_output=True, text=True, encoding="utf8").stdout.splitlines() if wanted.search(p)][::every]
todo, results, lock = queue.SimpleQueue(), [], threading.Lock()
for job in enumerate(roms): todo.put(job)
report = open(out / "report.txt", "w", encoding="utf8")

def judge(line):
    f = line.strip().split("\t")
    if len(f) < 3 or f[1] != "OK": return "refuse", line.strip()
    v = dict(x.split("=") for x in f[2].split())
    return "vide" if int(v["couleurs"]) < 3 else "fige" if int(v["scenes"]) < 2 else "muet" if v["son"] == "0" else "ok", f[2]

def worker():
    """One process plays many games: starting one costs more than playing. It is replaced when a game brings it down."""
    p = None
    while True:
        try: k, rom = todo.get_nowait()
        except queue.Empty: break
        if p is None or p.poll() is not None:
            p = subprocess.Popen([exe, "--many"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf8", errors="replace")
        killed = threading.Event()
        late = threading.Timer(8 + pictures / 60, lambda p=p, killed=killed: (killed.set(), p.kill()))
        late.start()
        try:
            p.stdin.write(f"{pictures}\t{out / f'{k:04}.bmp'}\t{rom}\n"); p.stdin.flush()
            line = p.stdout.readline()
        except OSError: line = ""
        in_time = not killed.is_set()
        late.cancel()
        # A process being killed still looks alive for a moment: the next game must not go to it.
        if not line:
            try: code = p.wait(10)
            except subprocess.TimeoutExpired: p.kill(); code = p.wait()
            code &= 0xFFFFFFFF
        # Too slow by a hair: the answer came, but the process was already condemned.
        if line and killed.is_set(): p.wait()
        state, why = judge(line) if line else ("panne", f"[{code:x}]") if in_time else ("bloque", "")
        with lock:
            name = re.split(r"[\\/]", rom)[-1]
            results.append((state, k, name, why))
            # Pictures of what went well would fill the disk: one out of ten.
            if state == "ok" and len(roms) > 300 and k % 10: (out / f"{k:04}.bmp").unlink(missing_ok=True)
            # Written along the way: a test cut short still tells something.
            print(state, k, name, why, sep="\t", file=report, flush=True)
    if p: p.stdin.close(); p.wait()

began = time.time()
workers = [threading.Thread(target=worker) for _ in range(max(1, (os.cpu_count() or 4) - 4))]
for w in workers: w.start()
for w in workers: w.join()
speeds = sorted(int(re.search(r"vitesse=(\d+)", r[3])[1]) for r in results if "vitesse=" in r[3])
for s in ("ok", "muet", "fige", "vide", "refuse", "bloque", "panne"): print(s, sum(r[0] == s for r in results))
if speeds: print("images/s, avec les autres jeux en meme temps: pire", speeds[0], "median", speeds[len(speeds) // 2])
print(f"{len(roms)} jeux en {time.time() - began:.0f} s")
