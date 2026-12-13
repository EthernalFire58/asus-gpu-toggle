# asus-gpu-toggle

[English](README.md)

ASUS dizüstü bilgisayarını tek tuşla **Eco** (harici ekran kartı kapalı) ile **Standart** (açık) mod arasında geçirir ve sonucu ekranda gösterir. Windows için; [Linux](#linux) sürümü deneyseldir.

![Bildirimler: Eco, Standart, GPU kullanımda](docs/notices.tr.png)

Bunu Armoury Crate de yapar, ama önce onu açıp menülerde gezmen gerekir. Bu ise 1 MB'lık bir program: tuşa basınca açılır, geçişi yapar, bildirimi gösterir ve kapanır. Arka planda bir şey bırakmaz, yönetici izni istemez, ASUS servislerine dokunmaz.

## Benim bilgisayarımda çalışır mı?

Harici ekran kartı olan ve donanım yazılımında ASUS'un Eco anahtarı bulunan ASUS dizüstülerde çalışması beklenir; MUX anahtarı olması şart değildir. Program neyin var olduğunu donanım yazılımına sorar, bildiği bir anahtar bulamazsa durur.

| Seri | Durum |
| --- | --- |
| ROG Strix G16 G614JZ (2023, RTX 4080) | Denendi |
| Diğer ROG ve TUF modelleri | Aynı aygıt adreslerini kullanır, denenmedi |
| Vivobook, Zenbook, ProArt, ExpertBook | Bu ailenin G-Helper'dan alınan adreslerini kullanır, denenmedi |
| Harici ekran kartı olmayan modeller | Desteklenmiyor |

Hiçbir şeyi değiştirmeden kendi bilgisayarını kontrol etmek için PowerShell'de şunu çalıştır:

```powershell
.\asus-gpu-toggle.exe --status | Out-String
```

Tablo büyüsün diye bu çıktıyı ve geçişin çalışıp çalışmadığını [Issues](https://github.com/EthernalFire58/asus-gpu-toggle/issues) sayfasına yazabilirsin.

Windows'ta 64 bit Windows 10 veya 11 ile ASUS System Control Interface gerekir. Bu sürücü Armoury Crate ve MyASUS ile birlikte gelir. Tablo Windows içindir, Linux'taki durum [aşağıda](#linux).

## Kurulum

1. [Releases](https://github.com/EthernalFire58/asus-gpu-toggle/releases/latest) sayfasından Windows zip dosyasını indirip çıkar.
2. O klasörde şunu çalıştır:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```

Programın kod imzası yok, bu yüzden Windows uyarı gösterebilir. Zip dosyasının SHA-256 değeri sürüm sayfasında yazıyor. İstersen programı [kendin derleyebilirsin](#derleme).

## Tuş atama

**Armoury Crate ile bir ROG tuşu (M1-M5)**

1. Armoury Crate'te **Sistem Ayarları > Özelleştirilebilir kısayol tuşları** sayfasını aç.
2. İstediğin tuşun listesinde en alttaki **Hızlı başlatma uygulaması** başlığına in.
3. **Bağlanacak Uygulamaları Seçin**'e tıklayıp **GPU Toggle**'ı seç. Dosya sorarsa `%LOCALAPPDATA%\Programs\asus-gpu-toggle\asus-gpu-toggle.exe` dosyasını göster.

"Hiçbir şey yapma" seçeneğini kullanma: o zaman tuş hiç sinyal göndermez.

**Herhangi bir klavye kısayolu**

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Hotkey Ctrl+Alt+G
```

## Ne zaman geçiş yapmaz?

Eco'ya geçmek harici ekran kartının elektriğini keser. Bu yüzden önce şunlara bakılır:

- **Ekran kartını kullanan program varsa:** Birinin adını gösterir ve 6 saniye içinde tekrar basmanı ister.
- **Neyin kullandığı anlaşılamıyorsa:** Yine ikinci basışı ister. AMD ekran kartlarında durum budur, çünkü kontrol NVIDIA'nın `nvidia-smi` aracıyla yapılıyor.
- **Harici karta bağlı ekran varsa veya XG Mobile açıksa:** Geçmez.
- **Ultimate mod açıksa:** Geçmez. Ultimate'tan çıkmak yeniden başlatma gerektirir, bunu Armoury Crate'ten yap.

Program yalnızca Eco anahtarına yazar, MUX ayarını hiç değiştirmez.

## Komutlar

| Komut | Ne yapar |
| --- | --- |
| `asus-gpu-toggle` | Diğer moda geçer |
| `--eco`, `--standard` | O moda geçer |
| `--status` | Algılananları yazar |
| `--preview eco`, `standard` veya `warning` | Geçiş yapmadan bildirimi gösterir |
| `--add-shortcut`, `--remove-shortcut` | Windows: Armoury Crate'in ihtiyaç duyduğu Başlat menüsü girdisi. `install.ps1` bunu senin yerine ekler |

## Ayarlar

İsteğe bağlı. Windows'ta `%LOCALAPPDATA%\asus-gpu-toggle\config.ini` dosyasını oluştur:

```ini
; en veya tr. Yazmazsan Windows'un bölge ayarı kullanılır.
language = tr
; auto: ekran kartı kullanımdaysa veya bilinmiyorsa sorar. always: hep, never: hiç
confirm = auto
; bottom (alt), center (orta), top (üst)
position = bottom
; bildirimin ekranda kalma süresi, 500-10000
duration_ms = 2000
```

Günlük aynı klasördeki `log.txt` dosyasındadır.

## Linux

> **Deneysel.** İlk geçişten önce çalışmalarını kaydet ve [sonucu bildir](https://github.com/EthernalFire58/asus-gpu-toggle/issues/new/choose).

| Bilgisayar | Sistem | Sürücü | Sonuç |
| --- | --- | --- | --- |
| ROG Strix G16 G614JZ (RTX 4080) | CachyOS, çekirdek 7.1, Wayland üzerinde KDE Plasma | nouveau | Standart'a geçiş masaüstü açıkken çalışıyor. Eco'ya geçiş masaüstü kapalıyken çalışıyor, açıkken kartı KDE tutuyor |
| Herhangi biri | Herhangi biri | NVIDIA'nın kendi sürücüsü | Yalnızca taklit edilmiş bir bilgisayarda denendi |

Çekirdekteki ASUS sürücülerinin sunduğu anahtarı kullanır (`asus-armoury`, eski çekirdeklerde `asus-nb-wmi`). Bu yüzden systemd kullanan her dağıtımda çalışması beklenir. Ayrıca çoğu masaüstünde hazır gelen `pkexec` (polkit) ve `notify-send` (libnotify) gerekir.

```sh
tar xf asus-gpu-toggle-*-linux-x64.tar.gz
cd asus-gpu-toggle
sudo ./install.sh
```

Kurulum ne bulduğunu yazar. `supported: yes`, çekirdeğinin bu anahtarı sunduğu anlamına gelir.

**Tuş.** Linux, M3'ü "mikrofonu kapat" tuşu olarak tanır. KDE Plasma'da kurulum sana ne istediğini sorar:

- **M3:** Enter'a bas. Kurulum tuşu mikrofondan alıp bu programa verir. Meta + Ses Kapatma yine mikrofonu kapatır.
- **Başka bir tuş:** Yaz, örneğin `Meta+G`. Başka bir şeyin kullandığı tuşu almaz.
- **Elle:** `n` yaz, sonra Sistem Ayarları'ndan `/usr/local/bin/asus-gpu-toggle` komutu için kısayolu kendin ekle.

Sonradan değiştirmek için `asus-gpu-toggle --setup-key` çalıştır. `asus-gpu-toggle --unbind-key`, M3'ü mikrofona geri verir. Diğer masaüstlerinde kısayolu elle ekle.

Denemeye yardım etmek istersen bunun yerine [`scripts/test-linux.sh`](scripts/test-linux.sh) betiğini çalıştır. Programı kurar, iki yönde de geçiş yapar ve seri numarası içermeyen bir rapor yazar. Raporu bir issue'ya ekleyebilirsin:

```sh
curl -fLO https://raw.githubusercontent.com/EthernalFire58/asus-gpu-toggle/main/scripts/test-linux.sh
bash test-linux.sh
```

Windows'tan farkları:

- Kartın elektriği kesilmeden önce ekran kartı sürücüsünün boşaltılması gerekir, bu da ancak kartı hiçbir şey kullanmıyorken olur. Program hiçbir şeyi senin yerine kapatmaz. Kartı kullananları gösterir, ikinci basışta geçişi yeniden başlatmaya bırakır.
- KDE tüm ekran kartlarını açık tutar. Harici kartı başka bir şey kullanmıyorsa program KDE'ye kartın çıkarıldığını söyler, KDE de programların açık kalırken kartı bırakır. **Bu yöntem yeni ve gerçek bir masaüstünde henüz denenmedi**, önce çalışmalarını kaydet. KDE kartı bırakmazsa hiçbir şey değişmez.
- Bu yetmezse `asus-gpu-toggle --eco-now` masaüstünü kapatır, geçişi yapar ve yeniden başlatmadan masaüstünü geri açar. Açık programların hepsi kapanacağı için önce sorar. Tuşa ikinci kez basmak ise geçişi bir sonraki yeniden başlatmaya bırakır.
- Bilgisayarın başında oturum açmış kişi parola girmeden geçiş yapabilir. [Polkit kuralı](packaging/linux/io.github.ethernalfire58.asus-gpu-toggle.policy) yalnızca bu programı kapsar.
- `supergfxd` ile birlikte çalışmaz. Zaten [supergfxctl](https://gitlab.com/asus-linux/supergfxctl) kullanıyorsan buna ihtiyacın yok.

Ayarlar `~/.config/asus-gpu-toggle/config.ini`, günlük `~/.local/state/asus-gpu-toggle/log.txt` dosyasındadır. Kaldırmak için `sudo ./install.sh --uninstall` çalıştır.

## Bilinen sınırlar

Windows'ta:


- Özel tam ekran çalışan oyunların üstünde bildirim görünmez.
- Armoury Crate yeniden açılana kadar eski modu gösterebilir, yeniden başlatmadan sonra kendi modunu uygulayabilir.
- Bazı modellerde harici ekran kartı Eco'dan sonra düzgün geri gelmeyebilir. G-Helper'da bunların birkaçı için çözüm var, bu programda yok. Bilgisayarı yeniden başlatmak genellikle düzeltir.

## Derleme

[Rust](https://rustup.rs) 1.89 veya üstü ve Visual Studio C++ derleme araçlarıyla:

```powershell
cargo test
cargo build --release
```

Linux'ta yalnızca Rust yeterli. `python scripts/package.py linux` Linux arşivini Windows'ta da oluşturur.

`unsafe`, [`src/windows/driver.rs`](src/windows/driver.rs) içindeki tek çağrı dışında tüm projede yasak: Windows'un `DeviceIoControl` çağrısının güvenli bir karşılığı yok.

Yeni dil eklemek için [`src/text.rs`](src/text.rs) dosyasına bir `Text` ekle.

## Teşekkür ve lisans

Donanım adresleri ve serilerin nasıl davrandığı bilgisi, seerge'nin [G-Helper](https://github.com/seerge/g-helper) projesinden geliyor. Linux'taki güvenli işlem sırası, asus-linux ekibinin [supergfxctl](https://gitlab.com/asus-linux/supergfxctl) projesini izliyor. Fan, güç sınırı ve aydınlatma ayarı da istiyorsan G-Helper'ı kullan.

G-Helper ile uyumlu olarak [GPL-3.0-or-later](LICENSE). Garanti verilmez: Program bir donanım yazılımı ayarını değiştirir, kullanım sorumluluğu sana aittir.

Bu projenin ASUS ile bağı yoktur. ASUS, ROG, TUF ve Armoury Crate, ASUSTeK Computer Inc. şirketinin ticari markalarıdır.
