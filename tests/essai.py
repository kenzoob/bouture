"""Essai de bout en bout : ouvre Bouture, le pilote par son pont MCP, monte, exporte, vérifie les fichiers.
   python tests/essai.py CHEMIN/VERS/bouture"""
import base64, json, os, subprocess, sys, threading, time

exe = os.path.abspath(sys.argv[1])
out = os.path.abspath("essai"); os.makedirs(out, exist_ok=True)
hide = {"creationflags": 0x08000000} if os.name == "nt" else {}
def ff(*a): subprocess.run(["ffmpeg", "-y", "-v", "error", *a], check=True, **hide)
def probe(p):
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_name,width,height:format=duration", "-of", "json", p], capture_output=True, text=True, **hide)
    return json.loads(r.stdout or "{}")
P = lambda n: os.path.join(out, n).replace("\\", "/")
ff("-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=4", "-f", "lavfi", "-i", "sine=440:d=4", "-c:v", "mpeg4", "-q:v", "4", "-c:a", "aac", P("a.mp4"))
ff("-f", "lavfi", "-i", "mandelbrot=s=1280x720:r=30", "-t", "4", "-c:v", "mpeg4", "-q:v", "4", P("b.mp4"))

p = subprocess.Popen([exe, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, **hide)
n = 0
def rpc(m, a):
    global n; n += 1
    p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": n, "method": m, "params": a}) + "\n").encode()); p.stdin.flush()
    while True:
        l = p.stdout.readline()
        if not l: raise SystemExit("le pont s'est fermé")
        o = json.loads(l)
        if o.get("id") == n: return o.get("result", o)
def tool(name, img=None, **a):
    r = rpc("tools/call", {"name": name, "arguments": a}); t = ""
    for c in r["content"]:
        if c["type"] == "image": open(P(img), "wb").write(base64.b64decode(c["data"]))
        else: t += c["text"]
    return t
def trop_long():
    print("NON  trop long", flush=True)
    if sys.platform == "darwin": subprocess.run(["screencapture", "-x", P("mac.png")])
    os._exit(1)
g = threading.Timer(480, trop_long); g.daemon = True; g.start()
bad = []
def ok(name, cond, info=""):
    print("OK  " if cond else "NON ", name, info, flush=True)
    if not cond: bad.append(name)

t0 = time.time()
rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "essai", "version": "1"}})
r = tool("faire", c="new force"); ok("ouverture", "ouvre pas" not in r and "pas ouvert" not in r, r[:200])
print(tool("faire", c=f"media {P('a.mp4')} {P('b.mp4')}")); time.sleep(3)
print(tool("faire", c='add m2\nadd m3\ntrans Cube 4\ntext "Bonjour été" at=0.5 dur=2 style=titre\nfx 4 flou'))
print(tool("etat"))
tool("voir", "vue.jpg", t=1.0, l=640); ok("rendu", os.path.getsize(P("vue.jpg")) > 4000)
time.sleep(1); tool("voir", "ecran.png", ecran=True); ok("fenêtre", os.path.getsize(P("ecran.png")) > 20000)
print(tool("faire", c="info"))
print(tool("faire", c="play")); time.sleep(3); print(tool("faire", c="pause"))
R = 240 if sys.platform == "darwin" else 720  # le Mac de GitHub calcule l'image sans carte graphique
for f, opt, codec in [("h264.mp4", f"res={R} codec=h264", "h264"), ("prores.mov", f"res={R} codec=prores", "prores"), ("son.mp3", "codec=mp3", "mp3"), ("anim.gif", f"res={R // 2} codec=gif", "gif")]:
    r = tool("faire", c=f"export path={P(f)} {opt} wait"); j = probe(P(f)) if os.path.exists(P(f)) else {}
    d = float(j.get("format", {}).get("duration", 0)); cs = [s.get("codec_name") for s in j.get("streams", [])]
    print(f"{time.time() - t0:.0f} s", end=" "); ok("export " + f, codec in cs and abs(d - 7.5) < 1.2, f"{d:.2f} s {cs} {r[-160:]!r}")
r = tool("faire", c=f"save {P('p.bouture')}\nnew force\nopen {P('p.bouture')}"); e = tool("etat"); ok("transition", "Cube" in e); ok("enregistrer puis rouvrir", "Bonjour été" in e, r[-120:])
print("\n".join(l for l in e.splitlines()[:8]))
# chaque image a son gris : on vérifie que l'image montrée est la bonne, y compris la dernière quand le son dure plus longtemps
ff("-f", "lavfi", "-i", "color=gray:s=320x180:r=30:d=2,format=yuv420p,geq=lum='30+N*3':cb=128:cr=128", "-f", "lavfi", "-i", "sine=440:d=4", "-c:v", "libx264", "-crf", "8", "-c:a", "aac", P("gris.mp4"))
tool("faire", c=f"new force\nmedia {P('gris.mp4')}\nadd m2"); vu = []
for k, t in [(0, 0.01), (7, 7.5 / 30), (44, 44.5 / 30), (59, 59.5 / 30), (59, 3.9)]:
    tool("voir", "gris.jpg", t=t, l=320)
    g = subprocess.run(["ffmpeg", "-v", "error", "-i", P("gris.jpg"), "-vf", "format=rgb24,scale=1:1:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, **hide).stdout[0]
    vu.append((k, round((g / 1.1644 + 16 - 30) / 3, 1)))
ok("image exacte", all(abs(a - b) < 0.8 for a, b in vu), str(vu))
r = tool("faire", c=f"add gris.mp4\nadd absent.mp4\nexport path={P('rien.mp4')} wait"); ok("ligne fausse signalée, export retenu", "absent.mp4" in r and "pas lancé" in r and not os.path.exists(P("rien.mp4")), r)
print("NON : " + ", ".join(bad) if bad else "tout est bon"); p.kill()
sys.exit(bool(bad))
