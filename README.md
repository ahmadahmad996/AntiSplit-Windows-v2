# AntiSplit for Windows (Rust)

نسخة ويندوز من تطبيق AntiSplit M مكتوبة بلغة Rust. تدمج ملفات APK المقسّمة
(APKS / XAPK / APKM / مجلد ملفات APK) في ملف APK واحد قابل للتثبيت.

A Windows rewrite of the Android app AntiSplit M in Rust. Merges split APKs into one installable APK.

## الأدوات / Tools

| Tab | What it does |
| --- | --- |
| **Merge** | Open .apks / .xapk / .apkm, a folder of APKs or several APK files (or drag & drop). Pick splits, or let it pick for a device profile (ABI, density, languages). Merges resource tables, removes split info from the manifest, aligns and signs. |
| **Sign APK** | Re-sign any APK with v1 + v2 signatures using the built-in key or your own `.pk8` + `.pem`. |
| **APK info** | Package, version, SDK levels, label, permissions and split list. |
| **Install (ADB)** | Find devices, read a phone's profile (ABI/density/language) for automatic split selection, install the merged APK or install the splits directly (`install-multiple`). Can download Google platform-tools if adb is missing. |
| **Edit APK** | Open any APK, browse its files, edit AndroidManifest.xml and binary XML as readable text, edit text files, extract / replace / delete / add files, then save (re-zipped, aligned and signed). |
| **Protection** | Detects Pairip, packers and protectors (Jiagu, Legu, Bangcle, Ijiami, DexGuard, AppSealing…), encrypted DEX / IL2CPP metadata, obfuscation, frameworks and the v1/v2/v3 signature schemes. |
| **Settings** | Dark / light theme, interface language (10 languages, Arabic and Persian right-to-left), device profile and compression level. |

Version 2.0: entries with a wrong CRC ("invalid checksum") are read anyway and repaired on save;
the app icon is shown after opening a file; Windows 10 or newer is required (older Windows shows a message).

## Command line

```
AntiSplit.exe merge app.apks -o app.apk
AntiSplit.exe merge app.xapk --device arm64_v8a,xxhdpi,en+ar
AntiSplit.exe merge base.apk split_config.arm64_v8a.apk split_config.xxhdpi.apk
AntiSplit.exe sign app.apk -o app_signed.apk [--key my.pk8 --cert my.x509.pem]
AntiSplit.exe info app.apkm
AntiSplit.exe batch C:\Downloads\splits
```

## Build

On Windows: install Rust from https://rustup.rs then run `build.bat` (or `cargo build --release`).
The exe is created at `target\release\AntiSplit.exe`. Works with the MSVC or GNU toolchain.

Cross compile from Linux: `rustup target add x86_64-pc-windows-gnu`, install mingw-w64, then
`cargo build --release --target x86_64-pc-windows-gnu`.

## Notes

* The built-in signing key is a public test key: fine for installing, not for publishing to a store.
  Updating an app installed from Google Play requires uninstalling it first (different signature).
* Apps protected by Play integrity (`libpairipcore.so`) are left unsigned by default because re-signing makes them crash.
* Encrypted APKM files (very old APKMirror format) are not supported.

## Source layout

| File | Purpose |
| --- | --- |
| `src/arsc.rs` | resources.arsc parser / merger / writer |
| `src/axml.rs` | binary AndroidManifest.xml reader and split-info remover |
| `src/strpool.rs` | Android string pool |
| `src/merge.rs` | loading bundles, split classification, device selection, merge |
| `src/sign.rs` | v1 (JAR) + v2 APK signing |
| `src/zipw.rs` | ZIP writer with zipalign-style alignment |
| `src/adb.rs` | ADB helpers |
| `src/gui.rs` | Windows interface |
| `src/apktools.rs` | APK editor, app icon, protection detection |
| `src/axmltext.rs` | binary XML <-> text |
| `src/i18n.rs` / `src/rtl.rs` | languages, Arabic shaping and right-to-left text |
| `src/cli.rs` | command line |

License: Apache-2.0 (same as the original project).
