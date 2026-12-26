<img src="assets/logo/logo.svg" width="128" alt="river-logs logosu">

# river-logs

[English](README.en.md)

Birden çok log dosyasını ve komutun çıktısını aynı anda izler, hepsini tek ekranda birleştirir.

- Kaynaklar yerel dosyalar ve `ssh host journalctl -f` gibi komutlardır.
- JSON satırlarını tanır; zamanı, seviyeyi ve mesajı gösterir. Diğer satırlar olduğu gibi kalır, `status=200` gibi çiftleri alan sayılır.
- Metne, düzenli ifadeye, seviyeye, alan değerine ve zaman aralığına göre filtreler, istenmeyen satırları gizler.
- Hata izi gibi çok satırlı kayıtları tek kayıtta toplar, aynı kalıptan satırları gruplar ("4.213 satır").
- Logların zamana yayılımını çizer; hatalar arasında atlatır, satır işaretletir, filtreleri adla saklar.
- Belirlediğiniz metni renklendirir, görüldüğünde uyarır.
- Başka bir komutun çıktısını borudan okur (`komut | river-logs -`).
- İsterseniz terminal yerine pencerede çalışır.
- Log rotasyonunda ve dosya kısaltıldığında izlemeye devam eder, `.gz` olmuş eski dosyayı da okur.
- Kopan komutu 1, 2, 4 ... en çok 60 saniye arayla yeniden başlatır.
- Terminal yoksa satırları düz metin olarak yazar.

![river-logs penceresi açık temada, uydurma örnek loglarla](docs/ekran.png)

Koyu tema: [docs/ekran-koyu.png](docs/ekran-koyu.png)

## Kurulum

**macOS**, [Homebrew](https://brew.sh) ile. Paket Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install --cask 0furkancolak/tap/river-logs
```

**Linux** için paket Releases sayfasındadır.

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install river-logs
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/river-logs/releases/latest): Mac için `.dmg`, Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

Paketler [Releases](https://github.com/0furkancolak/river-logs/releases) sayfasından elle de indirilebilir. Pencere
bütün paketlerde vardır.

- **macOS (Apple Silicon ve Intel):** `.zip` dosyasını açıp `river-logs.app` uygulamasını Applications klasörüne
  taşıyabilirsiniz. Çift tıklayınca pencere açılır ve izlenecek dosyaları sorar. Terminalde kullanmak için aynı
  klasördeki `river-logs` programını `PATH` üzerindeki bir dizine koyabilirsiniz. Paket imzalı ve
  Apple onaylıdır.
- **Linux (x86_64):** `.tar.gz` dosyasını açıp `river-logs` programını `~/.local/bin` altına, `share` klasörünün
  içeriğini `~/.local/share` altına kopyalayabilirsiniz. Pencere uygulama menüsünde görünür.
- **Windows (x86_64):** `.zip` içindeki `river-logs.exe` dosyasını `PATH` üzerindeki bir klasöre kopyalayabilirsiniz.
  Çift tıklayınca pencere açılır. Paket imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

Kaynak koddan kurmak için Rust 1.101 ya da daha yenisi gerekir:

```sh
cargo install --path . --locked                  # terminal ekranı
cargo install --path . --locked --features gui   # terminal ekranı ve pencere
```

Paketi kendiniz üretmek için `packaging/package.sh` betiğini çalıştırabilirsiniz, sonuç `dist/` altında oluşur.

## Çalıştırma

```sh
river-logs /var/log/syslog uygulama.log
```

Komut izlemek için kaynakları bir TOML dosyasında tanımlayabilirsiniz:

```toml
[[source]]
name = "worker"
file = "worker.log"            # göreli yol, bu TOML dosyasının dizinine göredir

[[source]]
name = "api"
command = ["ssh", "-o", "BatchMode=yes", "host", "journalctl", "-f", "-n", "50"]

[[source]]
name = "db"
command = ["sh", "-c", "docker logs -f db | grep --line-buffered -v healthcheck"]
```

Aynı dosyada renklendirme ve uyarı kuralları da tanımlayabilirsiniz:

```toml
[[highlight]]
pattern = "order-\\d+"
regex = true
color = "magenta"              # cyan, green, yellow, blue, red da olabilir

[[alert]]
pattern = "payment failed"
```

Windows'ta komut bir kabukta çalışmaz. Kabuk gerekiyorsa `command = ["cmd", "/C", "gcloud logging tail"]` yazılabilir,
`.cmd` ve `.bat` dosyaları da böyle başlatılır. Dosya yolları tek tırnakla yazılabilir (`file = 'C:\logs\api.log'`), çift
tırnakta ters bölü iki kez yazılır.

`grep` boruya yazarken çıktısını biriktirir; `--line-buffered` her satırı hemen göndermesini sağlar.

```sh
river-logs --config kaynaklar.toml
river-logs --config kaynaklar.toml baska.log --level warn --filter timeout
river-logs --plain uygulama.log | grep odeme
kubectl logs -f pod/api | river-logs - uygulama.log
river-logs uygulama.log --regex --filter 'timeout|refused' --exclude 'health(check|z)'
river-logs api.log --fields --filter status=500
river-logs api.log --where status=500 --where method!=GET --columns status,duration_ms
river-logs uygulama.log.2.gz uygulama.log --sort
river-logs --plain uygulama.log --alert 'out of memory'
```

Düz çıktı şöyle görünür:

```
worker | 2026-12-24 09:59:58 INFO worker started
api    | 2026-12-24T21:46:52.000Z WARN  slow request
api    | -- command ended (exit status: 255), restarting in 1 s
worker | 2026-12-24 10:00:00 ERROR after rotation
```

`--` ile başlayan satırlar programın kendi bildirimleridir. Düz çıktıda stderr'e yazılır, log
satırları stdout'a gider.

### Pencere

Pencere çok sayıda ek bağımlılık getirdiği için ayrı bir özelliktir (`--features gui`), hazır paketlerde vardır:

```sh
river-logs --gui --config kaynaklar.toml
river-logs --gui
```

Kaynak verilmezse pencere log dosyası ya da TOML dosyası seçtirir. Dosya yolunu kutuya da yazabilirsiniz. Pencere
açıkken `Ctrl-O` ya da araç çubuğundaki "Open files" düğmesi yeni kaynak ekler.

Linux'ta derlemek için `libxkbcommon-x11-dev`, `libwayland-dev` ve `libfontconfig-dev`, çalıştırmak için bir Vulkan sürücüsü
(`mesa-vulkan-drivers`) gerekir. macOS'ta Xcode ile derlendi, yalnızca komut satırı araçlarıyla derleme denenmedi.

- **Tablo:** Her satırın saati (UTC), seviyesi, kaynağı ve mesajı yazar. Yalnızca uyarı ve hataların seviyesi
  renklidir. "Lines" bütün kaynakları tek tabloda, "By source" her kaynağı kendi sütununda gösterir (`Ctrl-L`).
  Sığmayan kaynaklar son sütunu paylaşır.
- **Zaman grafiği:** Çubuklar o andaki satır sayısıdır; en altta hatalar, üstünde uyarılar durur. Sürükleyerek
  zaman aralığı seçebilir, tek tıkla aralığı kaldırabilirsiniz. Üzerinde gezinince o anın sayıları yazar.
- **Yan panel:** Kaynakları gizleyip gösterebilir, en düşük seviyeyi seçebilir, istenmeyen satırların metnini
  yazabilir, aramayı düzenli ifadeye ya da bütün alanlara genişletebilir, eşleşmeyenleri gizlemeden yalnızca
  eşleşmeleri işaretletebilirsiniz. Filtreler burada adla saklanır. Panel `Ctrl-B` ile açılıp kapanır, dar
  pencerede kapalı başlar.
- **Ayrıntı:** Tıklanan satırın bütün metni, devam satırları ve alanları listenin altındaki panelde görünür.
  Alanın üzerine gelince çıkan düğmelerle o değere eşit olanları ya da olmayanları süzebilir, alanı sütun
  yapabilir, değeri kopyalayabilirsiniz.
- **Gruplar:** "Groups" (`Ctrl-G`) yalnızca sayıları farklı olan satırları tek satırda toplar ve sayar. Tıklayınca o
  grubun satırları kalır.
- **Kaydırma çubuğu:** Bütün listeyi küçük gösterir: kırmızı çizgi hata, mavi çizgi işaretlenmiş satırdır.
  Tıklayınca oraya gider.
- Sağ üstteki menüde dosyaya yazma, zaman damgasına göre sıralama ve görünüm (sistem, açık, koyu) bulunur.
- Pencerenin boyu, filtresi, sütunları ve seçilen görünüm sonraki açılışta geri gelir. Komut satırında filtre
  verilirse o geçerli olur. Görünüm seçilmediyse sistem ayarı izlenir.

| Tuş (macOS'ta `Ctrl` yerine `Cmd`) | İşlevi |
| --- | --- |
| `↑` `↓` `PageUp` `PageDown` `Home` | Seçimi taşır. `Shift` ile `↑` `↓` seçimi genişletir |
| `End` | Seçimi kaldırır, en yeni satıra döner |
| `Boşluk`, `Ctrl-P` | Duraklatır, yeniden basınca en yeni satıra döner |
| `Enter` | Ayrıntıları açar ve kapatır |
| `Ctrl-A`, `Ctrl-C` | Tüm satırları seçer, seçili satırları kopyalar |
| `←` `→` | Uzun satırları yana kaydırır |
| `E`, `Shift-E` | Sonraki ve önceki hataya atlar |
| `N`, `Shift-N` | Sonraki ve önceki eşleşmeye atlar |
| `B` | Satırı işaretler ya da işareti kaldırır. `]` ve `[` işaretler arasında atlar |
| `Ctrl-G`, `Ctrl-L` | Gruplar, kaynak başına bir sütun |
| `Ctrl-Shift-T` | Geliş sırası ile zaman sırası arasında geçer |
| `Ctrl-O`, `Ctrl-S` | Dosya açar, görünen satırları dosyaya yazar |
| `Ctrl-Shift-O` | Kayıtlı filtrelere geçer |
| `Ctrl-B`, `Ctrl-T` | Yan panel, görünüm |
| `Ctrl-F`, `Ctrl-Shift-F` | Arama ve hariç tutma kutusuna geçer |
| `Esc` | Kutudan listeye döner, sonra grupları, sonra ayrıntıları kapatır, sonra seçimi kaldırır |
| `Ctrl-W`, `Ctrl-Q` | Çıkar. Pencereyi kapatmak da programı bitirir |

### Seçenekler

Uzun seçeneklerin değerini boşlukla ya da `=` ile verebilirsiniz (`--level warn`, `--level=warn`).

| Seçenek | Anlamı |
| --- | --- |
| `-c`, `--config DOSYA` | Kaynakları tanımlayan TOML dosyası |
| `-f`, `--filter METİN` | Yalnızca metni içeren satırlar, büyük küçük harf ayrımı yoktur (`i`, `ı`, `I`, `İ` eş sayılır) |
| `-x`, `--exclude METİN` | Metni içeren satırları gizler |
| `-r`, `--regex` | İki metni de düzenli ifade olarak okur |
| `--fields` | İki metni bütün alanlarda da arar. Alanlar `ad=değer` biçimindedir (`status=500`) |
| `-w`, `--where KURAL` | Alanın değerine göre: `status=500` ya da `status!=200`. Yinelenebilir, aynı alanın eşitlikleri birbirinin seçeneğidir |
| `--saved AD` | Ekranda ya da pencerede saklanmış bir filtreyle başlar |
| `-l`, `--level SEVİYE` | En düşük seviye: `trace`, `debug`, `info`, `warn`, `error`, `fatal` |
| `-n`, `--lines SAYI` | Başlangıçta her dosyanın sonundan gösterilecek satır sayısı, varsayılan 100 |
| `--max-lines SAYI` | Ekranın bellekte tuttuğu satır sayısı, varsayılan 10000, en çok 100000 |
| `--split-lines` | Hata izinin her satırını ayrı kayıt sayar |
| `--sort` | Geliş sırası yerine zaman damgasına göre sıralar (ekran ve pencere) |
| `--columns ADLAR` | Virgülle ayrılmış alanları sütun yapar (ekran ve pencere) |
| `--highlight METİN` | Metni renklendirir, yinelenebilir (ekran ve pencere) |
| `--alert METİN` | Metni içeren yeni satırda uyarır, yinelenebilir |
| `--plain` | Terminal olsa da düz çıktı |
| `--gui` | Pencere açar, kaynak verilmezse dosya seçtirir. `gui` özelliğiyle derlenmiş olmalıdır |
| `-h`, `--help` ve `-V`, `--version` | Yardımı ve sürümü yazar |
| `-` | Dosya adı yerine: stdin'i kaynak olarak okur. Adı `-` olan dosya için `./-` yazabilirsiniz |

Kayıtlı filtreler ve pencere ayarları `~/.config/river-logs/settings.json` dosyasında durur
(`XDG_CONFIG_HOME` ayarlıysa onun altında), Windows'ta `%APPDATA%\river-logs\settings.json` dosyasında.

### Terminal ekranının tuşları

| Tuş | İşlevi |
| --- | --- |
| `Boşluk` | Duraklatır, yeniden basınca en yeni satıra döner. `+N new`, bu sırada gelen ve filtreye uyan satırların sayısıdır |
| `/` | Metin filtresini düzenler. `Enter` uygular, `Esc` vazgeçer |
| `x` | Hariç tutulacak metni düzenler |
| `r` | Düzenli ifadeyi açar ve kapatır |
| `f` | Alanlarda aramayı açar ve kapatır |
| `Esc` | Filtreyi ve hariç tutulan metni temizler |
| `l` | Sonraki en düşük seviyeye geçer, sondan sonra hepsini gösterir |
| `↑` `↓` `PageUp` `PageDown` `Home` `End` | Kaydırır. Yukarı kaydırmak duraklatır, en alta inmek devam ettirir |
| `←` `→` | Yana kaydırır, görünen en uzun satırın sonunda durur |
| `j` `k` | Satır seçer, `Enter` ayrıntısını açar |
| `e` `E`, `n` `N` | Sonraki ve önceki hataya, eşleşmeye atlar |
| `b`, `[` `]` | Satırı işaretler, işaretler arasında atlar |
| `t` | Zaman şeridini gösterir ve gizler |
| `g` | Aynı kalıptan satırları gruplar |
| `o` | Geliş sırası ile zaman sırası arasında geçer |
| `m` | Öbür satırları gizlemeden yalnızca eşleşmeleri işaretler |
| `w` | Alan kuralı ekler (`status=500`) |
| `c` | Sütun yapılacak alanları düzenler |
| `S`, `F` | Filtreyi adla saklar, kayıtlı filtreyi açar |
| `s` | Görünen satırları dosyaya yazar |
| `?` | Bütün tuşlar |
| `q`, `Ctrl-C` | Çıkar |

## Nasıl çalışır

- **Kaynaklar:** Her kaynağın kendi iş parçacığı vardır. Hepsi 1024 satırlık tek bir kanala yazar.
  Kanal dolarsa kaynaklar bekler, bellek büyümez.
- **Dosyalar:** Dosya 200 ms'de bir okunur. Yoldaki dosyanın kimliği (inode, Windows'ta dosya numarası) değiştiyse yenisine geçilir,
  eskisi 5 saniye daha okunur. Yeni dosya boşken yalnızca eskisi izlenir, çünkü yazan program henüz
  eskisine yazıyor olabilir. Dosya okunan yerden kısaysa baştan okunur.
- **Komutlar:** Her komut kendi oturumunda başlar. Çıkışta tüm süreç grubuna SIGTERM, 1 saniye sonra
  gerekirse SIGKILL gönderilir. Masaüstünden açılan program kısa bir `PATH` aldığı için komutlar, `PATH`
  dizinlerinden sonra `/opt/homebrew/bin`, `/usr/local/bin` ve `/usr/bin` altında da aranır. Windows'ta komut görünmeyen bir konsolda ve bir iş nesnesinde
  (Job Object) başlar, çıkışta alt süreçleriyle birlikte beklemeden kapatılır. 30 saniyeden uzun çalışan komutun bekleme süresi 1 saniyeye döner.
- **JSON:** Zaman için `time`, `timestamp`, `@timestamp`, `ts`; seviye için `level`, `severity`, `lvl`,
  `levelname`; mesaj için `message`, `msg`, `fields.message` alanlarına bakılır. Sayısal zaman UTC'ye
  çevrilir. pino ve bunyan'ın sayısal seviyeleri tanınır. `critical`, `alert`, `emergency` gibi ağır
  seviyeler `FATAL` sayılır. Tanınmayan seviye yazıldığı gibi gösterilir.
- **Alanlar:** JSON satırlarının bütün üst düzey alanları ile `anahtar=değer` satırlarının (logfmt) bütün
  çiftleri okunur. Bir satır, zaman damgasından, varsa `makine program[12]:` bölümünden ve seviye adından sonra
  gelen her sözcüğü çiftse logfmt sayılır. Boşluklu değer çift tırnak ister (`err="bağlantı koptu"`), içinde
  JSON kaçışları kullanılabilir. Satırın görünüşü değişmez.
- **Filtre:** Düzenli ifadelerde de büyük küçük harf ayrımı yoktur. Bozuk ifade açılışta hata verir; ekranda
  ve pencerede neden gösterilir, son geçerli filtre kalır. İfadenin derlenmiş boyutu 4 MiB ile sınırlıdır.
- **Pencere:** Bileşenler `gpui-component`, simgeler Lucide (ISC lisansı) setindendir. Terminal ekranıyla aynı satır deposunu ve filtreyi kullanır. Yalnızca görünen satırlar
  çizilir. Filtre değişince eski satırlar arka planda taranır, pencere bu sırada yanıt vermeye devam eder.
- **Çok satırlı kayıtlar:** Girintili satırlar ile `Caused by:` gibi başlangıçlar, aynı kaynağın önceki kaydına
  eklenir. Filtre kaydın bütününe bakar. Bir kayıt en çok 500 devam satırı ya da 256 KB tutar.
- **Zaman:** Satırın başındaki ISO 8601, syslog ve Apache biçimleri ile `time=` alanı okunur. Zamanı
  olmayan satır geldiği anı alır. Pencere saatleri UTC gösterir.
- **Uyarı:** Ekran ve pencere zili çalar, en çok 10 saniyede bir. Pencere ayrıca listenin üstünde bir satır gösterir ve dikkat
  ister, düz çıktı stderr'e yazar. İlk 2 saniyede okunan eski satırlar uyarmaz.
- **Seviye filtresi:** Düz satırlarda önce `level=warn`, `lvl: error` gibi bir alan (harf büyüklüğü fark
  etmez), sonra ilk 16 kelimede büyük harfle ya da `warn:`, `[warn]` biçiminde yazılmış seviye adı aranır. Filtre
  açıkken seviyesi bilinmeyen satırlar gizlenir. Bildirimler her zaman görünür.
- **Temizlik:** Terminal kontrol dizileri silinir, JSON içinde `\u001b` diye gizlenenler de buna dahildir.
  Sekme dört boşluk olur. Kapanmamış bir dizinin metni görünür kalır.
- **Kapanış:** Terminal kapanırsa ya da SIGTERM, SIGINT, SIGHUP (Windows'ta `Ctrl+C` ya da `Ctrl+Break`) gelirse program komutlarıyla birlikte kapanır.

Kontroller:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Pencere için `--features gui` eklenir. Gerçekten pencere açan test ekran gerektirir ve varsayılanda atlanır:

```sh
xvfb-run -a -s "-screen 0 1280x1024x24 -noreset" cargo test --locked --features gui -- --include-ignored
```

## Sınırlar

- Windows'ta testler GitHub'ın Windows Server 2022 makinesinde koşar. Pencere orada ekran kartı olmadan açılıp ekran
  görüntüsüne bakıldı, kimse elle kullanmadı. Dosya seçme penceresi, `ssh` kaynakları ve pano orada denenmedi.
- Windows'ta komutlara kapanmadan önce toparlanma süresi verilmez, çünkü görünmeyen konsollarına `Ctrl+Break`
  ulaşmaz.
- Windows'ta `ssh` parola sorarsa soru görünmez ve kaynak bekler. `-o BatchMode=yes` ile bunun yerine hata verir.
- Windows'ta `*.log` gibi kalıpları kabuk açmaz, dosya adları tek tek yazılmalıdır. Windows PowerShell'in `>` ile
  yazdığı UTF-16 dosyalar okunmaz, UTF-8 gerekir.
- Windows'ta ayar dosyası ve dosyaya yazılan satırlar bulundukları klasörün izinlerini alır. Kullanıcı profili
  başkalarına kapalıdır, profil dışında bir klasör açık olabilir.
- macOS 27.3'te (Apple M4) denenenler: büyüyen, kısalan, adı değişen ve silinen dosyalar, stdin, 400 MB'lık bir dosya,
  terminal ekranı, terminalin kapanması, `Ctrl+C` ve pencere (açık ve koyu görünüm, `Cmd` tuşları, menü, dosyaya
  yazma, kapanış). Denenmeyenler: sistemin penceresinden dosya seçip açmak (pencere açılıyor, yolu yazarak açmak
  denendi), ayrıntıdaki alan düğmeleri, `ssh` kaynakları ve VoiceOver.
  Intel sürümü gerçek bir Intel Mac'te değil, Rosetta ile denenir.
- Pencerenin bugünkü hâli Linux'ta henüz çalıştırılmadı, yalnızca önceki hâli X11 (Xvfb) üzerinde denendi. Wayland
  hiç denenmedi.
- Satırlar varsayılan olarak geliş sırasıyla birleşir. `--sort` ve `--columns` düz çıktıda kullanılamaz.
- Saat dilimi yazmayan zaman damgaları UTC sayılır. Yerel saatle yazan bir kaynak, öbürleriyle birlikte
  sıralanınca ya da zaman grafiğinde kaymış görünür.
- Düz çıktı JSON satırlarında yalnızca zaman, seviye ve mesajı gösterir. İç içe nesneler tek alan olarak JSON biçiminde gösterilir. Mesaj alanı olmayan JSON
  olduğu gibi gösterilir.
- `i`, `ı`, `I`, `İ` eşliği yalnızca metin filtresinde geçerlidir, düzenli ifadede değil.
- Devam satırı girintisinden ve bilinen başlangıçlardan tanınır, bu yüzden girintisiz devam satırları ayrı kayıt
  kalır. Aynı kaynağa birden çok süreç iç içe yazıyorsa satır yanlış kayda eklenebilir.
- Alan kuralları ve sütunlar yalnızca JSON ve logfmt satırlarında çalışır. Çiftlerin arasında düz söz bulunan
  satırın (`INFO istek bitti status=500`) alanları okunmaz.
- Kalıplar yalnızca sayı, kimlik ve adres gibi değişen parçaları yok sayar, benzer anlamlı cümleleri birleştirmez.
- Uyarı bir masaüstü bildirimi göndermez.
- Sıkıştırılmış dosyalardan yalnızca gzip okunur, dosya bir kez okunur ve izlenmez.
- 16 KiB'den uzun satırlar kesilir ve `…` ile işaretlenir. Kesilen JSON düz metin olarak görünür.
- Rotasyondan 5 saniye sonra eski dosyaya yazılanlar gösterilmez.
- Satır sonu gelmemiş son parça, satır tamamlanınca gösterilir.
- Dosya iki okuma arasında kısaltılıp eski boyunu aşarsa kısaltma fark edilmez. 200 ms içinde art arda iki
  rotasyon olursa aradaki dosya atlanabilir.
- Yalnızca normal dosyalar ve stdin izlenir, adlandırılmış borular desteklenmez.
- "following" durumu komutun çalıştığını ya da dosyanın okunduğunu gösterir, uzaktaki sistemin sağlığını göstermez.
- Pencere listesinde satırlar sarılmaz, yana kaydırılır ve en çok 600 karakteri çizilir. Ayrıntılarda satır
  sarılır; çok uzun bir metnin ilk 200 satırı ya da 8000 karakteri ve ilk 100 alan görünür, kopyalama metnin
  tamamını alır. Terminal ekranında da satırlar
  listede yana kaydırılır, ayrıntı sayfasında sarılır.
- Seçilen zaman aralığı, saklanan filtrelere ve sonraki açılışa taşınmaz.
- Sistemin dosya seçme penceresi yoksa görünen satırlar çalışma dizinine yazılır, açılacak dosyanın yolu kutuya
  yazılır. Linux'taki sistem penceresi denenmedi, çünkü deneme ortamında yoktu.
- Pencereden açılan dosyalar sonraki açılışta hatırlanmaz. Açık bir kaynak listeden çıkarılamaz, gizlenebilir.
- Dosyayı uygulama simgesine sürüklemek desteklenmez.
- Pencereye kaynak eklenince uyarılar 2 saniye susar, çünkü o sırada dosyanın eski satırları okunur.
- Linux'ta `DISPLAY` ulaşılamayan bir ekranı gösteriyorsa anlaşılır bir hata yazılması beklenir. Bu kısım Mac'te
  yazıldı, Linux'ta henüz çalıştırılmadı.
- Duraklatılmışken de yeni satırlar toplanır. Bellek sınırı aşılınca ekrandaki en eski satırlar düşer, hepsi düşünce ekranda bir açıklama görünür;
  çok yoğun loglarda `--max-lines` değerini artırabilirsiniz.
- Komutlar terminale erişemez, bu yüzden `ssh` parola soramaz. Anahtarla giriş gerekir.
- `ssh` koptuğunda uzaktaki komutun kapanması karşı tarafa bağlıdır. Yeniden bağlanan komut eski satırları
  tekrar gösterebilir (`journalctl -n 0 -f` bunu önler).
- river-logs SIGKILL ile öldürülürse komutlarını kapatamaz. Kendi oturumunu açan alt süreçler de kapatılmaz.
  Windows'ta ikisini de sistem kapatır.
- Düz çıktıda okuyan taraf kapanırsa (`| head`), program bunu bir sonraki satırı yazarken fark eder.
- En çok 64 kaynak izlenir.

## Lisans

[Apache-2.0](LICENSE). Kullanılan açık kaynak yazılımların ve pencerenin simgelerinin lisansları
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Yazı tipi pakete konmaz, sistemdekiler kullanılır.
Sürüm notları [CHANGELOG.md](CHANGELOG.md), güvenlik bildirimi [SECURITY.md](SECURITY.md) dosyasındadır.
