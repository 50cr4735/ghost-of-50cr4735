//! Mokoko — komut satırı sürümü (mokoko-cli). (Grafik arayüz için `gui/` klasörüne bakın.)

use clap::Parser;
use mokoko::engine::{self, Config, Engine, Event, Keepalive, PeerState, Security, Session, MAX_PEOPLE};
use mokoko::room::{JoinParams, Room};
use mokoko::voice::{Preset, VoiceSettings};
use mokoko::{audio, stun};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(name = "mokoko-cli", version, about = "Ghost of 50cr4735 — basit, kaliteli, şifreli P2P sesli görüşme (8 kişiye kadar oda)")]
struct Args {
    /// Oda adı: aynı oda adını ve parolayı giren herkes (en fazla 8 kişi) aynı görüşmeye katılır.
    /// Parola --sifre ile verilir.
    #[arg(short = 'o', long)]
    oda: Option<String>,

    /// Odada diğerlerine görünen adın
    #[arg(short = 'a', long)]
    ad: Option<String>,

    /// Dinlenecek yerel UDP portu (verilmezse 5000, doluysa rastgele)
    #[arg(short, long)]
    port: Option<u16>,

    /// Karşı tarafın adresi / bağlantı kodu (ör. 203.0.113.5:5000).
    /// Verilmezse program dış adresinizi bulur, kodunuzu gösterir ve arkadaşınızın kodunu sorar.
    #[arg(short = 'k', long)]
    hedef: Option<String>,

    /// Ortak parola: verilirse tüm ses ChaCha20-Poly1305 ile uçtan uca şifrelenir
    #[arg(short = 's', long)]
    sifre: Option<String>,

    /// Opus bit hızı (kbps). 24 = iyi, 32-48 = çok iyi, 64 = stüdyo benzeri
    #[arg(short, long, default_value_t = 40, value_parser = clap::value_parser!(i32).range(6..=256))]
    bitrate: i32,

    /// Başlangıç jitter tamponu (ms). Ağ durumuna göre otomatik ayarlanır.
    #[arg(short, long, default_value_t = 60)]
    gecikme: u32,

    /// Gürültü bastırmayı kapat
    #[arg(long)]
    gurultu_kapali: bool,

    /// Otomatik mikrofon kazancını (AGC) kapat
    #[arg(long)]
    agc_kapali: bool,

    /// Yankı engellemeyi (hoparlörle konuşma) kapat
    #[arg(long)]
    yanki_kapali: bool,

    /// Hoparlör ses düzeyi (%). Görüşme sırasında + / - ile de değiştirilebilir
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(0..=800))]
    ses: u32,

    /// Mikrofon cihazı (adının bir parçası)
    #[arg(long)]
    giris: Option<String>,

    /// Hoparlör cihazı (adının bir parçası)
    #[arg(long)]
    cikis: Option<String>,

    /// Ses cihazlarını listele ve çık
    #[arg(long)]
    cihazlar: bool,

    /// Yankı testi: kendi sesinizi ağ yığınının tamamından geçirip geri dinleyin
    #[arg(long)]
    test: bool,

    /// Ses efekti: orijinal, kadin, erkek, sincap, dev, iblis, cyborg, robot,
    /// uzayli, hayalet, telsiz, magara, retro, ozel. Görüşmede "e" + Enter ile sıradakine geçilir.
    #[arg(short = 'e', long, default_value = "orijinal", value_parser = parse_preset)]
    efekt: Preset,

    /// "ozel" efektinde perde kaydırma, yarım ton (-12..12; 12 = bir oktav ince)
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    perde: f32,

    /// "ozel" efektinde tını (formant) kaydırma, yarım ton (-8..8)
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    tini: f32,

    /// (Test için) yapay paket kaybı yüzdesi
    #[arg(long, default_value_t = 0)]
    kayip: u8,
}

fn parse_preset(s: &str) -> Result<Preset, String> {
    Preset::from_id(s).ok_or_else(|| {
        let ids: Vec<&str> = Preset::ALL.iter().map(|p| p.id()).collect();
        format!("bilinmeyen efekt '{s}'. Seçenekler: {}", ids.join(", "))
    })
}

fn main() {
    let args = Args::parse();
    if args.cihazlar {
        audio::list_devices();
        return;
    }
    // Hedef verilmediyse (ör. .exe'ye çift tıklandıysa) etkileşimli mod: pencere hemen kapanmasın.
    let interactive = args.hedef.is_none() && args.oda.is_none() && !args.test;
    let result = run(args);
    if let Err(e) = &result {
        eprintln!("\nHATA: {e}");
    }
    if interactive {
        println!("\nKapatmak için Enter'a basın.");
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
    }
    if result.is_err() {
        std::process::exit(1);
    }
}

/// Bir satır sorar. stdin kapalıysa None döner.
fn ask(msg: &str) -> Option<String> {
    use std::io::Write;
    print!("{msg}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    match std::io::stdin().read_line(&mut s) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(s.trim().to_string()),
    }
}

/// Windows'ta bağlantı kodunu panoya kopyalar.
fn copy_to_clipboard(text: &str) -> bool {
    #[cfg(windows)]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        if let Ok(mut child) = Command::new("clip").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().map(|s| s.success()).unwrap_or(false);
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        false
    }
}

/// Etkileşimli oda kurulumu: oda adı, parola ve ad sorulur. Oda adı boşsa None (bire bir görüşme).
fn ask_room(args: &mut Args) -> bool {
    println!("══════════════════════════════════════════════════════");
    println!("  Ghost of 50cr4735 — P2P sesli görüşme (en fazla {MAX_PEOPLE} kişilik oda)");
    println!("══════════════════════════════════════════════════════");
    println!("Aynı oda adını ve parolayı yazan herkes aynı görüşmeye katılır.");
    println!();
    let Some(oda) = ask("Oda adı (boş bırak = eski usul, bağlantı koduyla bire bir): ") else { return false };
    if oda.is_empty() {
        return false;
    }
    args.oda = Some(oda);
    if args.sifre.is_none() {
        let p = ask("Oda parolası (odadakilerle AYNI olmalı): ").unwrap_or_default();
        args.sifre = Some(p);
    }
    if args.ad.is_none() {
        let a = ask("Adın (diğerleri böyle görecek): ").unwrap_or_default();
        args.ad = Some(a);
    }
    println!();
    true
}

/// Etkileşimli kurulum: dış adresi bul, kodu göster, arkadaşın kodunu ve parolayı sor.
fn interactive_setup(socket: &UdpSocket, args: &Args) -> (Option<SocketAddr>, Option<String>) {
    println!("İnternet adresin bulunuyor...");

    let disc = stun::discover(socket);
    let my_code = match &disc {
        Some(d) => {
            let code = d.public.to_string();
            let inner = format!("  SENİN BAĞLANTI KODUN:  {code}  ");
            let w = inner.chars().count();
            println!();
            println!("  ┌{}┐", "─".repeat(w));
            println!("  │{inner}│");
            println!("  └{}┘", "─".repeat(w));
            if copy_to_clipboard(&code) {
                println!("  (Panoya kopyalandı — arkadaşına yapıştırıp gönder.)");
            } else {
                println!("  Bu kodu arkadaşına gönder (WhatsApp, SMS vb.).");
            }
            match d.nat {
                stun::NatKind::Friendly => {
                    println!("  Ağ durumu: ✅ Uygun — doğrudan bağlantı büyük ihtimalle kurulur.")
                }
                stun::NatKind::Symmetric => {
                    println!("  Ağ durumu: ⚠ Modemin/operatörün her bağlantıya farklı port veriyor");
                    println!("  (simetrik NAT). Arkadaşının ağı uygunsa yine çalışabilir; olmazsa");
                    println!("  modemde UDP {} yönlendirmesi gerekir.", socket.local_addr().map(|a| a.port()).unwrap_or(0));
                }
                stun::NatKind::Unknown => println!("  Ağ durumu: belirlenemedi (tek sunucu yanıt verdi)."),
            }
            Some(code)
        }
        None => {
            println!("⚠ İnternet adresin bulunamadı (UDP engelli ya da internet yok).");
            println!("  Aynı ağdaysanız yerel IP'nizle (ipconfig) bağlanabilirsiniz.");
            None
        }
    };

    // Kullanıcı kodu girerken modemdeki eşleme kapanmasın.
    let _keepalive = disc.as_ref().and_then(|d| Keepalive::start(socket, d.keepalive_server));

    println!();
    let peer = loop {
        let Some(input) = ask("Arkadaşının bağlantı kodunu yapıştır (boş bırak = gelen bağlantıyı bekle): ")
        else {
            break None;
        };
        if input.is_empty() {
            break None;
        }
        let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
        if Some(&cleaned) == my_code.as_ref() {
            println!("  Bu senin kendi kodun; arkadaşınınkini gir.");
            continue;
        }
        match engine::parse_code(&cleaned) {
            Some(a) => break Some(a),
            None => println!("  Kod anlaşılamadı. Şuna benzemeli: 85.102.33.4:51234"),
        }
    };

    let password = match &args.sifre {
        Some(p) => Some(p.clone()),
        None => {
            let p = ask("Ortak parola (arkadaşınla AYNI olmalı; boş = şifresiz): ").unwrap_or_default();
            if p.is_empty() { None } else { Some(p) }
        }
    };
    println!();
    (peer, password)
}

fn run(mut args: Args) -> Result<(), String> {
    let mut peer: Option<SocketAddr> = match &args.hedef {
        Some(h) => Some(
            h.to_socket_addrs()
                .map_err(|e| format!("Hedef adres çözülemedi '{h}': {e}"))?
                .next()
                .ok_or("Hedef adres çözülemedi")?,
        ),
        None => None,
    };
    let socket = engine::bind_socket(args.port, matches!(peer, Some(SocketAddr::V6(_))))?;
    let local_port = socket.local_addr().map(|a| a.port()).unwrap_or(0);

    if args.test {
        peer = Some(SocketAddr::from(([127, 0, 0, 1], local_port)));
    } else if peer.is_none() && (args.oda.is_some() || ask_room(&mut args)) {
        // oda modu
    } else if peer.is_none() {
        let (p, pw) = interactive_setup(&socket, &args);
        peer = p;
        args.sifre = pw;
    }

    let cfg = Config {
        bitrate_kbps: args.bitrate,
        jitter_ms: args.gecikme,
        denoise: !args.gurultu_kapali,
        agc: !args.agc_kapali,
        aec: !args.yanki_kapali,
        volume: args.ses as f32 / 100.0,
        input_device: args.giris.clone(),
        output_device: args.cikis.clone(),
        loss_pct: args.kayip,
        echo_test: args.test,
        voice: VoiceSettings { preset: args.efekt, pitch_st: args.perde, formant_st: args.tini },
        virtual_io: None,
        ..Default::default()
    };
    if args.sifre.is_some() || args.oda.is_some() {
        println!("Anahtar türetiliyor...");
    }
    let events: engine::EventSink = Arc::new(|e| match e {
        Event::PeerJoined { name, addr, .. } => match addr {
            Some(a) => println!("✅ {name} bağlandı ({a})"),
            None => println!("✅ {name} bağlandı (başka bir üye üzerinden)"),
        },
        Event::PeerLeft { name, .. } => println!("👋 {name} ayrıldı"),
        Event::Warning(w) => eprintln!("⚠ {w}"),
    });
    let name = args.ad.clone().unwrap_or_default();
    let (room, eng) = match &args.oda {
        Some(oda) if !args.test => {
            println!("İnternet adresin bulunuyor...");
            let disc = stun::discover(&socket);
            if disc.is_none() {
                println!("⚠ İnternet adresin bulunamadı; yalnızca aynı ağdakilerle bağlanabilirsin.");
            }
            println!("Odaya katılınıyor: \"{oda}\" ...");
            let room = Room::join(
                socket,
                JoinParams {
                    room: oda,
                    password: args.sifre.as_deref().unwrap_or(""),
                    name: &name,
                    public: disc.as_ref().map(|d| d.public),
                    keepalive_server: disc.as_ref().map(|d| d.keepalive_server),
                    keys: None,
                    yonet: None,
                },
                cfg,
                events,
            )?;
            let eng = room.engine().clone();
            (Some(room), eng)
        }
        _ => {
            let security = match args.sifre.as_deref() {
                Some(p) if !p.is_empty() => Security::Password(p.to_string()),
                _ => Security::Plain,
            };
            let session = Session { name: name.clone(), security, targets: peer.into_iter().collect() };
            (None, Arc::new(Engine::start(socket, session, cfg, events)?))
        }
    };
    let d = &eng.devices;

    println!("──────────────────────────────────────────────");
    println!(" Ghost of 50cr4735 — P2P sesli görüşme");
    println!(" Mikrofon : {} ({} Hz)", d.input_name, d.input_rate);
    println!(" Hoparlör : {} ({} Hz)", d.output_name, d.output_rate);
    println!(" Yerel    : UDP {local_port}");
    match (&room, peer) {
        (Some(r), _) => println!(" Oda      : {} (en fazla {MAX_PEOPLE} kişi)", r.name),
        (None, Some(p)) if args.test => println!(" Mod      : YANKI TESTİ ({p})"),
        (None, Some(p)) => println!(" Hedef    : {p}"),
        (None, None) => println!(" Hedef    : bekleniyor (karşı taraf bağlandığında otomatik)"),
    }
    println!(
        " Kodek    : Opus {} kbps, 20 ms, paket yedekli | Gürültü bastırma: {}",
        args.bitrate,
        if args.gurultu_kapali { "kapalı" } else { "açık" }
    );
    println!(" Şifreleme: {}", if eng.encrypted() { "ChaCha20-Poly1305 (açık)" } else { "YOK (--sifre ile açın)" });
    println!(" Ses      : {} {}", args.efekt.icon(), args.efekt.name());
    println!("──────────────────────────────────────────────");
    println!(" [Enter] mikrofonu sustur/aç   [+/-] ses düzeyi   [e] ses efekti   [q] çıkış");
    println!();

    // 5 saniyede bir durum satırı
    let done = Arc::new(AtomicBool::new(false));
    let printer = {
        let (eng, done) = (eng.clone(), done.clone());
        let in_room = room.is_some();
        thread::spawn(move || status_printer(&eng, &done, in_room))
    };

    let stdin = std::io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        if stdin.read_line(&mut line).unwrap_or(0) == 0 {
            // stdin kapalı (ör. arka planda çalışıyor): sadece bekle.
            thread::sleep(Duration::from_secs(3600));
            continue;
        }
        match line.trim() {
            "q" | "Q" | "çık" | "exit" => break,
            "e" | "E" => {
                // Sıradaki efekt ("Özel" atlanır; komut satırında --perde/--tini ile seçilir).
                let cur = eng.voice();
                let all: Vec<Preset> = Preset::ALL.iter().copied().filter(|p| *p != Preset::Ozel).collect();
                let i = all.iter().position(|p| *p == cur.preset).map_or(0, |i| (i + 1) % all.len());
                eng.set_voice(VoiceSettings { preset: all[i], ..cur });
                println!("{} Ses efekti: {}", all[i].icon(), all[i].name());
            }
            t if t.len() > 1 && Preset::from_id(t).is_some() => {
                let p = Preset::from_id(t).unwrap();
                eng.set_voice(VoiceSettings { preset: p, ..eng.voice() });
                println!("{} Ses efekti: {}", p.icon(), p.name());
            }
            t if !t.is_empty() && t.chars().all(|c| c == '+' || c == '-') => {
                // Her + %25 artırır (~2 dB), her - %20 azaltır.
                let mut v = eng.volume();
                for c in t.chars() {
                    v = if c == '+' { v * 1.25 } else { v / 1.25 };
                }
                eng.set_volume(v.clamp(0.05, 8.0));
                println!("🔊 Hoparlör ses düzeyi: %{:.0}", eng.volume() * 100.0);
            }
            _ => {
                let m = !eng.muted();
                eng.set_muted(m);
                println!("{}", if m { "🔇 Mikrofon SUSTURULDU" } else { "🎤 Mikrofon AÇIK" });
            }
        }
    }
    done.store(true, Ordering::Relaxed);
    let _ = printer.join();
    match &room {
        Some(r) => r.leave(),
        None => eng.stop(),
    }
    println!("{}", if room.is_some() { "Odadan çıkıldı." } else { "Görüşme sonlandı." });
    Ok(())
}

fn status_printer(eng: &Engine, done: &AtomicBool, in_room: bool) {
    let mut tick = 0u32;
    loop {
        for _ in 0..50 {
            if done.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        tick += 1;
        let st = eng.stats();
        if in_room {
            let names: Vec<String> = st
                .peers
                .iter()
                .map(|p| {
                    let s = match p.state {
                        PeerState::Connecting => "bağlanıyor…".to_string(),
                        PeerState::Direct => format!("{} ms", p.rtt_ms),
                        PeerState::Relayed => format!("{} ms, {} üzerinden", p.rtt_ms, p.via.as_deref().unwrap_or("?")),
                        PeerState::Lost => "bağlantı koptu".to_string(),
                    };
                    format!("{} ({s})", p.name)
                })
                .collect();
            if names.is_empty() {
                println!("👥 1/{MAX_PEOPLE} — odada yalnızsın; aynı oda adı ve parolayla katılmalarını bekle");
            } else {
                println!("👥 {}/{MAX_PEOPLE} — {}", names.len() + 1, names.join(", "));
            }
            if !st.connected {
                continue;
            }
        } else if !st.connected {
            match st.peer {
                Some(p) => println!("… {p} adresinden yanıt bekleniyor"),
                None => println!("… gelen bağlantı bekleniyor"),
            }
            if st.never_connected && tick == 6 {
                println!("  İpuçları: • Arkadaşın da SENİN kodunu girdi mi? İkiniz de birbirinin kodunu girmeli.");
                println!("            • Kodlar her açılışta değişebilir; programı yeniden açtıysanız kodları yeniden paylaşın.");
                println!("            • Windows Güvenlik Duvarı sorduysa 'İzin ver' deyin.");
                println!("            • Hâlâ olmuyorsa ikinizden birinin ağı doğrudan bağlantıya izin vermiyor olabilir (simetrik NAT/CGNAT).");
            }
            continue;
        }
        println!(
            "📶 RTT {} ms | kayıp %{:.1} (yedekten kurtarılan {}, tahmin edilen {}) | geç {} | tampon {} ms (hedef {} ms) | boşalma {}{}",
            st.rtt_ms, st.loss_pct, st.recovered, st.concealed, st.late, st.buffer_ms, st.target_ms, st.underruns,
            if st.muted { " | 🔇" } else { "" }
        );
        let mic_txt = match st.mic_level_db {
            None => "henüz konuşma yok".to_string(),
            Some(m) => {
                let hint = if m < -45.0 { " (çok kısık! Windows mikrofon seviyesini artırın)" } else { "" };
                format!("{m:.0} dB{hint}")
            }
        };
        println!(
            "   🎤 mikrofonun {mic_txt} | otomatik kazanç +{:.0} dB | 🔊 hoparlör %{:.0}",
            st.agc_gain_db,
            st.volume * 100.0
        );
    }
}
