# asus-gpu-toggle

[English](README.md)

ASUS dizüstü bilgisayarını tek tuşla **Eco** (harici ekran kartı kapalı) ile **Standart** (açık) mod arasında geçirir ve sonucu ekranda gösterir.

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

64 bit Windows 10 veya 11 ile ASUS System Control Interface gerekir. Bu sürücü Armoury Crate ve MyASUS ile birlikte gelir.

## Kurulum

1. [Releases](https://github.com/EthernalFire58/asus-gpu-toggle/releases/latest) sayfasından zip dosyasını indirip çıkar.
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

## Ayarlar

İsteğe bağlı. `%LOCALAPPDATA%\asus-gpu-toggle\config.ini` dosyasını oluştur:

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

## Bilinen sınırlar

- Özel tam ekran çalışan oyunların üstünde bildirim görünmez.
- Armoury Crate yeniden açılana kadar eski modu gösterebilir, yeniden başlatmadan sonra kendi modunu uygulayabilir.
- Bazı modellerde harici ekran kartı Eco'dan sonra düzgün geri gelmeyebilir. G-Helper'da bunların birkaçı için çözüm var, bu programda yok. Bilgisayarı yeniden başlatmak genellikle düzeltir.

## Derleme

[Rust](https://rustup.rs) 1.89 veya üstü ve Visual Studio C++ derleme araçlarıyla:

```powershell
cargo test
cargo build --release
```

`unsafe`, [`src/driver.rs`](src/driver.rs) içindeki tek çağrı dışında tüm projede yasak: Windows'un `DeviceIoControl` çağrısının güvenli bir karşılığı yok.

Yeni dil eklemek için [`src/text.rs`](src/text.rs) dosyasına bir `Text` ekle.

## Teşekkür ve lisans

Donanım adresleri ve serilerin nasıl davrandığı bilgisi, seerge'nin [G-Helper](https://github.com/seerge/g-helper) projesinden geliyor. Fan, güç sınırı ve aydınlatma ayarı da istiyorsan G-Helper'ı kullan.

G-Helper ile uyumlu olarak [GPL-3.0-or-later](LICENSE). Garanti verilmez: Program bir donanım yazılımı ayarını değiştirir, kullanım sorumluluğu sana aittir.

Bu projenin ASUS ile bağı yoktur. ASUS, ROG, TUF ve Armoury Crate, ASUSTeK Computer Inc. şirketinin ticari markalarıdır.
