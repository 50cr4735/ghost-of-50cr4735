//! Gürültü modelini (DeepFilterNet3-LL, 36 MB) derlerken yarı hassasiyete indirip paketler (bkz. `src/yarim.rs`).
//! Modelin aslı `deep_filter` kaynağıyla birlikte gelir; yeri `cargo metadata` ile bulunur.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "src/yarim.rs"]
mod yarim;

const MODEL: &str = "DeepFilterNet3_ll_onnx.tar.gz";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/yarim.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let model = bul();
    println!("cargo:rerun-if-changed={}", model.display());

    let f = std::fs::File::open(&model).unwrap_or_else(|e| panic!("{}: {e}", model.display()));
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let mut paket = Vec::new();
    let (mut tam, mut yarim_bayt) = (0, 0);
    for e in tar.entries().expect("model arşivi") {
        let mut e = e.expect("model arşivi");
        let ad = e.path().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        let mut v = Vec::new();
        e.read_to_end(&mut v).expect("model arşivi");
        tam += v.len();
        yarim_bayt += yarim::ekle(&mut paket, &ad, &v);
    }
    // Biçim değişip ağırlıklar bulunamazsa sessizce büyük kalmasın.
    assert!(yarim_bayt * 10 > tam * 9, "model ağırlıkları bulunamadı ({yarim_bayt}/{tam})");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("dfn3ll.bin");
    let mut z = flate2::write::DeflateEncoder::new(std::fs::File::create(out).unwrap(), flate2::Compression::new(6));
    z.write_all(&paket).unwrap();
    z.finish().unwrap();
}

fn bul() -> PathBuf {
    let calistir = |ek: &str| {
        Command::new(std::env::var("CARGO").unwrap_or("cargo".into()))
            .args(["metadata", "--format-version", "1", "--locked", ek, "--filter-platform"])
            .arg(std::env::var("TARGET").unwrap()) // öbür platformların paketleri indirilmiş olmayabilir
            .arg("--manifest-path")
            .arg(Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml"))
            .output()
            .expect("cargo metadata")
    };
    // Temiz bir bilgisayarda `cargo build` yalnızca kendine gerekeni indirir; `metadata` fazladan paket (ör. test
    // bağımlılığı) isterse ağı kullanmasına izin ver.
    let mut r = calistir("--offline");
    if !r.status.success() {
        r = calistir("--quiet");
    }
    assert!(r.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&r.stderr));
    let j: serde_json::Value = serde_json::from_slice(&r.stdout).expect("cargo metadata");
    let toml = j["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "deep_filter"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("deep_filter bulunamadı");
    Path::new(toml).parent().unwrap().parent().unwrap().join("models").join(MODEL)
}
