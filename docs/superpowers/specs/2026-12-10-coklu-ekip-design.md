# Birden fazla ekip — tasarım

## Amaç

Bir kişi aynı bilgisayarda birden fazla ekibe üye olabilsin. Aynı anda **sadece seçili ekip çalışır**: o ekibin klasörleri senkronlanır, sohbeti ve ses kanalı açıktır. Diğer ekipler bekler; o ekibe geçince birikmiş değişiklikler karşılıklı gider.

## Hedefler

- Uygulama hep **son seçilen ekiple** açılır. Windows açılışında tepside sessiz başlarken de o ekip çalışır.
- Kenar çubuğunun üstündeki ekip adına tıklayınca ekip listesi açılır (Slack gibi). Listeden tek tıkla ekip değiştirilir. Listenin altında **Ekip kur** ve **Davetle katıl** bulunur.
- Ekip seçme / kurma ekranı yalnızca ilk kurulumda ve yeni ekip eklerken görünür.
- 0.5 kullanıcılarının mevcut ekibi, klasörleri, geçmişi ve sohbeti güncellemeyle olduğu gibi ilk ekip olur. Hiçbir şey kaybolmaz.

## Hedef dışı

- Birden çok ekibin aynı anda arka planda senkronlanması.
- Ekipler arasında klasör taşıma ya da aynı klasörü iki ekipte paylaşma.

## Başarısızlık sayılacak durumlar

- Ekip değiştirirken bir klasörün ya da geçmişin kaybolması, başka ekibe karışması.
- Seçili olmayan bir ekibin üyesinin senin klasörlerine bağlanabilmesi.
- Güncelleme sonrası mevcut ekibin görünmemesi.

## Yaklaşımlar

1. **Ekip başına ayrı profil, geçişte motoru yeniden başlatmak (seçilen).** Her ekibin ayarları, klasör listesi, ekip alanı (üyeler, sohbet, ekler) ve klasör geçmişleri kendi profil klasöründe durur. Geçişte motor kapanır, seçilen profille yeniden açılır. Motorun içi tek ekip mantığında kalır. Bedel: geçişte bağlantılar 1–3 sn kopar.
2. Tek motor, içeride "aktif ekip" işareti. Geçiş anlık olur ama motorun ekibe dokunan ~24 yeri değişir. Sadece ileride eşzamanlı ekipler istenirse değerli. Seçilmedi.
3. Ekip başına ayrı bilgisayar kimliği. Ortak üyeler seni iki ayrı kişi görürdü. Seçilmedi.

## Kararlar

- **Kimlik:** Bilgisayarın gizli anahtarı (dolayısıyla ağ kimliği) ve cihaz adı tüm ekiplerde aynıdır.
- **Diskte düzen** (`%APPDATA%\OtonomSync`):
  - `device.json`: gizli anahtar, cihaz adı, profil listesi (`id`, ekip adı önbelleği) ve `active` (seçili profil).
  - `profiles/<profil-id>/`: o ekibin bugünkü veri klasörü düzeni aynen (`settings.json`, `team/`, `repos/`, …). Motor bu klasörü veri klasörü olarak açar. Profil id'si ekip id'sinden bağımsız rastgele bir uuid'dir, çünkü ekip id'si ekip kurulana ya da katılana kadar bilinmez.
- **Geçiş (0.5 → çoklu ekip):** İlk açılışta `device.json` yoksa mevcut veri klasörünün içeriği (yalnızca `device.json` ve `profiles/` dışındakiler) yeni bir `profiles/<id>/` altına **taşınır** (aynı diskte yeniden adlandırma, büyük geçmişler kopyalanmaz). Gizli anahtar ve cihaz adı eski `settings.json`'dan `device.json`'a alınır. Taşıma yarıda kesilirse bir sonraki açılışta kaldığı yerden tamamlanır.
- **Profil ayarları:** Her profilin `settings.json`'u yine gizli anahtarı içerir (motor değişmesin diye). Yeni profil oluşturulurken anahtar ve cihaz adı `device.json`'dan yazılır. Cihaz adı değişirse tüm profillere yazılır.
- **Klasörler ekibe aittir.** Klasör eklerken o yol başka bir profilde zaten senkronlanıyorsa "Bu klasör {ekip} ekibinde senkronlanıyor" uyarısıyla reddedilir.
- **Ekip değiştirme sırası:**
  1. Arayüz ses kanalındaysa kanaldan çıkar.
  2. Motor kapatılır: süren senkron turunun bitmesi beklenir (en fazla ~10 sn, sonra kesilir; senkron zaten yarıda kesilmeye dayanıklı). İzleyiciler, zamanlayıcılar ve ağ uç noktası kapanır.
  3. `device.json`'da `active` güncellenir.
  4. Motor seçilen profille açılır, olay dinleyicisi ve tepsi durumu yeni motora bağlanır.
  5. Arayüz tüm durumu yeniden yükler.
- **Tauri tarafı:** Motor `tauri::State` içinde değiştirilebilir bir yuvada tutulur (ör. `RwLock<Engine>`). Komutlar her çağrıda o anki motoru alır. Motor olaylarını arayüze ve tepsiye aktaran görev her yeni motorla yeniden başlar.
- **Yeni ekip ekleme:** "Ekip kur" / "Davetle katıl" önce boş bir profil oluşturur ve ona geçer, sonra bugünkü kurma/katılma akışı çalışır. İşlem başarısız olur ya da vazgeçilirse boş profil silinir ve önceki ekibe dönülür.
- **Ekipten ayrılma:** Bugünkü gibi ekipten ayrılır. Profil, listeden "ayrıldın" olarak kaldırılabilir; klasörler ve geçmiş bilgisayarda kalır.
- **Ekip listesi:** Her ekip için ad, simge harfi ve (seçili değilse) en son ne zaman açıldığı. Seçili olmayan ekiplerin canlı durumu bilinmez; gösterilmez.
- **Kısayol:** Ctrl+Shift+1…9 ile ekip değiştirme ve komut paletinde "Ekibe geç: …".

## Kurucuya bırakılanlar

- Motor kapatma API'sinin ayrıntıları (`Engine::shutdown`), bekleme süresinin tam değeri.
- Ekip listesi menüsünün görsel ayrıntıları (mevcut tasarım diliyle, mavi palet).
- Testler: geçiş (eski düzen → profil), iki profil arasında geçişte klasör ve geçmişlerin karışmaması, seçili olmayan ekibin üyesinin bağlanamaması, aynı klasörün ikinci ekibe eklenememesi.
