//! Interface languages. Order of every row: en, ar, fr, es, de, tr, ru, pt, id, fa.

pub const LANGS: [(&str, &str); 10] = [
    ("en", "English"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("es", "Español"),
    ("de", "Deutsch"),
    ("tr", "Türkçe"),
    ("ru", "Русский"),
    ("pt", "Português"),
    ("id", "Bahasa Indonesia"),
    ("fa", "فارسی"),
];

pub fn is_rtl(lang: usize) -> bool {
    matches!(LANGS.get(lang).map(|l| l.0), Some("ar" | "fa"))
}

pub fn index_of(code: &str) -> usize {
    LANGS.iter().position(|l| l.0 == code).unwrap_or(0)
}

macro_rules! table {
    ($($k:ident => [$($s:expr),* $(,)?]),* $(,)?) => {
        pub fn get(key: &str, lang: usize) -> &'static str {
            match key {
                $(stringify!($k) => { const R: [&str; 10] = [$($s),*]; R.get(lang).copied().unwrap_or(R[0]) })*
                _ => "?",
            }
        }
    };
}

table! {
    sub => ["for Windows", "لويندوز", "pour Windows", "para Windows", "für Windows", "Windows için", "для Windows", "para Windows", "untuk Windows", "برای ویندوز"],
    tab_merge => ["Merge", "دمج", "Fusionner", "Combinar", "Zusammenführen", "Birleştir", "Объединить", "Mesclar", "Gabung", "ادغام"],
    tab_edit => ["Edit APK", "تعديل APK", "Modifier l'APK", "Editar APK", "APK bearbeiten", "APK düzenle", "Редактор APK", "Editar APK", "Edit APK", "ویرایش APK"],
    tab_sign => ["Sign", "توقيع", "Signer", "Firmar", "Signieren", "İmzala", "Подпись", "Assinar", "Tanda tangan", "امضا"],
    tab_info => ["Info", "معلومات", "Infos", "Información", "Info", "Bilgi", "Сведения", "Informações", "Info", "اطلاعات"],
    tab_detect => ["Protection", "الحماية", "Protection", "Protección", "Schutz", "Koruma", "Защита", "Proteção", "Proteksi", "محافظت"],
    tab_adb => ["Install (ADB)", "تثبيت (ADB)", "Installer (ADB)", "Instalar (ADB)", "Installieren (ADB)", "Yükle (ADB)", "Установка (ADB)", "Instalar (ADB)", "Pasang (ADB)", "نصب (ADB)"],
    tab_settings => ["Settings", "الإعدادات", "Paramètres", "Ajustes", "Einstellungen", "Ayarlar", "Настройки", "Configurações", "Pengaturan", "تنظیمات"],
    open_bundle => ["Open APKS / XAPK / APKM", "فتح APKS / XAPK / APKM", "Ouvrir APKS / XAPK / APKM", "Abrir APKS / XAPK / APKM", "APKS / XAPK / APKM öffnen", "APKS / XAPK / APKM aç", "Открыть APKS / XAPK / APKM", "Abrir APKS / XAPK / APKM", "Buka APKS / XAPK / APKM", "باز کردن APKS / XAPK / APKM"],
    select_apks => ["Select APK files", "اختيار ملفات APK", "Choisir des APK", "Elegir archivos APK", "APK-Dateien wählen", "APK dosyaları seç", "Выбрать APK", "Escolher APKs", "Pilih file APK", "انتخاب فایل‌های APK"],
    open_folder => ["Open folder", "فتح مجلد", "Ouvrir un dossier", "Abrir carpeta", "Ordner öffnen", "Klasör aç", "Открыть папку", "Abrir pasta", "Buka folder", "باز کردن پوشه"],
    drop_big => ["Drop a split APK here", "اسحب ملف APK مقسّم إلى هنا", "Déposez un APK fractionné ici", "Suelta aquí un APK dividido", "Split-APK hier ablegen", "Bölünmüş APK'yı buraya bırakın", "Перетащите split APK сюда", "Solte um APK dividido aqui", "Letakkan APK split di sini", "APK تقسیم‌شده را اینجا رها کنید"],
    supported => ["Supported: .apks .xapk .apkm, a folder, or several .apk files", "المدعوم: .apks .xapk .apkm أو مجلد أو عدة ملفات .apk", "Pris en charge : .apks .xapk .apkm, un dossier ou plusieurs .apk", "Compatibles: .apks .xapk .apkm, una carpeta o varios .apk", "Unterstützt: .apks .xapk .apkm, ein Ordner oder mehrere .apk", "Desteklenen: .apks .xapk .apkm, klasör veya birden çok .apk", "Поддерживаются: .apks .xapk .apkm, папка или несколько .apk", "Suportado: .apks .xapk .apkm, uma pasta ou vários .apk", "Didukung: .apks .xapk .apkm, folder, atau beberapa .apk", "پشتیبانی: .apks .xapk .apkm، پوشه یا چند فایل .apk"],
    drag_tip => ["You can also drag and drop files onto this window.", "يمكنك أيضاً سحب الملفات وإفلاتها في هذه النافذة.", "Vous pouvez aussi glisser-déposer des fichiers ici.", "También puedes arrastrar y soltar archivos aquí.", "Dateien können auch hierher gezogen werden.", "Dosyaları bu pencereye sürükleyip bırakabilirsiniz.", "Файлы можно перетащить в это окно.", "Você também pode arrastar arquivos para esta janela.", "Anda juga bisa seret dan lepas file ke jendela ini.", "می‌توانید فایل‌ها را به این پنجره بکشید."],
    open_first => ["Open a file first, then this button works.", "افتح ملفًا أولًا ثم يعمل هذا الزر.", "Ouvrez d'abord un fichier, puis ce bouton fonctionnera.", "Abra primero un archivo y este botón funcionará.", "Erst eine Datei öffnen, dann funktioniert diese Schaltfläche.", "Önce bir dosya açın, sonra bu düğme çalışır.", "Сначала откройте файл, затем эта кнопка заработает.", "Abra um arquivo primeiro; depois este botão funciona.", "Buka file dulu, lalu tombol ini aktif.", "اول یک فایل باز کنید، سپس این دکمه کار می‌کند."],
    no_base => ["No base APK found in this selection.", "لا يوجد APK أساسي في هذا الاختيار.", "Aucun APK de base dans la sélection.", "No hay APK base en la selección.", "Kein Basis-APK in der Auswahl.", "Seçimde temel APK yok.", "В выборе нет базового APK.", "Nenhum APK base na seleção.", "Tidak ada APK dasar dalam pilihan.", "APK پایه در این انتخاب نیست."],
    select_all => ["Select all", "تحديد الكل", "Tout sélectionner", "Seleccionar todo", "Alle wählen", "Tümünü seç", "Выбрать все", "Selecionar tudo", "Pilih semua", "انتخاب همه"],
    select_device => ["Select for my device", "اختيار حسب جهازي", "Choisir pour mon appareil", "Elegir para mi dispositivo", "Für mein Gerät wählen", "Cihazım için seç", "Под моё устройство", "Escolher para meu aparelho", "Pilih untuk perangkat saya", "انتخاب برای دستگاه من"],
    selected_of => ["{0} of {1} selected", "تم تحديد {0} من {1}", "{0} sur {1} sélectionnés", "{0} de {1} seleccionados", "{0} von {1} gewählt", "{1} içinden {0} seçili", "Выбрано {0} из {1}", "{0} de {1} selecionados", "{0} dari {1} dipilih", "{0} از {1} انتخاب شد"],
    sign_result => ["Sign the result (required to install)", "توقيع الناتج (ضروري للتثبيت)", "Signer le résultat (requis pour installer)", "Firmar el resultado (necesario para instalar)", "Ergebnis signieren (zum Installieren nötig)", "Sonucu imzala (yükleme için gerekli)", "Подписать результат (нужно для установки)", "Assinar o resultado (necessário para instalar)", "Tanda tangani hasil (wajib untuk memasang)", "امضای خروجی (برای نصب لازم است)"],
    show_explorer => ["Show in Explorer when done", "إظهار في المستكشف عند الانتهاء", "Afficher dans l'Explorateur à la fin", "Mostrar en el Explorador al terminar", "Danach im Explorer zeigen", "Bitince Gezgin'de göster", "Показать в проводнике", "Mostrar no Explorador ao terminar", "Tampilkan di Explorer setelah selesai", "نمایش در Explorer پس از پایان"],
    save_to => ["Save to:", "الحفظ في:", "Enregistrer dans :", "Guardar en:", "Speichern in:", "Kaydet:", "Сохранить в:", "Salvar em:", "Simpan ke:", "ذخیره در:"],
    ask_every => ["ask every time", "السؤال كل مرة", "demander à chaque fois", "preguntar siempre", "jedes Mal fragen", "her seferinde sor", "спрашивать каждый раз", "perguntar sempre", "tanya setiap kali", "هر بار بپرس"],
    change => ["Change", "تغيير", "Modifier", "Cambiar", "Ändern", "Değiştir", "Изменить", "Alterar", "Ubah", "تغییر"],
    merge_btn => ["Merge to single APK", "دمج في APK واحد", "Fusionner en un seul APK", "Combinar en un solo APK", "Zu einem APK zusammenführen", "Tek APK'da birleştir", "Объединить в один APK", "Mesclar em um único APK", "Gabung jadi satu APK", "ادغام در یک APK"],
    working => ["Working…", "جارٍ العمل…", "Traitement…", "Procesando…", "Läuft…", "Çalışıyor…", "Выполняется…", "Processando…", "Memproses…", "در حال انجام…"],
    sign_title => ["Sign an APK", "توقيع ملف APK", "Signer un APK", "Firmar un APK", "APK signieren", "APK imzala", "Подписать APK", "Assinar um APK", "Tanda tangani APK", "امضای APK"],
    sign_desc => ["Re-signs any APK with v1 + v2 signatures. Old signatures are removed and files are aligned.", "يعيد توقيع أي APK بتوقيع v1 + v2 مع إزالة التواقيع القديمة ومحاذاة الملفات.", "Re-signe un APK en v1 + v2. Les anciennes signatures sont supprimées.", "Vuelve a firmar cualquier APK con v1 + v2. Se quitan las firmas antiguas.", "Signiert jedes APK neu mit v1 + v2. Alte Signaturen werden entfernt.", "Herhangi bir APK'yı v1 + v2 ile yeniden imzalar. Eski imzalar silinir.", "Переподписывает APK схемами v1 + v2. Старые подписи удаляются.", "Reassina qualquer APK com v1 + v2. Assinaturas antigas são removidas.", "Menandatangani ulang APK dengan v1 + v2. Tanda tangan lama dihapus.", "هر APK را با امضای v1 + v2 دوباره امضا می‌کند و امضاهای قدیمی حذف می‌شوند."],
    key_title => ["Signing key", "مفتاح التوقيع", "Clé de signature", "Clave de firma", "Signaturschlüssel", "İmza anahtarı", "Ключ подписи", "Chave de assinatura", "Kunci tanda tangan", "کلید امضا"],
    builtin_key => ["Built-in test key", "المفتاح التجريبي المدمج", "Clé de test intégrée", "Clave de prueba integrada", "Eingebauter Testschlüssel", "Yerleşik test anahtarı", "Встроенный тестовый ключ", "Chave de teste embutida", "Kunci uji bawaan", "کلید آزمایشی داخلی"],
    own_key => ["Use my own key (.pk8 + .pem)", "استخدام مفتاحي (.pk8 + .pem)", "Utiliser ma clé (.pk8 + .pem)", "Usar mi clave (.pk8 + .pem)", "Eigenen Schlüssel (.pk8 + .pem)", "Kendi anahtarım (.pk8 + .pem)", "Свой ключ (.pk8 + .pem)", "Usar minha chave (.pk8 + .pem)", "Pakai kunci sendiri (.pk8 + .pem)", "کلید خودم (.pk8 + .pem)"],
    use_builtin => ["Use built-in key", "استخدام المفتاح المدمج", "Clé intégrée", "Usar clave integrada", "Eingebauten Schlüssel", "Yerleşik anahtarı kullan", "Встроенный ключ", "Usar chave embutida", "Pakai kunci bawaan", "کلید داخلی"],
    choose_sign => ["Choose APK and sign", "اختيار APK وتوقيعه", "Choisir un APK et signer", "Elegir APK y firmar", "APK wählen und signieren", "APK seç ve imzala", "Выбрать APK и подписать", "Escolher APK e assinar", "Pilih APK lalu tanda tangani", "انتخاب APK و امضا"],
    info_title => ["APK information", "معلومات APK", "Informations APK", "Información del APK", "APK-Informationen", "APK bilgileri", "Сведения об APK", "Informações do APK", "Informasi APK", "اطلاعات APK"],
    open_any => ["Open APK / APKS / XAPK / APKM", "فتح APK / APKS / XAPK / APKM", "Ouvrir APK / APKS / XAPK / APKM", "Abrir APK / APKS / XAPK / APKM", "APK / APKS / XAPK / APKM öffnen", "APK / APKS / XAPK / APKM aç", "Открыть APK / APKS / XAPK / APKM", "Abrir APK / APKS / XAPK / APKM", "Buka APK / APKS / XAPK / APKM", "باز کردن APK / APKS / XAPK / APKM"],
    package => ["Package", "الحزمة", "Paquet", "Paquete", "Paket", "Paket", "Пакет", "Pacote", "Paket", "بسته"],
    version_name => ["Version", "الإصدار", "Version", "Versión", "Version", "Sürüm", "Версия", "Versão", "Versi", "نسخه"],
    version_code => ["Version code", "رمز الإصدار", "Code de version", "Código de versión", "Versionscode", "Sürüm kodu", "Код версии", "Código da versão", "Kode versi", "کد نسخه"],
    min_sdk => ["Min SDK", "أدنى SDK", "SDK min", "SDK mínimo", "Min. SDK", "Min SDK", "Мин. SDK", "SDK mínimo", "SDK min", "حداقل SDK"],
    target_sdk => ["Target SDK", "SDK المستهدف", "SDK cible", "SDK objetivo", "Ziel-SDK", "Hedef SDK", "Целевой SDK", "SDK alvo", "SDK target", "SDK هدف"],
    label => ["App name", "اسم التطبيق", "Nom de l'app", "Nombre de la app", "App-Name", "Uygulama adı", "Название", "Nome do app", "Nama aplikasi", "نام برنامه"],
    apk_files => ["APK files", "ملفات APK", "Fichiers APK", "Archivos APK", "APK-Dateien", "APK dosyaları", "Файлы APK", "Arquivos APK", "File APK", "فایل‌های APK"],
    total_size => ["Total size", "الحجم الكلي", "Taille totale", "Tamaño total", "Gesamtgröße", "Toplam boyut", "Общий размер", "Tamanho total", "Ukuran total", "حجم کل"],
    splits => ["Splits", "الأجزاء", "Fractions", "Divisiones", "Splits", "Parçalar", "Части", "Partes", "Bagian", "بخش‌ها"],
    permissions => ["Permissions", "الأذونات", "Autorisations", "Permisos", "Berechtigungen", "İzinler", "Разрешения", "Permissões", "Izin", "مجوزها"],
    detect_title => ["Protection & encryption scan", "كشف الحماية والتشفير", "Analyse de protection et chiffrement", "Análisis de protección y cifrado", "Schutz- und Verschlüsselungsprüfung", "Koruma ve şifreleme taraması", "Проверка защиты и шифрования", "Verificação de proteção e criptografia", "Pindai proteksi & enkripsi", "بررسی محافظت و رمزنگاری"],
    detect_desc => ["Finds packers, protectors, Pairip, encrypted code and the signature schemes used.", "يكشف أدوات التغليف والحماية و Pairip والكود المشفّر وأنواع التوقيع المستخدمة.", "Détecte packers, protections, Pairip, code chiffré et schémas de signature.", "Detecta empaquetadores, protecciones, Pairip, código cifrado y firmas.", "Erkennt Packer, Schutz, Pairip, verschlüsselten Code und Signaturen.", "Paketleyicileri, korumaları, Pairip'i, şifreli kodu ve imzaları bulur.", "Находит упаковщики, защиту, Pairip, шифрованный код и схемы подписи.", "Detecta empacotadores, proteções, Pairip, código cifrado e assinaturas.", "Mendeteksi packer, proteksi, Pairip, kode terenkripsi, dan skema tanda tangan.", "بسته‌بندها، محافظ‌ها، Pairip، کد رمزشده و نوع امضا را پیدا می‌کند."],
    scan_btn => ["Choose APK and scan", "اختيار APK وفحصه", "Choisir un APK et analyser", "Elegir APK y analizar", "APK wählen und prüfen", "APK seç ve tara", "Выбрать APK и проверить", "Escolher APK e verificar", "Pilih APK lalu pindai", "انتخاب APK و بررسی"],
    pairip_yes => ["Pairip detected (Google Play integrity protection)", "تم اكتشاف Pairip (حماية Google Play)", "Pairip détecté (protection Google Play)", "Pairip detectado (protección de Google Play)", "Pairip erkannt (Google-Play-Schutz)", "Pairip bulundu (Google Play koruması)", "Обнаружен Pairip (защита Google Play)", "Pairip detectado (proteção do Google Play)", "Pairip terdeteksi (proteksi Google Play)", "Pairip پیدا شد (محافظت Google Play)"],
    pairip_no => ["No Pairip", "لا يوجد Pairip", "Pas de Pairip", "Sin Pairip", "Kein Pairip", "Pairip yok", "Pairip нет", "Sem Pairip", "Tidak ada Pairip", "Pairip ندارد"],
    nothing => ["No known protection found", "لم يتم العثور على حماية معروفة", "Aucune protection connue", "Ninguna protección conocida", "Kein bekannter Schutz", "Bilinen koruma yok", "Известная защита не найдена", "Nenhuma proteção conhecida", "Tidak ada proteksi yang dikenal", "محافظت شناخته‌شده‌ای نیست"],
    protections => ["Protection", "الحماية", "Protection", "Protección", "Schutz", "Koruma", "Защита", "Proteção", "Proteksi", "محافظت"],
    encryption => ["Encryption", "التشفير", "Chiffrement", "Cifrado", "Verschlüsselung", "Şifreleme", "Шифрование", "Criptografia", "Enkripsi", "رمزنگاری"],
    framework => ["Framework", "إطار العمل", "Framework", "Framework", "Framework", "Çatı", "Фреймворк", "Framework", "Framework", "فریم‌ورک"],
    signatures => ["Signature schemes", "أنواع التوقيع", "Schémas de signature", "Esquemas de firma", "Signaturschemata", "İmza şemaları", "Схемы подписи", "Esquemas de assinatura", "Skema tanda tangan", "طرح‌های امضا"],
    none => ["None", "لا يوجد", "Aucun", "Ninguno", "Keine", "Yok", "Нет", "Nenhum", "Tidak ada", "هیچ"],
    edit_title => ["Edit APK", "تعديل APK", "Modifier l'APK", "Editar APK", "APK bearbeiten", "APK düzenle", "Редактор APK", "Editar APK", "Edit APK", "ویرایش APK"],
    open_apk => ["Open APK", "فتح APK", "Ouvrir un APK", "Abrir APK", "APK öffnen", "APK aç", "Открыть APK", "Abrir APK", "Buka APK", "باز کردن APK"],
    search => ["Search files", "بحث في الملفات", "Rechercher", "Buscar archivos", "Dateien suchen", "Dosya ara", "Поиск файлов", "Buscar arquivos", "Cari file", "جستجوی فایل"],
    extract => ["Extract", "استخراج", "Extraire", "Extraer", "Extrahieren", "Çıkar", "Извлечь", "Extrair", "Ekstrak", "استخراج"],
    replace => ["Replace", "استبدال", "Remplacer", "Reemplazar", "Ersetzen", "Değiştir", "Заменить", "Substituir", "Ganti", "جایگزینی"],
    delete => ["Delete", "حذف", "Supprimer", "Eliminar", "Löschen", "Sil", "Удалить", "Excluir", "Hapus", "حذف"],
    add_file => ["Add file", "إضافة ملف", "Ajouter", "Añadir archivo", "Datei hinzufügen", "Dosya ekle", "Добавить файл", "Adicionar arquivo", "Tambah file", "افزودن فایل"],
    save_apk => ["Save APK", "حفظ APK", "Enregistrer l'APK", "Guardar APK", "APK speichern", "APK kaydet", "Сохранить APK", "Salvar APK", "Simpan APK", "ذخیره APK"],
    apply => ["Apply", "تطبيق", "Appliquer", "Aplicar", "Übernehmen", "Uygula", "Применить", "Aplicar", "Terapkan", "اعمال"],
    revert => ["Revert", "تراجع", "Annuler", "Revertir", "Zurücksetzen", "Geri al", "Отменить", "Reverter", "Kembalikan", "بازگردانی"],
    edit_hint => ["Pick a file on the left. AndroidManifest.xml and binary XML files open as readable text.", "اختر ملفاً من القائمة. يُفتح AndroidManifest.xml وملفات XML الثنائية كنص قابل للقراءة.", "Choisissez un fichier. AndroidManifest.xml et les XML binaires s'ouvrent en texte lisible.", "Elige un archivo. AndroidManifest.xml y los XML binarios se abren como texto legible.", "Datei wählen. AndroidManifest.xml und binäre XML werden als Text geöffnet.", "Bir dosya seçin. AndroidManifest.xml ve ikili XML okunabilir metin olarak açılır.", "Выберите файл. AndroidManifest.xml и бинарные XML открываются как текст.", "Escolha um arquivo. AndroidManifest.xml e XML binários abrem como texto.", "Pilih file. AndroidManifest.xml dan XML biner dibuka sebagai teks.", "یک فایل انتخاب کنید. AndroidManifest.xml و XMLهای دودویی به‌صورت متن باز می‌شوند."],
    binary_file => ["This file is binary. Use Extract and Replace to change it.", "هذا ملف ثنائي. استخدم الاستخراج والاستبدال لتعديله.", "Fichier binaire : utilisez Extraire et Remplacer.", "Archivo binario: usa Extraer y Reemplazar.", "Binärdatei: Extrahieren und Ersetzen verwenden.", "İkili dosya: Çıkar ve Değiştir'i kullanın.", "Бинарный файл: используйте Извлечь и Заменить.", "Arquivo binário: use Extrair e Substituir.", "File biner: gunakan Ekstrak dan Ganti.", "فایل دودویی است: از استخراج و جایگزینی استفاده کنید."],
    files_n => ["{0} files", "{0} ملف", "{0} fichiers", "{0} archivos", "{0} Dateien", "{0} dosya", "Файлов: {0}", "{0} arquivos", "{0} file", "{0} فایل"],
    changes_n => ["{0} changes", "{0} تعديل", "{0} modifications", "{0} cambios", "{0} Änderungen", "{0} değişiklik", "Изменений: {0}", "{0} alterações", "{0} perubahan", "{0} تغییر"],
    adb_title => ["Install with ADB", "التثبيت عبر ADB", "Installer avec ADB", "Instalar con ADB", "Mit ADB installieren", "ADB ile yükle", "Установка через ADB", "Instalar com ADB", "Pasang dengan ADB", "نصب با ADB"],
    adb_missing => ["adb.exe was not found.", "لم يتم العثور على adb.exe.", "adb.exe introuvable.", "No se encontró adb.exe.", "adb.exe nicht gefunden.", "adb.exe bulunamadı.", "adb.exe не найден.", "adb.exe não encontrado.", "adb.exe tidak ditemukan.", "adb.exe پیدا نشد."],
    download_tools => ["Download platform-tools from Google", "تنزيل platform-tools من Google", "Télécharger platform-tools", "Descargar platform-tools", "platform-tools herunterladen", "platform-tools indir", "Скачать platform-tools", "Baixar platform-tools", "Unduh platform-tools", "دانلود platform-tools"],
    usb_hint => ["Turn on USB debugging on the phone and connect it with a cable.", "فعّل تصحيح USB في الهاتف ووصّله بالكابل.", "Activez le débogage USB et branchez le téléphone.", "Activa la depuración USB y conecta el teléfono.", "USB-Debugging aktivieren und Telefon anschließen.", "USB hata ayıklamayı açın ve telefonu bağlayın.", "Включите отладку по USB и подключите телефон.", "Ative a depuração USB e conecte o telefone.", "Aktifkan USB debugging lalu sambungkan ponsel.", "اشکال‌زدایی USB را روشن و گوشی را وصل کنید."],
    refresh => ["Refresh devices", "تحديث الأجهزة", "Actualiser", "Actualizar", "Aktualisieren", "Yenile", "Обновить", "Atualizar", "Segarkan", "بازخوانی"],
    no_devices => ["No devices yet.", "لا توجد أجهزة بعد.", "Aucun appareil.", "Sin dispositivos.", "Keine Geräte.", "Cihaz yok.", "Нет устройств.", "Nenhum aparelho.", "Belum ada perangkat.", "دستگاهی نیست."],
    device => ["Device", "الجهاز", "Appareil", "Dispositivo", "Gerät", "Cihaz", "Устройство", "Aparelho", "Perangkat", "دستگاه"],
    read_profile => ["Read device profile", "قراءة مواصفات الجهاز", "Lire le profil", "Leer perfil", "Profil lesen", "Profili oku", "Прочитать профиль", "Ler perfil", "Baca profil", "خواندن مشخصات"],
    install_apk => ["Install an APK", "تثبيت APK", "Installer un APK", "Instalar un APK", "APK installieren", "APK yükle", "Установить APK", "Instalar um APK", "Pasang APK", "نصب APK"],
    install_last => ["Install last result", "تثبيت آخر ناتج", "Installer le dernier", "Instalar el último", "Letztes installieren", "Son sonucu yükle", "Установить последний", "Instalar o último", "Pasang hasil terakhir", "نصب آخرین خروجی"],
    install_splits => ["Install selected splits ({0})", "تثبيت الأجزاء المحددة ({0})", "Installer les fractions ({0})", "Instalar divisiones ({0})", "Splits installieren ({0})", "Seçili parçaları yükle ({0})", "Установить части ({0})", "Instalar partes ({0})", "Pasang bagian ({0})", "نصب بخش‌ها ({0})"],
    settings_title => ["Settings", "الإعدادات", "Paramètres", "Ajustes", "Einstellungen", "Ayarlar", "Настройки", "Configurações", "Pengaturan", "تنظیمات"],
    theme => ["Theme", "المظهر", "Thème", "Tema", "Design", "Tema", "Тема", "Tema", "Tema", "پوسته"],
    dark => ["Dark", "ليلي", "Sombre", "Oscuro", "Dunkel", "Koyu", "Тёмная", "Escuro", "Gelap", "تیره"],
    light => ["Light", "نهاري", "Clair", "Claro", "Hell", "Açık", "Светлая", "Claro", "Terang", "روشن"],
    language => ["Language", "اللغة", "Langue", "Idioma", "Sprache", "Dil", "Язык", "Idioma", "Bahasa", "زبان"],
    device_profile => ["Device profile", "مواصفات الجهاز", "Profil d'appareil", "Perfil del dispositivo", "Geräteprofil", "Cihaz profili", "Профиль устройства", "Perfil do aparelho", "Profil perangkat", "مشخصات دستگاه"],
    arch => ["Architecture", "المعمارية", "Architecture", "Arquitectura", "Architektur", "Mimari", "Архитектура", "Arquitetura", "Arsitektur", "معماری"],
    density => ["Screen density", "كثافة الشاشة", "Densité d'écran", "Densidad de pantalla", "Bildschirmdichte", "Ekran yoğunluğu", "Плотность экрана", "Densidade da tela", "Kepadatan layar", "تراکم صفحه"],
    langs_keep => ["Languages to keep", "اللغات المطلوب إبقاؤها", "Langues à garder", "Idiomas a conservar", "Sprachen behalten", "Tutulacak diller", "Оставить языки", "Idiomas a manter", "Bahasa yang disimpan", "زبان‌های حفظ‌شده"],
    compression => ["Compression level", "مستوى الضغط", "Niveau de compression", "Nivel de compresión", "Kompressionsstufe", "Sıkıştırma düzeyi", "Уровень сжатия", "Nível de compressão", "Tingkat kompresi", "سطح فشرده‌سازی"],
    about => ["AntiSplit for Windows 2.0 — merges split APKs, edits and signs APK files.", "AntiSplit لويندوز 2.0 — يدمج ملفات APK المقسّمة ويعدّلها ويوقّعها.", "AntiSplit pour Windows 2.0 — fusionne, modifie et signe des APK.", "AntiSplit para Windows 2.0 — combina, edita y firma APK.", "AntiSplit für Windows 2.0 — führt APKs zusammen, bearbeitet und signiert sie.", "AntiSplit Windows 2.0 — APK birleştirir, düzenler ve imzalar.", "AntiSplit для Windows 2.0 — объединяет, редактирует и подписывает APK.", "AntiSplit para Windows 2.0 — mescla, edita e assina APKs.", "AntiSplit untuk Windows 2.0 — gabung, edit, dan tanda tangani APK.", "AntiSplit برای ویندوز 2.0 — ادغام، ویرایش و امضای APK."],
    log => ["Log", "السجل", "Journal", "Registro", "Protokoll", "Günlük", "Журнал", "Registro", "Log", "گزارش"],
    copy => ["Copy", "نسخ", "Copier", "Copiar", "Kopieren", "Kopyala", "Копировать", "Copiar", "Salin", "کپی"],
    clear => ["Clear", "مسح", "Effacer", "Borrar", "Leeren", "Temizle", "Очистить", "Limpar", "Hapus", "پاک کردن"],
}

#[cfg(test)]
mod tests {
    #[test]
    fn arabic_and_fallback() {
        assert_eq!(super::get("copy", 1), "نسخ");
        assert_eq!(super::get("copy", 99), "Copy");
        assert!(super::is_rtl(1) && super::is_rtl(9) && !super::is_rtl(0));
    }
}
