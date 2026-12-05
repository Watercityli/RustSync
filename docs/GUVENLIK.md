# Güvenlik

OtonomSync iki kişi için tasarlandı. Güvenlik modeli de bunu yansıtıyor: eşleşmiş iki cihaz birbirine güvenir, başka hiçbir cihaz bağlanamaz.

## Kimlik

- Her kurulum ilk açılışta rastgele bir **Ed25519 gizli anahtarı** üretir ve `%APPDATA%\OtonomSync\settings.json` içinde saklar. Cihazın kimliği (node ID) bu anahtarın açık anahtarıdır.
- Tüm bağlantılar iroh'un QUIC/TLS 1.3 katmanından geçer. Bağlanılan cihazın kimliği TLS el sıkışmasında kriptografik olarak doğrulanır, yani bağlantı taklit edilemez ve aradaki biri trafiği okuyamaz.

## Eşleşme

1. A **Kod oluştur**'a basar. Uygulama 128 bitlik rastgele bir sır üretir. Bilet, A'nın adresi ve bu sırdan oluşur: `<base32 adres>-<base32 sır>`.
2. B bileti girer. B, biletteki kimliğe bağlanır ve TLS, gerçekten A'ya bağlandığını doğrular. Ardından sırrı ve kendi adını şifreli kanal üzerinden gönderir.
3. A sırrı sabit zamanlı karşılaştırmayla doğrular. B'nin bildirdiği kimliğin TLS ile doğrulanan kimlikle aynı olduğunu da kontrol eder. İki taraf birbirinin kimliğini kalıcı olarak kaydeder.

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

## Senkron bağlantıları

- Sadece eşleşmiş cihazın kimliğinden gelen bağlantılar kabul edilir, diğerleri açılır açılmaz kapatılır.
- Karşıdan gelen her dosya yolu diske yazılmadan önce doğrulanır. `..`, mutlak yollar, sürücü harfleri, ters bölü, `.git`, Windows'ta ayrılmış adlar (`CON`, `AUX`, `NUL`, `COM1` …) ve nokta ya da boşlukla biten adlar reddedilir. Böylece eşleşmiş bir cihaz ele geçirilse bile seçili klasörün dışına ya da kullanıcının `.git`'ine yazamaz.
- Mesaj boyutu 16 MB ile sınırlıdır, büyük veriler parçalarla gelir.

## Bilinen sınırlar

- **Bilet gizlidir.** Bileti gören herkes 10 dakika içinde eşleşebilir. Bileti sadece arkadaşına, güvendiğin bir yoldan gönder. Bilet ayrıca bilgisayarının ağ adreslerini içerir.
- **Gizli anahtar şifrelenmeden saklanır.** `settings.json`, SSH anahtarları gibi kullanıcı profilinde düz dosyadır. Bilgisayarına erişimi olan biri bu cihazı taklit edebilir. Şüphelenirsen iki tarafta da yeniden eşleş.
- **Eşleşmiş cihaz güvenilirdir.** Arkadaşının bilgisayarı ele geçirilirse paylaşılan klasördeki dosyaları değiştirebilir ya da silebilir. Ama her değişiklik geçmişte kalır ve geri yüklenebilir.
- **Aktarma sunucusu.** Doğrudan bağlantı kurulamazsa trafik n0'ın ücretsiz relay sunucularından geçer. İçerik uçtan uca şifreli olduğu için sunucu okuyamaz, ama iki cihazın iletişim kurduğunu görebilir.

## Güvenlik sorunu bildirmek

Bir açık bulursan lütfen herkese açık issue yerine depo sahibine doğrudan yaz.
