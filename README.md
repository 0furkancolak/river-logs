# river-logs

Birden çok log dosyasını ve komutun çıktısını aynı anda izler, hepsini tek ekranda birleştirir.

- Kaynaklar yerel dosyalar ve `ssh host journalctl -f` gibi komutlardır.
- JSON satırlarını tanır; zamanı, seviyeyi ve mesajı gösterir. Diğer satırlar olduğu gibi kalır.
- Metne ve seviyeye göre filtreler, duraklatır, geriye kaydırır.
- Log rotasyonunda ve dosya kısaltıldığında izlemeye devam eder.
- Kopan komutu 1, 2, 4 ... en çok 60 saniye arayla yeniden başlatır.
- Terminal yoksa satırları düz metin olarak yazar.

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

### Seçenekler

Uzun seçeneklerin değerini boşlukla ya da `=` ile verebilirsiniz (`--level warn`, `--level=warn`).

| Seçenek | Anlamı |
| --- | --- |
| `-c`, `--config DOSYA` | Kaynakları tanımlayan TOML dosyası |
| `-f`, `--filter METİN` | Yalnızca metni içeren satırlar, büyük küçük harf ayrımı yoktur (`i`, `ı`, `I`, `İ` eş sayılır) |
| `-l`, `--level SEVİYE` | En düşük seviye: `trace`, `debug`, `info`, `warn`, `error`, `fatal` |
| `-n`, `--lines SAYI` | Başlangıçta her dosyanın sonundan gösterilecek satır sayısı, varsayılan 100 |
| `--max-lines SAYI` | Ekranın bellekte tuttuğu satır sayısı, varsayılan 10000, en çok 100000 |
| `--plain` | Terminal olsa da düz çıktı |

### Tuşlar

| Tuş | İşlevi |
| --- | --- |
| `Boşluk` | Duraklatır, yeniden basınca en yeni satıra döner. `+N new`, bu sırada gelen ve filtreye uyan satırların sayısıdır |
| `/` | Metin filtresini düzenler. `Enter` uygular, `Esc` vazgeçer |
| `Esc` | Metin filtresini temizler |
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
- **Seviye filtresi:** Düz satırlarda ilk 16 kelimede büyük harfle yazılmış seviye adı aranır. Filtre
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

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme Linux'ta yapıldı. Kod Apple Silicon hedefi için `cargo clippy` ile
  hatasız denetlendi, ancak orada çalıştırılmadı.
- Satırlar geliş sırasıyla birleşir, zaman damgasına göre sıralanmaz.
- JSON satırlarında yalnızca zaman, seviye ve mesaj gösterilir. Diğer alanlar gösterilmez ve metin
  filtresi onlarda arama yapmaz. Mesaj alanı olmayan JSON olduğu gibi gösterilir.
- Çok satırlı kayıtlar (örneğin hata izi) ayrı satırlar sayılır. Seviye filtresi açıkken devam satırları
  gizlenir. `level=warn` gibi küçük harfli düz metin seviyeleri tanınmaz.
- 16 KiB'den uzun satırlar kesilir ve `…` ile işaretlenir. Kesilen JSON düz metin olarak görünür.
- Rotasyondan 5 saniye sonra eski dosyaya yazılanlar gösterilmez.
- Satır sonu gelmemiş son parça, satır tamamlanınca gösterilir.
- Dosya iki okuma arasında kısaltılıp eski boyunu aşarsa kısaltma fark edilmez. 200 ms içinde art arda iki
  rotasyon olursa aradaki dosya atlanabilir.
- Yalnızca normal dosyalar izlenir; stdin ve adlandırılmış borular desteklenmez.
- Duraklatılmışken de yeni satırlar toplanır. Bellek sınırı aşılınca ekrandaki en eski satırlar düşer, hepsi düşünce ekranda bir açıklama görünür;
  çok yoğun loglarda `--max-lines` değerini artırabilirsiniz.
- Komutlar terminale erişemez, bu yüzden `ssh` parola soramaz. Anahtarla giriş gerekir.
- `ssh` koptuğunda uzaktaki komutun kapanması karşı tarafa bağlıdır. Yeniden bağlanan komut eski satırları
  tekrar gösterebilir (`journalctl -n 0 -f` bunu önler).
- river-logs SIGKILL ile öldürülürse komutlarını kapatamaz. Kendi oturumunu açan alt süreçler de kapatılmaz.
- Düz çıktıda okuyan taraf kapanırsa (`| head`), program bunu bir sonraki satırı yazarken fark eder.
- En çok 64 kaynak izlenir. Windows desteklenmez.
