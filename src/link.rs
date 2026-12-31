//! Lien avec Claude : serveur local dans l'app, pont MCP (`bouture mcp`) côté Claude.
use crate::style::*;
use eframe::egui::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Reply(Sender<Value>, Value);
impl Reply {
    pub fn send(self, s: String) { let _ = self.0.send(json!({"id": self.1, "text": s})); }
    pub fn image(self, s: String, b64: String, mime: &str) { let _ = self.0.send(json!({"id": self.1, "text": s, "image": b64, "mime": mime})); }
}
pub struct Request { pub tool: String, pub args: Value, pub reply: Reply, pub since: Instant, pub step: u8 }
type Clients = Arc<Mutex<Vec<(u64, String)>>>;
pub struct Host { rx: Receiver<Request>, queue: Vec<Request>, hold: Vec<Request>, clients: Clients, pub last: Option<(String, Instant)>, file: std::path::PathBuf, seen: usize }

fn info_file() -> std::path::PathBuf { crate::plat::conf().join("claude.json") }
pub fn command() -> String { format!("claude mcp add --scope user bouture -- \"{}\" mcp", std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()) }

impl Host {
    pub fn start(ctx: Context) -> Host {
        let (tx, rx) = channel();
        let clients: Clients = Default::default();
        let file = info_file();
        if let Ok(l) = TcpListener::bind("127.0.0.1:0") {
            let mut h = std::hash::DefaultHasher::new();
            use std::hash::{BuildHasher, Hash, Hasher};
            std::time::SystemTime::now().hash(&mut h);
            let token = format!("{:016x}{:016x}", h.finish(), std::collections::hash_map::RandomState::new().hash_one(std::process::id()));
            let _ = std::fs::write(&file, json!({"port": l.local_addr().map(|a| a.port()).unwrap_or(0), "token": token, "pid": std::process::id()}).to_string());
            let cl = clients.clone();
            std::thread::spawn(move || {
                for (n, s) in l.incoming().flatten().enumerate() {
                    let (tx, cl, ctx, token) = (tx.clone(), cl.clone(), ctx.clone(), token.clone());
                    std::thread::spawn(move || { let _ = serve(s, n as u64, &token, tx, &cl, &ctx); cl.lock().unwrap().retain(|c| c.0 != n as u64); ctx.request_repaint(); });
                }
            });
        }
        Host { rx, queue: vec![], hold: vec![], clients, last: None, file, seen: 0 }
    }
    pub fn next(&mut self) -> Option<Request> {
        if let Some(r) = self.queue.pop() { return Some(r); }
        let r = self.rx.try_recv().ok()?;
        self.last = Some((r.tool.clone(), Instant::now()));
        Some(r)
    }
    /// Remet une demande qui attend quelque chose (travail en cours, capture).
    pub fn back(&mut self, r: Request) { self.hold.push(r); }
    pub fn note(&mut self, s: String) { self.last = Some((s, Instant::now())); }
    pub fn live(&mut self, ctx: &Context) {
        if !self.hold.is_empty() { self.queue.append(&mut self.hold); ctx.request_repaint_after(Duration::from_millis(60)); }
        if self.last.as_ref().is_some_and(|l| l.1.elapsed().as_secs() < 5) { ctx.request_repaint_after(Duration::from_millis(500)); }
    }
    pub fn connected(&self) -> Option<String> { self.clients.lock().unwrap().last().map(|c| c.1.clone()) }
    pub fn badge(&mut self, ui: &mut Ui, toast: &mut Option<(String, Instant, bool)>) {
        let who = self.connected();
        let n = self.clients.lock().unwrap().len();
        if n > self.seen { *toast = Some((format!("{} connecté", who.clone().unwrap_or_default()), Instant::now(), false)); }
        self.seen = n;
        let busy = self.last.as_ref().filter(|l| who.is_some() && l.1.elapsed().as_secs() < 5).map(|l| l.0.clone());
        let t = match (&who, busy) { (Some(_), Some(b)) => { let s: String = b.chars().take(34).collect(); format!("Claude : {s}") } (Some(w), None) => format!("{w} connecté"), _ => "Claude non connecté".into() };
        let r = itb(ui, if who.is_some() { ic::PLUG } else { ic::UNPLUG }, &t, false);
        if who.is_some() { ui.painter().circle_filled(r.rect.right_top() + vec2(-3.0, 3.0), 4.0, Color32::from_rgb(90, 210, 120)); }
        Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).width(380.0).show(|ui| {
            ui.set_max_width(380.0);
            ui.label(semi(if who.is_some() { "Claude pilote cet éditeur" } else { "Brancher Claude" }, 13.0));
            ui.label(dim("Claude voit la timeline en texte court et envoie ses modifications par lots : peu de jetons, tout est annulable avec Ctrl+Z."));
            ui.add_space(4.0);
            let mut c = command();
            ui.add(TextEdit::multiline(&mut c).desired_rows(2).desired_width(360.0).font(FontId::monospace(11.0)));
            ui.horizontal(|ui| {
                if ui.button("Copier la commande").clicked() { ui.ctx().copy_text(command()); *toast = Some(("Commande copiée".into(), Instant::now(), false)); }
                if who.is_none() && ui.button("Ajouter à Claude Code").on_hover_text("Lance cette commande pour toi").clicked() {
                    let exe = std::env::current_exe().unwrap_or_default();
                    let o = crate::plat::claude().args(["mcp", "add", "--scope", "user", "bouture", "--"]).arg(exe).arg("mcp").output();
                    let ok = o.as_ref().is_ok_and(|o| o.status.success());
                    let e = o.map(|o| String::from_utf8_lossy(&o.stderr).chars().take(140).collect::<String>()).unwrap_or_else(|e| e.to_string());
                    *toast = Some((if ok { "Ajouté. Ouvre une nouvelle session Claude Code.".into() } else { format!("Échec : {e}") }, Instant::now(), !ok));
                }
            });
        });
    }
    pub fn bye(&self) { if std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).is_some_and(|v| v["pid"] == std::process::id()) { let _ = std::fs::remove_file(&self.file); } }
}
fn serve(s: TcpStream, n: u64, token: &str, tx: Sender<Request>, cl: &Clients, ctx: &Context) -> std::io::Result<()> {
    let _ = s.set_nodelay(true);
    let mut w = s.try_clone()?;
    let (otx, orx) = channel::<Value>();
    std::thread::spawn(move || { for v in orx { if writeln!(w, "{v}").is_err() { break; } } });
    let mut ok = false;
    for l in BufReader::new(s).lines() {
        let Ok(v) = serde_json::from_str::<Value>(&l?) else { continue };
        if !ok { if v["token"] != token { return Ok(()); } ok = true; }
        if let Some(h) = v["hello"].as_str() { let mut c = cl.lock().unwrap(); c.retain(|c| c.0 != n); c.push((n, h.into())); ctx.request_repaint(); continue; }
        let r = Request { tool: v["tool"].as_str().unwrap_or("").into(), args: v["args"].clone(), reply: Reply(otx.clone(), v["id"].clone()), since: Instant::now(), step: 0 };
        if crate::plat::DIALOG.load(std::sync::atomic::Ordering::Relaxed) { r.reply.send("une fenêtre de fichiers est ouverte à l'écran : l'utilisateur doit la fermer d'abord".into()); continue; }
        if tx.send(r).is_err() { break; }
        ctx.request_repaint();
    }
    Ok(())
}

// ---------------- pont MCP ----------------
struct Conn { w: TcpStream, r: BufReader<TcpStream> }
fn connect(name: &str) -> Option<Conn> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(info_file()).ok()?).ok()?;
    let a = std::net::SocketAddr::from(([127, 0, 0, 1], v["port"].as_u64()? as u16));
    let mut s = TcpStream::connect_timeout(&a, Duration::from_millis(400)).ok()?;
    writeln!(s, "{}", json!({"token": v["token"], "hello": name})).ok()?;
    Some(Conn { r: BufReader::new(s.try_clone().ok()?), w: s })
}
fn tools() -> Value {
    json!([
        {"name": "etat", "description": "Timeline en texte compact : ids, temps, réglages non par défaut. À lire une fois, puis `faire` renvoie ce qui change.", "inputSchema": {"type": "object", "properties": {"clip": {"type": "integer", "description": "détail d'un seul clip"}}}},
        {"name": "faire", "description": "Exécute des commandes, une par ligne (annulables d'un seul Ctrl+Z). Ex :\nmedia C:/v/a.mp4\nadd m1 at=0 in=2 out=8\ntext \"Bonjour\" at=0 dur=3 style=titre y=-0.6 in=fade\nset 4 scale=1.2 temp=0.1 speed=1.5\ntrans fade all dur=0.5\nexport path=C:/v/fin.mp4 res=1080\nListe complète : aide.", "inputSchema": {"type": "object", "properties": {"c": {"type": "string"}}, "required": ["c"]}},
        {"name": "voir", "description": "Petite image du rendu à t secondes (défaut : tête de lecture). l = largeur, défaut 360. ecran=true : toute la fenêtre.", "inputSchema": {"type": "object", "properties": {"t": {"type": "number"}, "l": {"type": "integer"}, "ecran": {"type": "boolean"}}}},
        {"name": "aide", "description": "Aide courte. sujet : commandes, reglages, effets, transitions, filtres, animations, textes, voix, actions.", "inputSchema": {"type": "object", "properties": {"sujet": {"type": "string"}, "cherche": {"type": "string"}}}}
    ])
}
pub fn bridge() {
    let conn: Arc<Mutex<Option<Conn>>> = Default::default();
    let name = Arc::new(Mutex::new(String::from("Claude")));
    let out = std::io::stdout();
    let mut n = 0u64;
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { break };
        let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
        let id = m["id"].clone();
        let r = match m["method"].as_str().unwrap_or("") {
            "initialize" => {
                let c = m["params"]["clientInfo"]["name"].as_str().unwrap_or("Claude");
                *name.lock().unwrap() = if c.to_lowercase().contains("claude") { "Claude".into() } else { c.into() };
                // se relie dès que l'éditeur est ouvert, sans attendre un premier appel
                let (cn, nm) = (conn.clone(), name.clone());
                std::thread::spawn(move || loop {
                    { let mut c = cn.lock().unwrap(); let dead = c.as_ref().is_some_and(|c| { let _ = c.w.set_nonblocking(true); let d = matches!(c.w.peek(&mut [0u8]), Ok(0)) || matches!(c.w.peek(&mut [0u8]), Err(ref e) if e.kind() != std::io::ErrorKind::WouldBlock); let _ = c.w.set_nonblocking(false); d }); if dead { *c = None; } if c.is_none() { *c = connect(&nm.lock().unwrap()); } }
                    std::thread::sleep(Duration::from_secs(2));
                });
                json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "bouture", "version": env!("CARGO_PKG_VERSION")}, "instructions": "Éditeur vidéo Bouture. Lis `etat` une fois, regroupe tes modifications dans un seul `faire`, vérifie avec `voir`. Temps en secondes, x/y de -1 à 1 (y vers le haut)."})
            }
            "tools/list" => json!({"tools": tools()}),
            "ping" => json!({}),
            "tools/call" => {
                n += 1;
                match call(&conn, &name.lock().unwrap().clone(), n, &m["params"]["name"], &m["params"]["arguments"]) {
                    Ok(v) => { let mut c = vec![json!({"type": "text", "text": v["text"]})]; if v["image"].is_string() { c.push(json!({"type": "image", "data": v["image"], "mimeType": v["mime"]})); } json!({"content": c}) }
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                }
            }
            _ => { if !id.is_null() { let _ = writeln!(out.lock(), "{}", json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "inconnu"}})); let _ = out.lock().flush(); } continue; }
        };
        if !id.is_null() { let mut o = out.lock(); let _ = writeln!(o, "{}", json!({"jsonrpc": "2.0", "id": id, "result": r})); let _ = o.flush(); }
    }
}
fn call(conn: &Mutex<Option<Conn>>, who: &str, n: u64, tool: &Value, args: &Value) -> Result<Value, String> {
    let mut g = conn.lock().unwrap();
    if g.is_none() { *g = connect(who); }
    if g.is_none() {
        // Relais « lance » : l'appli n'est plus l'enfant de la session de Claude, elle lui survit.
        crate::plat::detached("lance").map_err(|e| format!("Bouture ne s'ouvre pas : {e}"))?;
        for _ in 0..60 { std::thread::sleep(Duration::from_millis(250)); *g = connect(who); if g.is_some() { break; } }
    }
    let q = json!({"id": n, "tool": tool, "args": args}).to_string();
    let c = g.as_mut().ok_or("Bouture n'est pas ouvert")?;
    if writeln!(c.w, "{q}").is_err() { *g = connect(who); let c = g.as_mut().ok_or("Bouture a été fermé")?; writeln!(c.w, "{q}").map_err(|e| e.to_string())?; }
    let c = g.as_mut().unwrap();
    loop {
        let mut l = String::new();
        if c.r.read_line(&mut l).map_err(|e| e.to_string())? == 0 { *g = None; return Err("Bouture a été fermé".into()); }
        let v: Value = serde_json::from_str(&l).map_err(|e| e.to_string())?;
        if v["id"] == n { return Ok(v); }
    }
}
