# river-logs

Birden çok log dosyasını ve komutun çıktısını aynı anda izler, hepsini tek ekranda birleştirir.

- Kaynaklar yerel dosyalar ve `ssh host journalctl -f` gibi komutlardır.
- JSON satırlarını tanır; zamanı, seviyeyi ve mesajı gösterir. Diğer satırlar olduğu gibi kalır.
- Metne, düzenli ifadeye ve seviyeye göre filtreler, istenmeyen satırları gizler, duraklatır, geriye kaydırır.
- Başka bir komutun çıktısını borudan okur (`komut | river-logs -`).
- İsterseniz terminal yerine pencerede çalışır.
- Log rotasyonunda ve dosya kısaltıldığında izlemeye devam eder.
- Kopan komutu 1, 2, 4 ... en çok 60 saniye arayla yeniden başlatır.
- Terminal yoksa satırları düz metin olarak yazar.

![river-logs penceresi açık temada, uydurma örnek loglarla](docs/ekran.png)

Koyu tema: [docs/ekran-koyu.png](docs/ekran-koyu.png)

## Çalıştırma

Rust'ın güncel kararlı sürümü yeterlidir.

```sh
cargo build --release
./target/release/river-logs /var/log/syslog uygulama.log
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

`grep` boruya yazarken çıktısını biriktirir; `--line-buffered` her satırı hemen göndermesini sağlar.

```sh
river-logs --config kaynaklar.toml
river-logs --config kaynaklar.toml baska.log --level warn --filter timeout
river-logs --plain uygulama.log | grep odeme
kubectl logs -f pod/api | river-logs - uygulama.log
river-logs uygulama.log --regex --filter 'timeout|refused' --exclude 'health(check|z)'
river-logs api.log --fields --filter status=500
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

Pencere çok sayıda ek bağımlılık getirdiği için ayrı bir özelliktir ve Rust 1.101 ya da daha yenisini ister:

```sh
cargo install --path . --features gui
river-logs --gui --config kaynaklar.toml
```

Linux'ta derlemek için `libxkbcommon-x11-dev`, `libwayland-dev` ve `libfontconfig-dev`, çalıştırmak için bir Vulkan sürücüsü
(`mesa-vulkan-drivers`) gerekir. macOS'ta Xcode komut satırı araçları yeterli olmalıdır, ancak bu denenmedi.

- Üstte arama, canlı izleme düğmesi, seviye düğmeleri, hariç tutma kutusu, düzenli ifade ve JSON alanı
  düğmeleri bulunur. Aranan metin satırlarda işaretlenir. Seviye düğmesindeki sayı, bellekteki o seviyeden
  satırların sayısıdır; düğme o seviyeyi ve daha ağır olanları gösterir.
- Solda kaynaklar durumları ve bellekteki satır sayılarıyla durur. Anahtarla satırları gizlenir ve geri gelir.
- Bir satıra tıklayınca akış duraklar ve satırın tamamı bütün JSON alanlarıyla sağda açılır. Bir alana
  tıklayınca değeri panoya kopyalanır.
- Dar pencerede ayrıntılar alta iner, kaynaklar gizlenir ve sol üstteki düğmeyle açılır.
- Sürükleyerek ya da `Shift` ile tıklayarak birden çok satır seçebilirsiniz.
- Tema sistem ayarını izler, üstteki düğmeyle değiştirilebilir. Seçim, sistem ayarı değişince ya da
  program kapanınca unutulur.

| Tuş (macOS'ta `Ctrl` yerine `Cmd`) | İşlevi |
| --- | --- |
| `↑` `↓` `PageUp` `PageDown` `Home` | Seçimi taşır. `Shift` ile `↑` `↓` seçimi genişletir |
| `End` | Seçimi kaldırır, en yeni satıra döner |
| `Boşluk`, `Ctrl-P` | Duraklatır, yeniden basınca en yeni satıra döner |
| `Enter` | Ayrıntıları açar ve kapatır |
| `Ctrl-A`, `Ctrl-C` | Tüm satırları seçer, seçili satırları kopyalar |
| `Ctrl-B` | Kaynakları gösterir ve gizler |
| `Ctrl-F`, `Ctrl-Shift-F` | Arama ve hariç tutma kutusuna geçer |
| `Esc` | Kutudan listeye döner, sonra ayrıntıları kapatır, sonra seçimi kaldırır |
| `Ctrl-W`, `Ctrl-Q` | Çıkar. Pencereyi kapatmak da programı bitirir |

### Seçenekler

Uzun seçeneklerin değerini boşlukla ya da `=` ile verebilirsiniz (`--level warn`, `--level=warn`).

| Seçenek | Anlamı |
| --- | --- |
| `-c`, `--config DOSYA` | Kaynakları tanımlayan TOML dosyası |
| `-f`, `--filter METİN` | Yalnızca metni içeren satırlar, büyük küçük harf ayrımı yoktur (`i`, `ı`, `I`, `İ` eş sayılır) |
| `-x`, `--exclude METİN` | Metni içeren satırları gizler |
| `-r`, `--regex` | İki metni de düzenli ifade olarak okur |
| `--fields` | İki metni JSON satırlarının bütün alanlarında da arar. Alanlar `ad=değer` biçimindedir (`status=500`) |
| `-l`, `--level SEVİYE` | En düşük seviye: `trace`, `debug`, `info`, `warn`, `error`, `fatal` |
| `-n`, `--lines SAYI` | Başlangıçta her dosyanın sonundan gösterilecek satır sayısı, varsayılan 100 |
| `--max-lines SAYI` | Ekranın bellekte tuttuğu satır sayısı, varsayılan 10000, en çok 100000 |
| `--plain` | Terminal olsa da düz çıktı |
| `--gui` | Pencere açar, `gui` özelliğiyle derlenmiş olmalıdır |
| `-` | Dosya adı yerine: stdin'i kaynak olarak okur. Adı `-` olan dosya için `./-` yazabilirsiniz |

### Terminal ekranının tuşları

| Tuş | İşlevi |
| --- | --- |
| `Boşluk` | Duraklatır, yeniden basınca en yeni satıra döner. `+N new`, bu sırada gelen ve filtreye uyan satırların sayısıdır |
| `/` | Metin filtresini düzenler. `Enter` uygular, `Esc` vazgeçer |
| `x` | Hariç tutulacak metni düzenler |
| `r` | Düzenli ifadeyi açar ve kapatır |
| `f` | JSON alanlarında aramayı açar ve kapatır |
| `Esc` | Filtreyi ve hariç tutulan metni temizler |
| `l` | Sonraki en düşük seviyeye geçer, sondan sonra hepsini gösterir |
| `↑` `↓` `PageUp` `PageDown` `Home` `End` | Kaydırır. Yukarı kaydırmak duraklatır, en alta inmek devam ettirir |
| `←` `→` | Yana kaydırır, görünen en uzun satırın sonunda durur |
| `q`, `Ctrl-C` | Çıkar |

## Nasıl çalışır

- **Kaynaklar:** Her kaynağın kendi iş parçacığı vardır. Hepsi 1024 satırlık tek bir kanala yazar.
  Kanal dolarsa kaynaklar bekler, bellek büyümez.
- **Dosyalar:** Dosya 200 ms'de bir okunur. Yoldaki dosyanın kimliği (inode) değiştiyse yenisine geçilir,
  eskisi 5 saniye daha okunur. Yeni dosya boşken yalnızca eskisi izlenir, çünkü yazan program henüz
  eskisine yazıyor olabilir. Dosya okunan yerden kısaysa baştan okunur.
- **Komutlar:** Her komut kendi oturumunda başlar. Çıkışta tüm süreç grubuna SIGTERM, 1 saniye sonra
  gerekirse SIGKILL gönderilir. 30 saniyeden uzun çalışan komutun bekleme süresi 1 saniyeye döner.
- **JSON:** Zaman için `time`, `timestamp`, `@timestamp`, `ts`; seviye için `level`, `severity`, `lvl`,
  `levelname`; mesaj için `message`, `msg`, `fields.message` alanlarına bakılır. Sayısal zaman UTC'ye
  çevrilir. pino ve bunyan'ın sayısal seviyeleri tanınır. `critical`, `alert`, `emergency` gibi ağır
  seviyeler `FATAL` sayılır. Tanınmayan seviye yazıldığı gibi gösterilir.
- **Filtre:** Düzenli ifadelerde de büyük küçük harf ayrımı yoktur. Bozuk ifade açılışta hata verir; ekranda
  ve pencerede neden gösterilir, son geçerli filtre kalır. İfadenin derlenmiş boyutu 4 MiB ile sınırlıdır.
- **Pencere:** Bileşenler `gpui-component`, simgeler Lucide (ISC lisansı) setindendir. Terminal ekranıyla aynı satır deposunu ve filtreyi kullanır. Yalnızca görünen satırlar
  çizilir. Filtre değişince eski satırlar arka planda taranır, pencere bu sırada yanıt vermeye devam eder.
- **Seviye filtresi:** Düz satırlarda önce `level=warn`, `lvl: error` gibi bir alan (harf büyüklüğü fark
  etmez), sonra ilk 16 kelimede büyük harfle yazılmış seviye adı aranır. Filtre
  açıkken seviyesi bilinmeyen satırlar gizlenir. Bildirimler her zaman görünür.
- **Temizlik:** Terminal kontrol dizileri silinir, JSON içinde `\u001b` diye gizlenenler de buna dahildir.
  Sekme dört boşluk olur. Kapanmamış bir dizinin metni görünür kalır.
- **Kapanış:** Terminal kapanırsa ya da SIGTERM, SIGINT, SIGHUP gelirse program komutlarıyla birlikte kapanır.

Kontroller:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Pencere için `--features gui` eklenir. Gerçekten pencere açan test ekran gerektirir ve varsayılanda atlanır:

```sh
xvfb-run -a cargo test --locked --features gui -- --include-ignored
```

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme Linux'ta yapıldı. Kod Apple Silicon hedefi için `cargo clippy` ile
  hatasız denetlendi (pencere için `cargo check`), ancak orada çalıştırılmadı. Pencere de yalnızca Linux'ta (X11, Xvfb) denendi; Mac'te
  görünümü, `Cmd` tuşları, menüsü ve kapanışı denenmedi. Wayland denenmedi.
- Satırlar geliş sırasıyla birleşir, zaman damgasına göre sıralanmaz.
- Terminal ekranı ve düz çıktı JSON satırlarında yalnızca zaman, seviye ve mesajı gösterir; bütün alanlar
  pencerede görünür. İç içe nesneler tek alan olarak JSON biçiminde gösterilir. Mesaj alanı olmayan JSON
  olduğu gibi gösterilir.
- `i`, `ı`, `I`, `İ` eşliği yalnızca metin filtresinde geçerlidir, düzenli ifadede değil.
- Çok satırlı kayıtlar (örneğin hata izi) ayrı satırlar sayılır. Seviye filtresi açıkken devam satırları
  gizlenir. Yanında `level` gibi bir ad olmayan küçük harfli seviyeler (`warn: ...`) tanınmaz.
- 16 KiB'den uzun satırlar kesilir ve `…` ile işaretlenir. Kesilen JSON düz metin olarak görünür.
- Rotasyondan 5 saniye sonra eski dosyaya yazılanlar gösterilmez.
- Satır sonu gelmemiş son parça, satır tamamlanınca gösterilir.
- Dosya iki okuma arasında kısaltılıp eski boyunu aşarsa kısaltma fark edilmez. 200 ms içinde art arda iki
  rotasyon olursa aradaki dosya atlanabilir.
- Yalnızca normal dosyalar ve stdin izlenir, adlandırılmış borular desteklenmez.
- Pencerede saat yalnızca JSON satırlarında ayrı sütundadır, düz satırlarda metnin içinde kalır. "Following"
  durumu komutun çalıştığını ya da dosyanın okunduğunu gösterir, uzaktaki sistemin sağlığını göstermez.
- Pencere listesinde satırların ilk 600 karakteri çizilir, sığmayan kısım ayrıntılarda görünür. Pencerede
  yana kaydırma yoktur. Pencerenin boyu ve filtreleri sonraki açılışa taşınmaz.
- Linux'ta `DISPLAY` ulaşılamayan bir ekranı gösteriyorsa pencere anlaşılır bir hata yerine panik iletisiyle kapanır.
- Duraklatılmışken de yeni satırlar toplanır. Bellek sınırı aşılınca ekrandaki en eski satırlar düşer, hepsi düşünce ekranda bir açıklama görünür;
  çok yoğun loglarda `--max-lines` değerini artırabilirsiniz.
- Komutlar terminale erişemez, bu yüzden `ssh` parola soramaz. Anahtarla giriş gerekir.
- `ssh` koptuğunda uzaktaki komutun kapanması karşı tarafa bağlıdır. Yeniden bağlanan komut eski satırları
  tekrar gösterebilir (`journalctl -n 0 -f` bunu önler).
- river-logs SIGKILL ile öldürülürse komutlarını kapatamaz. Kendi oturumunu açan alt süreçler de kapatılmaz.
- Düz çıktıda okuyan taraf kapanırsa (`| head`), program bunu bir sonraki satırı yazarken fark eder.
- En çok 64 kaynak izlenir. Windows desteklenmez.
