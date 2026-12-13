# Güvenlik

RustSync küçük ekipler için tasarlandı. Güvenlik modeli de bunu yansıtıyor: ekip üyelerinin cihazları birbirine güvenir, başka hiçbir cihaz bağlanamaz.

## Kimlik

- Her kurulum ilk açılışta rastgele bir **Ed25519 gizli anahtarı** üretir ve `%APPDATA%\RustSync\settings.json` içinde saklar. Cihazın kimliği (node ID) bu anahtarın açık anahtarıdır. Windows'ta bu anahtar diske **Windows'un kendi şifrelemesiyle (DPAPI)** yazılır: dosyayı başka bir kullanıcı ya da başka bir bilgisayar alsa da çözemez. Eski sürümlerden kalan düz anahtar ilk açılışta aynı değerle şifreli hâle getirilir, cihazın kimliği değişmez.
- Tüm bağlantılar iroh'un QUIC/TLS 1.3 katmanından geçer. Bağlanılan cihazın kimliği TLS el sıkışmasında kriptografik olarak doğrulanır, yani bağlantı taklit edilemez ve aradaki biri trafiği okuyamaz.

## Davet (eşleşme)

1. A **Davet et**'e basar. Uygulama 128 bitlik rastgele bir sır üretir. Bilet, A'nın adresi ve bu sırdan oluşur: `<base32 adres>-<base32 sır>`.
2. B bileti girer. B, biletteki kimliğe bağlanır ve TLS, gerçekten A'ya bağlandığını doğrular. Ardından sırrı ve kendi adını şifreli kanal üzerinden gönderir.
3. A sırrı sabit zamanlı karşılaştırmayla doğrular. B'nin bildirdiği kimliğin TLS ile doğrulanan kimlikle aynı olduğunu da kontrol eder. A, B'yi takım listesine yazar ve B'ye takım kimliğini gönderir.
4. Takım listesi (üyeler, çıkarılanlar, paylaşılan klasörler, sohbet) uygulamanın kendi yönettiği bir "takım alanı"nda tutulur ve diğer klasörler gibi şifreli olarak senkronlanır. Böylece yeni üye, diğer herkes tarafından da tanınır.

| Koruma | Nasıl |
|---|---|
| Tahmin edilemez sır | 128 bit rastgele (6 haneli kod yerine) |
| Tek kullanım | Başarılı eşleşmeden sonra pencere kapanır, aynı bilet tekrar çalışmaz |
| Süre sınırı | 10 dakika |
| Deneme sınırı | 5 yanlış denemeden sonra pencere kapanır. Yanlış bir deneme meşru eşleşmeyi bozmaz |
| Pencere yönetimi | Başarı, hata, iptal ve zaman aşımında pencere her durumda kapanır. Aynı anda tek pencere olur, yeni kod eskisini geçersiz kılar |
| Kapalı pencere | Kod oluşturulmamışken gelen eşleşme bağlantıları hemen reddedilir |
| Ad süzme | Karşıdan gelen cihaz adı en fazla 64 karakter olur ve kontrol karakterleri temizlenir |

Bunların hepsi `crates/core/tests/net.rs` içinde testlerle doğrulanır.

## Ekip ve senkron bağlantıları

- Sadece takım listesindeki (ve çıkarılmamış) cihazların kimliğinden gelen bağlantılar kabul edilir, diğerleri açılır açılmaz kapatılır.
- Ekipteki her üye davet edebilir ve üye çıkarabilir. Çıkarılan üyenin kimliği listede "çıkarıldı" olarak işaretlenir ve hiçbir üye ona artık bağlanmaz.
- Üyeler birbirleriyle durum bilgisi paylaşır: ad, katıldığı klasörler, henüz göndermediği dosya adları (içerikleri değil) ve diğer üyelerin ağ adresleri.
- Karşıdan gelen her dosya yolu diske yazılmadan önce doğrulanır. `..`, mutlak yollar, sürücü harfleri, ters bölü, `.git`, Windows'ta ayrılmış adlar (`CON`, `AUX`, `NUL`, `COM1` …) ve nokta ya da boşlukla biten adlar reddedilir. Böylece eşleşmiş bir cihaz ele geçirilse bile seçili klasörün dışına ya da kullanıcının `.git`'ine yazamaz.
- Mesaj boyutu 16 MB ile sınırlıdır, büyük veriler parçalarla gelir.

## Bilinen sınırlar

- **Bilet gizlidir.** Bileti gören herkes 10 dakika içinde eşleşebilir. Bileti sadece arkadaşına, güvendiğin bir yoldan gönder. Bilet ayrıca bilgisayarının ağ adreslerini içerir.
- **Gizli anahtar bu Windows hesabına bağlıdır.** DPAPI, aynı Windows oturumunda çalışan programlara karşı koruma sağlamaz; bilgisayarı senin hesabınla kullanan biri ya da kötü amaçlı bir program anahtarı yine okuyabilir. `%APPDATA%\RustSync` klasörünü başka bir bilgisayara ya da kullanıcıya kopyalarsan anahtar çözülmez; o cihazı ekibe yeniden davetle eklemek gerekir. Yönetici Windows parolanı sıfırlarsa da aynı durum olabilir. 0.7.1 ve öncesine geri dönülürse eski sürüm şifreli anahtarı okuyamaz.
- **Ekip üyeleri güvenilirdir.** Bir üyenin bilgisayarı ele geçirilirse paylaşılan klasörlerdeki dosyaları değiştirebilir ya da silebilir, yeni üye davet edebilir. Ama her değişiklik geçmişte kalır ve geri yüklenebilir. Şüphelenirsen o üyeyi **Ayarlar → Ekipten çıkar** ile çıkar.

## Güncellemeler

- Uygulama, GitHub Releases'teki `latest.json` dosyasına bakarak yeni sürümü bulur.
- İndirilen güncelleme, uygulamanın içine gömülü açık anahtarla (minisign) **imzası doğrulanmadan kurulmaz**. Böylece GitHub hesabı ya da indirme yolu ele geçirilse bile sahte bir güncelleme kurulamaz.
- İmzalama anahtarı sadece yayınlayanda ve GitHub Actions gizli değerlerinde (`TAURI_SIGNING_PRIVATE_KEY`) durur. Bu anahtar kaybolursa mevcut kurulumlar yeni sürümleri doğrulayamaz; yedeklenmesi gerekir.
- **Aktarma sunucusu.** Doğrudan bağlantı kurulamazsa trafik n0'ın ücretsiz relay sunucularından geçer. İçerik uçtan uca şifreli olduğu için sunucu okuyamaz, ama iki cihazın iletişim kurduğunu görebilir.

## Güvenlik sorunu bildirmek

Bir açık bulursan lütfen herkese açık issue yerine depo sahibine doğrudan yaz.
