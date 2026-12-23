#!/usr/bin/env bash
# Android uygulamasını derler: gui/android/app/build/outputs/apk/release/app-release.apk
#   ANDROID_HOME=<SDK> JAVA_HOME=<JDK 17> gui/android/derle.sh [arm64] [x86_64]     (varsayılan: arm64)
# Yayın imzası için GOS_ANAHTAR_DOSYA ve GOS_ANAHTAR_PAROLA; verilmezse deneme anahtarıyla imzalanır.
# CARGO_EK: cargo'ya ek seçenekler (ör. --offline). Tauri'nin kendi aracı (tauri-cli) gerekmez.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
burasi=$(pwd -W 2>/dev/null || pwd)
kok=$(cd ../.. && pwd)
source ./ortam.sh

hedefler=("${@:-arm64}")
uretilen=app/src/main/java/com/mokoko/app/uretilen
mkdir -p "$uretilen" app/src/main/jniLibs
# wry ve tauri kendi Kotlin dosyalarını buraya yazar.
export WRY_ANDROID_PACKAGE=com.mokoko.app WRY_ANDROID_LIBRARY=gos WRY_ANDROID_KOTLIN_FILES_OUT_DIR="$burasi/$uretilen"
export TAURI_ANDROID_PROJECT_PATH="$burasi" TAURI_ANDROID_PACKAGE_UNESCAPED=com.mokoko.app

# Tauri'nin Android kitaplığının kaynağı: Cargo'nun indirdiği sürümden
tauri=$(cd "$kok" && cargo metadata --format-version 1 ${CARGO_EK:-} --filter-platform aarch64-linux-android | tr ',' '\n' | sed -n 's/.*"manifest_path":"\([^"]*[\\/]tauri-[0-9][^"\\/]*\)[\\/]*Cargo.toml".*/\1/p' | sed 's/\\\\/\//g' | head -1)
[ -d "$tauri/mobile/android" ] || { echo "Tauri'nin kaynağı bulunamadı: $tauri" >&2; exit 1; }
rm -rf ./tauri-android
cp -r "$tauri/mobile/android" ./tauri-android
rm -rf ./tauri-android/src/test ./tauri-android/src/androidTest

# Kitaplıktaki 50 bin adres düzeltmesi sıkıştırılır (Android 9+): 1,2 MB küçülür
baglama=(-Clink-arg=-Wl,--pack-dyn-relocs=android+relr,--use-android-relr-tags)

for h in "${hedefler[@]}"; do
  case "$h" in
    arm64) ucluk=aarch64-linux-android abi=arm64-v8a ;;
    x86_64) ucluk=x86_64-linux-android abi=x86_64 ;;
    *) echo "Bilinmeyen hedef: $h (arm64, x86_64)" >&2; exit 1 ;;
  esac
  (cd "$kok" && cargo rustc ${CARGO_EK:-} --config "$burasi/boyut.toml" --release -p mokoko-gui --lib --crate-type cdylib --target "$ucluk" -- "${baglama[@]}")
  mkdir -p "app/src/main/jniLibs/$abi"
  "$arac/llvm-strip$ek" -o "app/src/main/jniLibs/$abi/libgos.so" "${CARGO_TARGET_DIR:-$kok/target}/$ucluk/release/libmokoko_gui.so"
done
# İstenmeyen işlemci türünün eski kitaplığı APK'ya girmesin
[[ " ${hedefler[*]} " == *" arm64 "* ]] || rm -f app/src/main/jniLibs/arm64-v8a/libgos.so
[[ " ${hedefler[*]} " == *" x86_64 "* ]] || rm -f app/src/main/jniLibs/x86_64/libgos.so
# Gradle eski APK'nın üstüne yazarken arada boşluk bırakabilir (APK iki katına çıkar): baştan paketlensin
rm -f app/build/outputs/apk/release/app-release.apk
bash ./gradlew --console=plain ${GRADLE_EK:-} :app:assembleRelease
ls -l app/build/outputs/apk/release/*.apk
