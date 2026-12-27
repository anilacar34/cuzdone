<p align="center"><img src="app/cuzdone.svg" width="96" alt=""></p>
<h1 align="center">Cuzdone</h1>
<p align="center"><b>Her harcama, tamam.</b><br>Masaüstün için sade bir aylık harcama tablosu.</p>
<p align="center"><a href="https://cuzdone.onlinecs.org">Site</a> · <a href="README.md">English</a></p>

![Lila temayla Cuzdone](site/img/tr/lila.webp)

Cuzdone, aylık harcamalarını yazdığın bir tablo. Taksitler ve abonelikler sonraki aylara kendiliğinden gelir, sen yalnızca yeni olanı yazarsın. Adı *cüzdan* ile İngilizce *done* (tamam) kelimelerinden geliyor.

## Özellikler

- **Tekrar eden giderler:** satırdaki ⇄ düğmesine bas, yıl sonuna kadar her aya eklensin. Bir ayda tutarı değiştirirsen sonrakiler de değişir, silersen sonraki aylardan da gider.
- **Taksitler:** `3/12` yaz, kalanlar kendi aylarına dağılsın, gelecek yıla sarkanlar da. Kalan borcun üstte görünür. Önceki aylardan gelenler ayrı bölümde durur, ilk yazıldıkları ayda değiştirilir. Göz simgesiyle bütün aylarda gizlenir ve toplamlardan çıkarlar.
- **Cüzdanlar:** bebek, annen, araba ya da tatil için ayrı tablo, her birinin toplamı ayrı. Tek cüzdanla başlarsın, gerekince eklersin.
- **Yapay zeka ile ekle:** kullandığın yapay zekaya banka ekran görüntüsünü ya da ekstreyi ver. Satırları o yazar, sen bakarsın, tabloya eklenir. [Nasıl çalışır](#yapay-zeka-ile)
- **Aylar bir bakışta:** her ayın toplamı tek şeritte, yılın tamamı kategorilere göre, geçen aya göre fark da yanında.
- **Harcama sınırı:** aylık toplama ya da bir kategoriye sınır koy, her ay ya da tek ay için. Ne kadar kaldığını, aştıysan ne kadar aştığını görürsün.
- **Arama:** `Ctrl` `K` bir gideri bütün aylarda bulur ve toplar.
- **Renkli kategoriler:** istediğin adı yaz. Tikini kaldırdığın kategori toplamlara girmez.
- **Kilit:** isteğe bağlı şifre, istediğin an kilitlemek için `Ctrl` `L`. Harcamaların yanlışlıkla görünmesin diye var, [daha fazlası değil](#şifre).
- **Geri dönüşüm kutusu ve yedekler:** silinen satır geri gelir, her değişiklikte önceki hali `backups` klasöründe kalır.
- **Terminalden:** `cuzdone -add "Market | Süt | 45"` ve [dahası](#terminalden).
- **Açık ve koyu 24 tema, Türkçe ve İngilizce.**
- **Birden çok para birimi:** her gider kendi para birimiyle kalır, toplamlar ayrı ayrı görünür, çevrilmez.
- **Yerel:** hesap yok, eşitleme yok, telemetri yok. Uygulama internete hiç bağlanmaz.

![Karanlık temayla Cuzdone](site/img/tr/karanlik.webp)

## Kurulum

| Sistem | İndir | |
| --- | --- | --- |
| Windows 10, 11 | [Cuzdone-windows-x64.exe](https://github.com/anilacar34/cuzdone/releases/latest/download/Cuzdone-windows-x64.exe) | Tek dosya, açman yeterli. |
| macOS 11+ | [Cuzdone-macos.dmg](https://github.com/anilacar34/cuzdone/releases/latest/download/Cuzdone-macos.dmg) | Intel ve Apple silicon. Uygulamalar klasörüne sürükle. |
| Debian, Ubuntu | [cuzdone-linux-x64.deb](https://github.com/anilacar34/cuzdone/releases/latest/download/cuzdone-linux-x64.deb) | `sudo apt install ./cuzdone-linux-x64.deb` |
| Diğer Linux | [cuzdone-linux-x64.tar.gz](https://github.com/anilacar34/cuzdone/releases/latest/download/cuzdone-linux-x64.tar.gz) | WebKitGTK 4.1 gerekir. `tar xzf cuzdone-linux-x64.tar.gz -C ~/.local` |

Dosyalar henüz imzalı değil, sistem bir kez sorar. Windows'ta **Ek bilgi → Yine de çalıştır**, macOS'ta **Sistem Ayarları → Gizlilik ve Güvenlik → Yine de Aç**.

Cuzdone Linux'ta geliştiriliyor ve kullanılıyor. Windows ve macOS'ta her sürüm otomatik olarak açılıp denetleniyor ama gerçek kullanımda az denendi, yanlış görünen bir şey olursa [bildir](https://github.com/anilacar34/cuzdone/issues).

İlk açılışta örnek giderler görünür, cüzdan menüsünün altındaki **Örnekleri temizle** onları siler.

### Kaynaktan derleme

[Rust](https://rustup.rs) 1.89 veya üstü gerekir.

```bash
git clone https://github.com/anilacar34/cuzdone.git
cd cuzdone
./app/install.sh        # Linux ve macOS: derler ve uygulamalarına ekler
```

Linux'ta önce WebKitGTK 4.1 kur:

| Dağıtım | Komut |
| --- | --- |
| Arch, Manjaro | `sudo pacman -S --needed base-devel webkit2gtk-4.1` |
| Debian, Ubuntu | `sudo apt install build-essential libwebkit2gtk-4.1-dev` |
| Fedora | `sudo dnf install gcc gtk3-devel webkit2gtk4.1-devel` |

Windows'ta `app` klasöründe `cargo build --release` çalıştır. Program `app\target\release\cuzdone.exe` olur.

## Verilerin

Her şey tek dosyada, `data.json` içinde. Önceki halleri yanındaki `backups` klasöründe durur, üstteki dişlide **göz at** o klasörü açar. **Yedek indir** her şeyin bir kopyasını İndirilenler klasörüne koyar. Uygulamayı güncellemek ya da kaldırmak verilerine dokunmaz. Klasörü arada bir başka bir diske kopyala.

| Sistem | Klasör |
| --- | --- |
| Windows | `%APPDATA%\Cuzdone` |
| macOS | `~/Library/Application Support/Cuzdone` |
| Linux | `~/.local/share/cuzdone` |

## Şifre

Şifre bir perde, kasa değil. Birinin uygulamayı açıp bakmasını, bir de toplantının ortasında yanlışlıkla açılınca harcamalarının görünmesini engeller. Dosyalarını şifrelemez: bilgisayarını senin hesabınla kullanan biri onları okuyabilir ya da uygulamayı aşağıdaki gibi açabilir.

Unuttuysan uygulamayı terminalden `--no-password` ile aç, sonra **Kilitle** düğmesinin yanındaki oktan **Şifreyi kaldır**'a bas:

| Sistem | Komut |
| --- | --- |
| Linux | `cuzdone --no-password` |
| Windows | `.\Cuzdone-windows-x64.exe --no-password` |
| macOS | `/Applications/Cuzdone.app/Contents/MacOS/cuzdone --no-password` |

## Terminalden

Eklenen satırlar açık pencereye kendiliğinden gelir. Hepsini `cuzdone -help` gösterir, uygulamanın dilinde.

```bash
cuzdone -w                 # cüzdanları listeler, hangisi aktif olsun diye sorar, ya da: cuzdone -w bebek
cuzdone -l                 # bu ayın giderleri
cuzdone -s                 # bu ayın özeti, bütün cüzdanlar için -s -all
cuzdone -add "Market | Süt | 45"                  # aktif cüzdana, bugünün tarihiyle
cuzdone -add "Ev | Koltuk | 3500 | 1/9"           # 9 taksit
cuzdone -add "Abonelik | Müzik | 100 | her ay"
cuzdone -add "Abonelik | Bulut | 9.99 USD"        # başka para birimi, yazmazsan varsayılan
cuzdone -edit 3 "Market | Süt | 50"               # 3: -l listesindeki numarası
cuzdone -rm 3
cuzdone -i off             # önceki aylardan gelen taksitleri gizler, -i on gösterir
cuzdone -undo              # son eklemeyi geri alır
cuzdone -s -w bebek -m 3 -y 2027                  # başka cüzdan ya da ay, yalnızca o komut için
```

### Yapay zeka ile

Kategorilerin altındaki **Yapay zeka ile ekle** adımları gösterir. ChatGPT gibi tarayıcıda kullandıkların için kılavuzu oradan kopyalarsın, verdiği satırları yapıştırıp kontrol eder, eklersin.

Banka ekran görüntüsünü, ekstreyi ya da bir listeyi bilgisayarında komut çalıştırabilen bir yapay zekaya (Claude Code, Codex, Gemini CLI…) ver, "bunu cuzdone'a ekle" de. Nasıl yapacağını `cuzdone -ai` ile öğrenir: önce `-add -try` ile kontrol eder, sana gösterir, onaylarsan ekler. Cuzdone dışarı bir şey göndermez, ama yapay zekaya verdiklerin onun şirketine gider, kılavuzda cüzdan ve kategori adların da olur.

## Geliştirme

Sayfa tek dosyadır, `index.html`, ve programın içine gömülür. Pencere, kayıt, yedek ve şifre `app/src` içindedir (Rust, [wry](https://github.com/tauri-apps/wry) ve [tao](https://github.com/tauri-apps/tao)); sistemden sisteme değişenler `platform.rs` dosyasındadır.

`./app/build.sh` testleri çalıştırır ve `cuzdone` programını `index.html` yanına koyar. Bu kopya verisini kaynak klasöründe tutar (git'e girmez) ve sayfayı kaydedince yeniler. `v*` etiketi gönderilince GitHub bütün sistemler için derler ve dosyaları yayımlar.

Arayüz yazıları Türkçe yazılır, İngilizceleri `index.html` içindeki `EN` tablosunda ve `app/src/language.js` dosyasındadır. Site `site` klasöründedir.

## Lisans

[MIT](LICENSE). Site, [SIL Open Font License](licenses/Geologica.txt) ile sunulan Geologica yazı tipini kullanır.
