<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="River Logs logosu">

<h1>River Logs</h1>

Birden çok log dosyasını ve komutu aynı anda izler, hepsini tek akışta birleştirir.

[Web sitesi](https://river-logs.nafru.com/) | [İndirme](https://github.com/0furkancolak/river-logs/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/0furkancolak/river-logs)](https://github.com/0furkancolak/river-logs/releases/latest)
[![CI](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="River Logs penceresi: solda kaynaklar, seviyeler ve arama, birleşik log tablosunun üstünde dakikadaki satır sayısının grafiği, altta seçili hatanın alanları. Loglar uydurmadır.">
</picture>

## Hangi sorunu çözer

Bir istek üç servisten geçer ve her biri ayrı dosyaya yazar. Üç terminal açıp saatleri gözle eşleştirirsiniz. Log döndürülünce ekran susar, kopan bir `ssh` bağlantısı da arada kaçan satırları söylemez.

River Logs dosyaları ve komutları birlikte okur, her satırda kaynağının adı bulunan tek bir akış gösterir. Akış seviyeye, metne veya `status=500` gibi bir alana göre süzülebilir. Terminalde, pencerede ve betikler için düz çıktı olarak çalışır.

## Özellikler

- **Dosya, boru ve komut.** Kaynaklar yerel dosyalar, standart girdi ve `ssh host journalctl -f` gibi komutlardır.
- **JSON ve logfmt.** JSON satırlarını ve `anahtar=değer` çiftlerini okur, alana göre süzer, alanları sütun olarak gösterir.
- **Süzgeçler.** Metin, düzenli ifade, seviye, alan değeri ve zaman aralığı kullanılabilir. Süzgeç adla saklanabilir.
- **Hata izi bölünmez.** Birbirine ait satırlar tek kayıt olur, aynı kalıptaki satırlar gruplanabilir.
- **Log döndürme ve kopan bağlantı.** Döndürülen ve kısaltılan dosyaları izlemeye devam eder, biten komutu yeniden başlatır.
- **Geliş veya zaman sırası.** `--sort` bütün kaynakların satırlarını zaman damgasına göre sıralar.
- **Renklendirme ve uyarı.** Bir metin renklendirilebilir veya yeni bir satırda geçince uyarı alınabilir.
- **Sıkıştırılmış loglar.** `.gz` olarak paketlenmiş eski dosyalar da okunur.

## Kurulum

**macOS** (13 veya üstü, Apple Silicon ve Intel) için [Homebrew](https://brew.sh) kullanılabilir. Terminal komutu da uygulamayla birlikte kurulur:

```sh
brew install --cask 0furkancolak/tap/river-logs
```

**Windows** (x86_64) için [Scoop](https://scoop.sh) kullanılabilir:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install river-logs
```

**Kurulum dosyaları** [son sürümün sayfasındadır](https://github.com/0furkancolak/river-logs/releases/latest): macOS için `.dmg`, Windows için `setup.exe`, Debian ve Ubuntu için `.deb` (x86_64). Diğer Linux dağıtımları için `.tar.gz` ve `SHA256SUMS` da aynı sayfadadır. Mac paketi imzalıdır ve Apple onaylıdır. Windows dosyaları imzasızdır, bu yüzden elle indirdiğiniz kopyayı açarken Windows uyarı gösterir.

**Kaynaktan** kurmak için Rust 1.101 veya üstü gerekir:

```sh
git clone https://github.com/0furkancolak/river-logs
cd river-logs
cargo install --path . --locked                  # yalnızca terminal
cargo install --path . --locked --features gui   # pencereyle birlikte
```

Linux'ta pencereyi derlemek için `libxkbcommon-x11-dev`, `libwayland-dev` ve `libfontconfig-dev` paketleri gerekir.

## Hızlı başlangıç

```sh
river-logs api.log worker.log                              # iki dosyayı izler
river-logs app.log --level warn --filter timeout           # seviyeye ve metne göre
river-logs api.log --where status=500 --columns status,duration_ms
kubectl logs -f pod/api | river-logs - app.log             # boru ve dosya birlikte
river-logs --gui --config kaynaklar.toml                   # pencere, kaynaklar dosyadan
```

Komutlar bir TOML dosyasında tanımlanır. Biten komutu River Logs yeniden başlatır:

```toml
[[source]]
name = "worker"
file = "worker.log"

[[source]]
name = "api"
command = ["ssh", "-o", "BatchMode=yes", "host", "journalctl", "-f", "-n", "50"]

[[alert]]
pattern = "payment failed"
```

Kaynak verilmezse `river-logs --gui` hangi dosyaların açılacağını sorar. En çok işe yarayan tuşlar:

| Pencere | Terminal | İşlevi |
| --- | --- | --- |
| `Boşluk` | `Boşluk` | Duraklatır, yeniden basınca en yeni satıra döner |
| `Cmd+F` | `/` | Metin süzgecini düzenler |
| `E`, `Shift+E` | `e`, `E` | Sonraki ve önceki hata |
| `Cmd+G` | `g` | Aynı kalıptaki satırları gruplar |
| `Cmd+Shift+T` | `o` | Geliş sırası ile zaman sırası arasında geçer |
| `Enter` | `j` veya `k`, ardından `Enter` | Satırın ayrıntılarını gösterir |

Linux ve Windows'ta `Cmd` yerine `Ctrl` kullanılır. Terminalde `?` bütün tuşları listeler.

## Sınırlar

- Satırlar `--sort` verilmedikçe geliş sırasıyla birleşir. `--sort` terminal ekranında ve pencerede çalışır, düz çıktıda çalışmaz.
- Saat dilimi yazmayan zaman damgaları UTC sayılır. Yerel saatle yazan bir kaynak ötekilerin yanında kaymış görünür.
- Komutların terminali yoktur, bu yüzden `ssh` parola soramaz. Anahtarla giriş gerekir.
- Windows'ta testler GitHub'ın Windows Server 2022 makinesinde koşar, pencerenin ekran görüntüsüne de orada bakıldı. Orada elle kullanan olmadı. Dosya seçme penceresi, pano ve `ssh` kaynakları orada denenmedi.
- Pencerenin bugünkü hâli Linux'ta henüz çalıştırılmadı, yalnızca önceki hâli X11 üzerinde denendi. Wayland denenmedi.
- macOS'ta Apple M4 ve macOS 27.3 ile denendi. Mac paketinin Intel bölümü yalnızca Rosetta ile açılıp sürümüne bakılarak denendi, gerçek bir Intel Mac'te kullanılmadı. `ssh` kaynakları, sistem penceresinden dosya seçme ve VoiceOver denenmedi.
- En çok 64 kaynak izlenir, satırlar 16 KiB'tan sonra kesilir.

[Listenin tamamı](docs/usage.tr.md#sınırlar) ayrıntılı başvurudadır.

## Belgeler

- [Ayrıntılı başvuru](docs/usage.tr.md): bütün seçenekler ve tuşlar, nasıl çalıştığı, nasıl denendiği, sınırların tamamı
- [Değişiklikler](CHANGELOG.md)
- `river-logs --help` seçenekleri terminalde gösterir (İngilizce)

## Katkı

Hataları ve önerilerinizi [issue](https://github.com/0furkancolak/river-logs/issues) olarak yazabilirsiniz. Pull request göndermeden önce testler `cargo test --locked` ile çalıştırılabilir. Pencerenin testleri için komuta `--features gui` eklenir. Güvenlik sorunları herkese açık yazılmadan, [SECURITY.md](SECURITY.md) dosyasında anlatıldığı gibi özel olarak bildirilebilir. Diğer konular için [Nafru iletişim sayfası](https://nafru.com/tr/iletisim) kullanılabilir.

## Destek

River Logs size zaman kazandırıyorsa geliştirilmesine [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz. Destek olsanız da olmasanız da bütün özellikler ücretsiz kalır.

## Lisans

[Apache-2.0](LICENSE). Üçüncü taraf yazılımların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. [Nafru](https://nafru.com/tr) tarafından geliştirilir.
