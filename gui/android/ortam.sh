# Android derlemesinin ortamı (`source` edilir). Windows'ta Git Bash, Linux'ta bash ile çalışır.
# Gerekenler: ANDROID_HOME (SDK; içinde ndk/$NDK_SURUM), JAVA_HOME (17), Rust hedefleri.
NDK_SURUM=28.2.13676358
API=28 # Android 9

: "${ANDROID_HOME:?ANDROID_HOME verilmedi (Android SDK klasörü)}"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$NDK_SURUM"
case "$(uname -s)" in
  Linux) ev=linux-x86_64 ek= ;;
  *) ev=windows-x86_64 ek=.exe ;;
esac
arac="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$ev/bin"
[ -x "$arac/clang$ek" ] || { echo "NDK bulunamadı: $arac" >&2; exit 1; }
for h in aarch64-linux-android x86_64-linux-android; do
  alt=${h//-/_}
  ust=$(echo "$alt" | tr a-z A-Z)
  export "CC_$alt=$arac/clang$ek" "CXX_$alt=$arac/clang++$ek" "AR_$alt=$arac/llvm-ar$ek"
  export "CFLAGS_$alt=--target=$h$API" "CXXFLAGS_$alt=--target=$h$API"
  export "CARGO_TARGET_${ust}_LINKER=$arac/clang$ek" "CARGO_TARGET_${ust}_AR=$arac/llvm-ar$ek"
  # 16 KB bellek sayfalı telefonlar (Android 15+) kitaplığın 16 KB'a hizalanmasını ister.
  export "CARGO_TARGET_${ust}_RUSTFLAGS=-Clink-arg=--target=$h$API -Clink-arg=-Wl,-z,max-page-size=16384"
done
