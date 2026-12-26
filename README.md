<p align="center">
  <img src="docs/images/logo.png" width="128" alt="RustSync logosu" />
</p>

<h1 align="center">RustSync</h1>

<p align="center"><b>Türkçe</b> · <a href="README.en.md">English</a></p>

<p align="center">
  <b>Ekibinin klasörleri için kendi OneDrive'ın.</b><br />
  Seçtiğin klasörleri ekipteki herkesle senkron tutar, her dosyanın bütün sürümlerini saklar,<br />
  sohbet, ses, kamera, ekran paylaşımı ve birlikte düzenlemeyle ekibi bir arada tutar.<br />
  Sunucu yok, bulut yok: dosyaların uçtan uca şifreli, doğrudan sizin bilgisayarlarınız arasında gider.
</p>

<p align="center">
  <a href="https://github.com/Watercityli/rustsync/releases/latest"><img src="https://img.shields.io/badge/s%C3%BCr%C3%BCm-0.9.110-5b8cff" alt="Sürüm 0.9.110" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%C2%B7%20Linux%20%C2%B7%20macOS%20%C2%B7%20Android-5b8cff" alt="Platform: Windows · Linux · macOS · Android" />
  <img src="https://img.shields.io/badge/%C3%A7ekirdek-Rust-dea584" alt="Çekirdek: Rust" />
  <img src="https://img.shields.io/badge/aray%C3%BCz-Tauri%202%20%2B%20Svelte%205-24c8db" alt="Arayüz: Tauri 2 + Svelte 5" />
  <img src="https://img.shields.io/badge/test-200%2B%20ge%C3%A7iyor-3ddc97" alt="200+ test geçiyor" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-kullan%C4%B1m%20lisans%C4%B1-8b8fa3" alt="Lisans: kullanım lisansı" /></a>
  <a href="https://www.patreon.com/cw/ErenGun/membership"><img src="https://img.shields.io/badge/Patreon-destek%20ol-5b8cff?logo=patreon&logoColor=white" alt="Patreon'da destek ol" /></a>
</p>

<p align="center">
  <a href="https://github.com/Watercityli/rustsync/releases/latest"><b>⬇ İndir</b></a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="#kullanım">Kullanım</a> ·
  <a href="#ekranlar">Ekranlar</a> ·
  <a href="#nasıl-çalışır">Nasıl çalışır</a> ·
  <a href="#sık-sorulanlar">SSS</a> ·
  <a href="#geliştirme">Geliştirme</a>
</p>

<p align="center">
  <img src="docs/images/pano.png" width="900" alt="RustSync ana ekranı: klasör, senkron halkası, son değişiklikler ve üyeler" />
</p>

---

## Neden?

OneDrive'a tek bir proje klasörünü paylaştırmak isterken o Masaüstü'nü, Belgeler'i ve Resimler'i de yedeklemeye girişiyor, arka planda kaynak yiyor, aynı dosyayı iki kişi düzenleyince "EREN-PC" kopyaları üretiyor. RustSync bunun tersini yapmak için yazıldı:

- **Sadece senin seçtiğin klasörler.** Bilgisayarındaki başka hiçbir şeye dokunmaz.
- **Hiçbir değişiklik kaybolmaz.** Her senkron bir sürümdür; aynı satıra iki kişi dokunduysa ikisini yan yana görüp sen seçersin.
- **Ekip tek yerde.** Kim çevrim içi, kim hangi dosyada çalışıyor, sohbet ve ses kanalı aynı pencerede.

## Sürümler

<details>
<summary><b>Sürüm notlarını göster</b></summary>

<details open>
<summary><b>0.9'da gelenler</b></summary>

<details open>
<summary><b>0.9.110</b></summary>

- 🔎 **Aramada I/ı farkı:** Dosyalar, Silinenler ve telefondaki listelerde "image" yazınca "Image.png" çıkmıyordu (Türkçe kurala göre büyük I, ı oluyordu). Artık büyük/küçük harf ve i/ı/İ farkı aramada yok sayılıyor.
- 🔑 **Davet kodunda Türkçe İ:** Kodu Türkçe klavyeyle yazarken "İ" ya da "ı" girince o harf atılıyordu ve kod eksik kalıyordu. Artık 1 sayılıyor, tıpkı I gibi.
- 📋 **Telefonda uzun yapıştırma:** Telefonda da sohbete 2000 karakterden uzun yazı yapıştırınca metin dosyası olarak gidiyor, sonu kaybolmuyor.
- 📅 **Bağlantı tarihi:** Tek seferlik bağlantının son kullanma tarihi sistem dilinde değil, uygulamanın dilinde yazıyor.

</details>

<details>
<summary><b>0.9.109</b></summary>

- 📁 **İç içe klasör eklenemiyor:** Senkronlanan bir klasörün içindeki bir klasör (ya da onu içeren üst klasör) ayrıca eklenebiliyordu. Aynı dosyalar iki ayrı geçmişe girip iki kez gidiyordu, birinde silinen öbüründen geri gelebiliyordu. Artık eklerken "iç içe klasörler senkronlanamaz" diyor (bilgisayarda ve telefonda). Daha önce eklenmiş olanlara dokunulmuyor.
- 📋 **Uzun yapıştırma kaybolmuyor:** Sohbete 2000 karakterden uzun bir yazı yapıştırınca sonu sessizce kesiliyordu. Artık yazı metin dosyası olarak mesaja ekleniyor ve haber veriliyor.

</details>

<details>
<summary><b>0.9.108</b></summary>

- 🚫 **Bozuk hariç tutma kuralı klasörü durdurmuyor:** "Senkronlanmayacak dosyalar" listesinde tek bir bozuk kural (`**/{x` gibi) olunca o klasör açılışta hiç yüklenmiyordu. Bu liste ekiple paylaşıldığı için bir kişinin yazdığı bozuk kural herkeste klasörü durdurabiliyordu. Artık bozuk satır atlanıyor, gerisi uygulanıyor; kaydederken de hangi kuralın bozuk olduğu söyleniyor (bilgisayarda ve telefonda).
- 🌐 **Kalan hata mesajları da İngilizce:** Bağlantıyla dosya alma, ekip değiştirme, Dosya Gezgini ve tarayıcı açma gibi 32 mesaj daha İngilizce seçiliyken Türkçe çıkıyordu; çevrildi. Hatalar listesindeki başlıklar da çevriliyor.
- 🔕 **Sahte güncelleme hatası yok:** Yeni sürüm yayınlanırken birkaç dakika boyunca "Güncelleme denetlenemedi: … platforms" hatası Hatalar listesine düşüyordu (dosyalar sırayla yükleniyor). Bu hata değil, artık yazılmıyor.

</details>

<details>
<summary><b>0.9.107</b></summary>

- 🔌 **Elektrik kesilince ayarlar bozulmuyor:** Ayar dosyaları yazılırken bilgisayar kapanırsa dosya boş ya da yarım kalabiliyordu ve uygulama bir daha açılmıyordu (cihaz dosyası bozulunca hiç pencere çıkmadan kapanıyordu). Artık dosya diske tam inmeden yerine konmuyor, sağlam eski hali yedekte duruyor. Yine de bozulursa yedekten açılıyor; cihaz dosyasının yedeği de yoksa kimlik ekip profillerinden geri kuruluyor, ekipten düşmüyorsun. Bozuk dosya silinmiyor, kenara alınıyor. Hiçbir yoldan kurtarılamazsa uygulama artık sessizce kapanmıyor, nedenini ve veri klasörünün yerini söylüyor.
- 🌐 **İngilizcede hata mesajları da İngilizce:** "Bu dosyayı kilitledi", "Aktarım kesildi", "Bir ekipte değilsin" gibi uygulamanın arka tarafından gelen 88 hata mesajı İngilizce seçiliyken Türkçe çıkıyordu. Artık bilgisayarda, yerel pencerede ve telefonda çevriliyor.

</details>

<details>
<summary><b>0.9.106</b></summary>

- 🖱️ **Sağ tık ve F5 artık uygulamayı yenilemiyor:** Sohbette ya da ayarlarda boş bir yere sağ tıklayınca tarayıcının kendi menüsü (Geri, Yenile, Yazdır) çıkıyordu; Yenile'ye ya da F5'e basınca pencere baştan yükleniyordu. Artık bu menü ve tuşlar kapalı; yazı kutularında ve seçili yazıda kopyala/yapıştır menüsü duruyor.
- 🎙️ **Mikrofon yokken anlaşılır uyarı:** Hiç mikrofon takılı değilken sese girince "OverconstrainedError: Invalid constraint" yazıyordu. Artık "Mikrofon bulunamadı, bir mikrofon tak ya da ses ayarlarından başka bir giriş seç" diyor.
- 🔤 **İngilizcede tekil/çoğul:** "1 new errors", "1 members", "1 conflict(s)" gibi yazılar düzeldi; 20 metin sayıya göre "1 new error" / "3 new errors" diye çıkıyor.
- ⏱️ **Bekleme süresi kutusu:** Klasör ayarlarında bekleme süresini boş bırakıp ya da 2,5 gibi küsuratlı yazıp Kaydet'e basınca hata çıkıyordu. Artık 3–600 saniye arasına yuvarlanıp kaydediliyor.
- ✏️ **Ekip adı:** Ayarlarda ekip adını silip başka yere tıklayınca ad boş görünüyordu; artık eski ad geri geliyor. Enter'a basınca ad iki kez kaydediliyordu, o da düzeldi.
- 📱 **Telefonda sekme adı:** Alt menüde "Dosyalar" yazan sekmenin sayfası "Klasörler" diyordu; sekme de artık "Klasörler".
- 🧪 **Yeni senkron denemeleri:** İki cihazın aynı anda rastgele dosya ekleyip silip yeniden adlandırdığı turlar ve Türkçe/emojili adlı, boş ve ikili dosyalar her gönderimde deneniyor.

</details>

<details>
<summary><b>0.9.105</b></summary>

- 🕐 **Sohbette uzun yazışmalar doğru saatle görünüyor:** Aynı kişi saatlerce arka arkaya yazınca bütün mesajlar tek blokta, ilk mesajın saatiyle görünüyordu. Artık bir blok en çok 10 dakika sürüyor, sonra yeni saat başlığı geliyor. 5000 mesajlık sohbette denendi: 1 saniyede açılıyor, kaydırma akıcı.
- 🧪 **Yayın her sürümde Windows'ta gerçek uygulamanın içinde deneniyor:** Her gönderimde GitHub'ın Windows makinesinde uygulama açılıp kendi içinde ekran yayınını bilgisayar sesiyle iki kez açıp kapatıyor, sonra bilerek bir hata çıkarıyor. Uygulama ayakta kalmazsa ya da hata Hatalar kaydına düşmezse sürüm çıkmıyor.

</details>

<details>
<summary><b>0.9.104</b></summary>

- 🔣 **İngilizcede yüzdeler doğru yazılıyor:** Ses düzeyleri ve aktarım ilerlemesi İngilizcede de Türkçedeki gibi "%80" yazılıyordu; artık "80%".
- 👤 **İngilizce çakışma metninde kişinin adı görünüyor:** "Sen bu dosyayı sildin, Ali değiştirdi" İngilizcede "the other member" diye geçiyordu; artık adıyla.
- 🧹 **Hata listesinde eski boş uyarılar kalmıyor:** 0.9.95'ten önce yanlışlıkla hata diye kaydedilen zararsız tarayıcı uyarıları Hatalar ekranından kendiliğinden temizleniyor.
- ✂️ **Kenar çubuğundaki İngilizce yazı kesilmiyor:** "No other members in the team" sığmıyordu; artık "No other members yet".

</details>

<details>
<summary><b>0.9.103</b></summary>

- 🌐 **İngilizce ana pencere doğru metinleri gösteriyor:** 0.9.49'dan beri ana penceredeki bazı İngilizce metinler kaymıştı: bir kısmı yanlış cümleyle çıkıyor, bir kısmı Türkçe kalıyordu (örneğin "Sadece sen"). Sebebi çeviri dosyasındaki tırnaksız tek bir anahtardı; okuyucu onu atlayınca sonraki bütün çiftler bir kayıyordu. Okuyucu düzeldi, böyle bir kayma olursa artık derleme duruyor. Eksik kalan 14 çeviri de eklendi.
- 📱 **Telefonda "Geri al" iki anlama gelmiyor:** Uzaktan kontrolü geri alma düğmesi İngilizcede pencerenin "Restore" düğmesiyle aynı çeviriyi paylaşıyordu. Artık "Kontrolü geri al" / "Take back control".

</details>

<details>
<summary><b>0.9.102</b></summary>

- 📱 **Telefonda uzaktan kontrol açıklaması okunuyor:** Ses ekranındaki «Uzaktan kontrole izin ver» satırının açıklaması tek satıra sığdırılıp kesiliyordu, ne yapılacağı okunamıyordu. Artık satır kaydırıyor.
- 🖤 **Sohbet, Etkinlik ya da Ayarlar'a ilk geçişte siyah ekran yok:** Bilgisayar yeni açılmışken ya da uygulama güncellendikten sonraki ilk geçişte bu ekranların penceresi geç yükleniyordu. Eskiden 4 saniye sonra yine de öne alınıyordu, kullanıcı bir süre simsiyah bir pencereye bakıyordu. Artık sayfa yüklenene kadar ana pencere ekranda kalıyor.
- 🧪 **Çakışmalarda veri kaybı olmadığı testlerle kanıtlandı:** İki cihaz aynı satırı değiştirince, biri silip öbürü değiştirince, biri klasörü taşırken öbürü içini değiştirince ve biri uzun süre duraklatılmışken iki taraf da çalışınca hiçbir içeriğin kaybolmadığını iki gerçek motorla deneyen 5 yeni test eklendi. Hepsi geçiyor.

</details>

<details>
<summary><b>0.9.101</b></summary>

- ⏹️ **Paylaşımı durdurmak takılmıyor:** Bilgisayar sesiyle paylaşırken durdurmak ya da başka pencereye geçmek bazen 4 saniye kadar bekliyordu; Windows ses bağlantısını kapatırken oyalanıyordu. Artık beklemeden kapanıyor, ses bağlantısı arkada kendi kapanıyor.
- 🪟 **Pencerenin içi boş kalmıyor:** Windows'ta pencerenin içindeki tarayıcı bileşeni çökerse (örneğin yayın çözerken ekran kartı sürücüsü yüzünden) pencere boş kalıyor, uygulamayı kapatıp açmak gerekiyordu. Artık sayfa kendiliğinden yeniden yükleniyor, ne olduğu da Hatalar ekranına yazılıyor.
- 🕒 **Çökmeler doğru saatle görünüyor:** Önceki açılışta olan bir çökme Hatalar ekranında artık bir sonraki açılışın değil, çökmenin olduğu saatle görünüyor.

</details>

<details>
<summary><b>0.9.100</b></summary>

- 📺 **Telefonun yayını bilgisayarda boş kalmıyor:** Bilgisayarın donanım çözücüsü bazı telefonların görüntüsünü çözemiyordu; her anahtar karede aynı hata tekrar ediyor, izleyen hiç görüntü göremiyordu. Artık iki hatadan sonra yazılımla çözmeye geçiyor. Kamera görüntüleri için de aynısı. Telefonun yayın boyutu da her kodlayıcının kabul ettiği ölçüye (16'nın katı) ayarlandı.
- 🧾 **Çökme kaydı daha güvenli:** Windows'ta yerel bir çökme olursa kayıt, çökme anında bellek ayırmadan yazılıyor; uygulama kapanmak yerine askıda kalmıyor.

</details>

<details>
<summary><b>0.9.99</b></summary>

- 🛟 **Bir hata artık bütün uygulamayı kapatmıyor:** Eskiden ağ, ses ya da yayın tarafında en küçük bir hata uygulamayı iz bırakmadan kapatıyordu. Artık sadece o iş duruyor, uygulama açık kalıyor. Bir şey yine de patlarsa ne olduğu Hatalar ekranına yazılıyor (Windows'ta yerel çökmeler de, hangi parçada olduğuyla), uygulama kapansa bile bir sonraki açılışta orada görünüyor.
- 💥 **Yayın açınca çökme düzeldi:** Ekranı bilgisayar sesiyle paylaşırken uygulama, Windows'un ses ayarı için verdiğimiz küçük bir veriyi yanlışlıkla bir de Windows'a sildirmeye çalışıyordu. Bu belleği bozuyor, uygulama yayın sırasında ya da yayını kapatınca aniden kapanıyordu. Windows makinesinde yayın sesiyle görüntü aynı anda açılıp kapatılarak denendi. Ayrıca bazı komutlar pencere iş parçacığında arka plan işi başlatmaya çalışınca uygulama kapanabiliyordu; o da kapandı.
- 🔊 **Telefonun sesi de yayına gidiyor:** Telefondan ekran paylaşırken telefonda çalan ses (video, oyun, müzik) izleyenlere de gidiyor. Android 10 ve üstü. Ses kanalındakilerin konuşması karışmıyor, yankı olmuyor. Sesini yakalatmayan uygulamaların sesi gelmez.
- 🛡️ **Play Protect artık kurulumu engellemiyor olmalı:** Telefonu uzaktan kontrol ettirmek için gereken erişilebilirlik izni ana uygulamadan çıktı, küçük bir eke taşındı (RustSync Kontrol). Play Protect internetten kurulan ve bu izni isteyen uygulamaları engelliyordu. Kontrol ettirmek isteyen telefonunda Ses ekranındaki «Eki indir» ile eki kurup Erişilebilirlik'ten açıyor.

</details>

<details>
<summary><b>0.9.98</b></summary>

- 🧠 **Büyük dosyalı klasörde bellek şişmiyor:** Klasörde yüzlerce MB'lık bir dosya varsa Etkinlik, Geçmiş ya da Son değişiklikler açılınca dosyanın tamamı satır saymak için belleğe okunuyordu; 400 MB'lık dosyada uygulama 1 GB bellek kullandı. Artık büyük dosyaların sadece boyuna bakılıyor, bellek 270 MB'ta kalıyor. Seçici senkronda geri alınan ya da izleyici rolünde geri döndürülen dosyalar da artık karşılaştırılırken belleğe okunmuyor.

</details>

<details>
<summary><b>0.9.97</b></summary>

- ☑️ **Kutucuklar koyu temaya uydu:** Silinenler'deki seçim kutusu ve "bir daha sorma" kutusu tarayıcının beyaz kutusuydu; artık ana penceredeki kutucukların aynısı. Klasörün sekmeleri arasında geçerken başlıktaki düğmeler de bazı ekranlarda 10 px kayıyordu (Linux'ta), artık yerinde.

</details>

<details>
<summary><b>0.9.96</b></summary>

- 💬 **Hızlı yazılan mesajlar karışmıyor:** Aynı saniyede gönderilen mesajlar uygulama yeniden açılınca karışık sırada görünebiliyordu (5, 7, 6 gibi). Artık yazıldıkları sırada duruyorlar. Pencere küçülünce de sohbet en altta kalıyor, son mesajlar alta gizlenmiyor.

</details>

<details>
<summary><b>0.9.95</b></summary>

- 🔴 **Boşuna "yeni hata" uyarısı çıkmıyor:** 0.9.92'den beri klasör sekmeleri sığdırılırken tarayıcının zararsız bir uyarısı hata izlemeye düşüyor, sağ altta kırmızı "1 yeni hata" gösteriyordu. Artık çıkmıyor. Etkinlik ve Geçmiş'te de dosyalar Gezgin'deki gibi sıralı (not2, not10'dan önce).

</details>

<details>
<summary><b>0.9.94</b></summary>

- 🪟 **Sekmeye ilk geçişte ekran boş kalmıyor:** Klasörün Dosyalar ya da Geçmiş sekmesine, sohbete ya da ayarlara ilk kez geçerken ana pencere yenisi çizilmeden gizleniyordu; arada 300 ms kadar ekranda hiç pencere kalmıyordu. Artık yeni ekran çizilince gizleniyor. Linux'ta pencere geçişindeki çökmeye de ikinci bir emniyet eklendi.

</details>

<details>
<summary><b>0.9.93</b></summary>

- 🔢 **Dosyalar Gezgin'deki gibi sıralanıyor:** Dosya listesi düz harf sırasındaydı: not1, not10, not11, sonra not2. Artık sayılar sayı gibi sıralanıyor (not1, not2, … not10), "Bölüm 2" de "Bölüm 10"dan önce geliyor. Telefonda ve ekip klasörlerinin içine bakarken de böyle.

</details>

<details>
<summary><b>0.9.92</b></summary>

- 🗂️ **Klasörün sekmelerinin hepsi görünüyor:** Üye paneli açıkken "Silinenler" sekmesi sağda dışarıda kalıyordu. Sekmeler artık sığmazlarsa aralarını daraltıyor. Bir de klasörün Genel sekmesinden Dosyalar'a geçince başlıktaki düğmeler 10 px sola kayıyordu; artık yerinde duruyor. Otomatik senkron anahtarı da iki ekranda aynı görünüyor.

</details>

<details>
<summary><b>0.9.91</b></summary>

- 🪟 **Sohbete geçerken kenar çubuğu ve üstteki düğmeler kaymıyor:** Klasörlerden sohbete, ayarlara ya da etkinliğe geçince "Klasör paylaş" düğmesi, ses kanalı kutusu ve sağ üstteki düğmeler ve üye paneli birkaç piksel kayıp şekil değiştiriyordu; bu yüzden pencere kapanıp yenisi açılıyor gibi hissettiriyordu. İki ekran artık birebir aynı.

</details>

<details>
<summary><b>0.9.90</b></summary>

- 🪟 **Linux'ta sohbetten klasörlere dönünce pencere kaybolmuyor:** Sohbet ile klasörler arasında gidip gelirken ana pencere bazen bir daha gelmiyordu, ekranda hiçbir pencere kalmıyordu. Sebebi Linux'ta iki pencere kütüphanesinin hata yakalayıcısının karışmasıydı; düzeltildi. Windows'u etkilemiyordu.

</details>

<details>
<summary><b>0.9.89</b></summary>

- 🎙️ **"Stereo Karışımı" mikrofon diye seçilmiyor:** Mikrofon kendiliğinden seçilirken ya da öneri gösterilirken bilgisayarın kendi sesini kaydeden aygıtlar (Stereo Karışımı, sanal kablolar) da aday olabiliyordu; seçilseler karşı taraf senin duyduğun her şeyi duyardı. Artık bunlar en sona kalıyor, önce adı mikrofon olanlar seçiliyor.

</details>

<details>
<summary><b>0.9.88</b></summary>

- 🎧 **Bluetooth kulaklık takılıyken bilgisayarın mikrofonu kullanılıyor:** Mikrofon "Varsayılan" bırakılmışsa ve Windows'un varsayılan mikrofonu Bluetooth kulaklığınki ise (kulaklık bağlanınca Windows çoğu zaman bunu yapıyor), başka bir mikrofon varken artık o kullanılıyor; kulaklık stereo ve net kalıyor. Sese girince hangi mikrofonun kullanıldığı bir kere söyleniyor. Kulaklığın mikrofonunu isteyen Ses ayarlarında Giriş aygıtından onu seçebiliyor; seçilen mikrofon hep olduğu gibi kullanılıyor.

</details>

<details>
<summary><b>0.9.87</b></summary>

- 🎧 **Bluetooth kulaklık sese girince boğuklaşmıyor:** Seçili mikrofon açılamayınca uygulama sıradaki mikrofonu deniyordu ve bu bazen Bluetooth kulaklığın kendi mikrofonu oluyordu. O mikrofon açılınca Windows kulaklığı telefon moduna alıyor, oyun, müzik ve konuşanlar boğuk ve tek kanallı duyuluyordu. Artık kulaklığın mikrofonu en son seçenek. Kulaklığın mikrofonu gerçekten açıksa sese girince bunu bir kere söylüyoruz, Ses ayarları da seçili olanı değil, gerçekten açık olan mikrofonu gösterip başka mikrofon öneriyor.

</details>

<details>
<summary><b>0.9.86</b></summary>

- 🖥️ **Ekran yayını hareketli içerikte donmuyor:** Bilgisayarın ekran paylaşımı, sayfa kaydırırken, video izlerken ya da oyun oynarken her kareyi tam kare olarak kodluyordu. Ölçünce 1080p kayan yazıda bit hızı hedefin on katından fazla (yaklaşık 66 Mbit/s) çıktı; ağ buna yetişemeyince yayın donuyordu. Kodlayıcı artık hareketli içerikte sadece değişeni gönderiyor: aynı sahne hedef hızda (yaklaşık 4 Mbit/s) ve çok daha net gidiyor, durağan yazı da daha net görünüyor. Bunu yakalayan bir test de eklendi.

</details>

<details>
<summary><b>0.9.85</b></summary>

- 🎙️ **Bas-konuş tuşu kendiliğinden değişmiyor:** Ses ayarlarında "tuş ata"ya basıp tuşa basmadan başka sekmeye geçince uygulama tuş beklemeye devam ediyordu; sonra sohbette yazdığın ilk harf bas-konuş tuşu oluyor ve o harf yutuluyordu. Artık ekran kapanınca ya da başka yere tıklayınca atama bırakılıyor.

</details>

<details>
<summary><b>0.9.84</b></summary>

- 💾 **Geri yükleme ve izleyici geri alması daha hızlı:** Bir dosyayı ekibin hâline döndürürken (izleyicinin değişikliği geri alınırken ya da seçici senkronda tekrar indirilirken) diskteki dosya, boyu farklı olsa bile baştan sona okunup karşılaştırılıyordu. Artık boyu farklıysa okunmuyor.

</details>

<details>
<summary><b>0.9.83</b></summary>

- 🎬 **Seçici senkron büyük dosyalarda donmuyor:** "Bu bilgisayarda olsun" ekranı her dosyanın boyutunu öğrenmek için dosyanın tamamını belleğe açıyordu; büyük videolu bir klasörde ekran saniyelerce donuyor, bellek fırlıyordu. Artık sadece boyut bilgisi okunuyor.

</details>

<details>
<summary><b>0.9.82</b></summary>

- 📱 **Telefon yayını daha akıcı akabilir:** Android 11 ve üstünde telefonun kodlayıcısından kareleri biriktirmeden hemen vermesini istiyoruz; bazı telefonlar birkaç kareyi tutup toplu veriyordu, izleyende yayın kesik kesik akıyordu.
- ⚙️ **Ayarlar'da geçmiş boyutu senkronu bekletmiyor:** Klasör ayarlarındaki geçmiş boyutu ölçülürken senkron artık beklemiyor.

</details>

<details>
<summary><b>0.9.81</b></summary>

- 🕘 **Geçmiş ekranı açıkken senkron hafif:** Geçmiş açıkken her senkronda son 200 sürümün farkı baştan hesaplanıyordu. Artık sadece yeni gelen sürümler üste ekleniyor; birleştirme gibi emin olunamayan durumlarda eskisi gibi baştan yükleniyor.

</details>

<details>
<summary><b>0.9.80</b></summary>

- 📈 **Etkinlik ekranı hafifledi:** Son 7 güne bakan Etkinlik ekranı her klasörde 400 sürümün hepsinin farkını satır sayılarıyla çıkarıyor, sonra eskileri atıyordu; ekran açıkken her senkronda bu baştan yapılıyordu. Artık 7 günden eski sürümlerin farkı hiç hesaplanmıyor ve hesap senkronun döndüğü iş parçacığını tıkamıyor.

</details>

<details>
<summary><b>0.9.79</b></summary>

- 🍎 **Mac'te de klasör sayfası diski yormuyor:** 0.9.78'deki düzeltme Mac'teki klasör sayfasına da geldi; boyut her değişiklikte değil, en fazla yarım dakikada bir ölçülüyor.

</details>

<details>
<summary><b>0.9.78</b></summary>

- 💾 **Büyük klasörde disk boşuna dönmüyor:** Klasörün Genel sayfası açıkken, dosya her değiştiğinde (yazarken birkaç saniyede bir) bütün klasör ve geçmiş baştan gezilip boyut ölçülüyordu; bu sırada senkron da beklemek zorunda kalıyordu. Artık boyut en fazla yarım dakikada bir ölçülüyor ve ölçüm senkronu bekletmiyor.

</details>

<details>
<summary><b>0.9.77</b></summary>

- 🔋 **Tepsideyken işlemci boşta kalıyor:** Pencere kapalıyken (simge durumunda tepside) uzun bir aktarım sürerken görünmeyen pencere her olayda baştan dolduruluyordu. Artık gizliyken çizilmiyor, açınca bir kere güncelleniyor.

</details>

<details>
<summary><b>0.9.76</b></summary>

- 💬 **Sohbete girmek daha hafif:** Uzun bir sohbette bütün görseller ve sesli mesajlar sohbet açılır açılmaz diskten okunup pencereye taşınıyordu. Artık her ek, listede görünmeye yaklaşınca yükleniyor.

</details>

<details>
<summary><b>0.9.75</b></summary>

- 📱 **Küçük telefonda ekip kuralları okunuyor:** Dar ekranda "Üyeler davet edebilsin" yazısı açma-kapama düğmesinin yanında "Üyeler davet edebi…" diye kesiliyordu. Artık alt satıra geçiyor.

</details>

<details>
<summary><b>0.9.74</b></summary>

- 📱 **Telefonda geç gelen mesaj yerine giriyor:** Biri çevrim dışıyken yazdığı mesaj sonradan gelince telefonda en alta ekleniyordu; sıra ve gün ayırıcıları karışıyordu. Artık bilgisayardaki gibi zamanına göre yerine giriyor.

</details>

<details>
<summary><b>0.9.73</b></summary>

- 💬 **Sohbet okuduğun yerde kalıyor:** Bilgisayarda eski mesajları okurken biri yazınca liste en alta zıplıyordu; 1000 mesaja ulaşınca da yeni mesajda hiç aşağı inmiyordu. Telefonda eski bir mesaja tepki verince ya da düzenleyince, son mesaj seninse yine en alta atıyordu. Artık sadece alttaysan ya da mesajı sen gönderdiysen aşağı iniyor.

</details>

<details>
<summary><b>0.9.72</b></summary>

- 🎞️ **Bozuk bir kareden sonra görüntü daha çabuk toparlanıyor:** Kendi yayınına bakarken çözücü hata verirse bütün bağlantı kapatılıp açılıyor ve gelen temiz kare çöpe gidiyordu; artık sadece çözücü yenileniyor ve o kare hemen gösteriliyor. Ekran ve kamera izlerken de eski bir çözücünün geç gelen hatası yenisini kapatmıyor.
- 📱 **Telefonda tam ekran daha sakin:** Her durum güncellemesinde Android'e boşuna tam ekran ve yön isteği gidiyordu; artık sadece yön gerçekten değişince gidiyor.

</details>

<details>
<summary><b>0.9.71</b></summary>

- 📱 **Telefonda yeniden başlayan yayın kararmıyor:** Biri ekran paylaşımını bitirip kameralar için sahnede kaldığında ve o kişi yeniden paylaşmaya başladığında ekran kutusu geri geliyordu ama içi kapkara kalıyordu. Artık yayın kendiliğinden yeniden açılıyor.

</details>

<details>
<summary><b>0.9.70</b></summary>

- 🔋 **Aktarım sırasında ana pencere daha az işlemci kullanıyor:** Dönen "yükleniyor" halkası ekranın her yenilenişinde (saniyede 60'tan fazla) yeniden çiziliyordu; uzun bir aktarım boyunca pencere boşuna çalışıyordu. Artık saniyede yaklaşık 22 adım dönüyor; görünüşte fark yok.

</details>

<details>
<summary><b>0.9.69</b></summary>

- 📷 **Kamera ve kendi yayınını izleme takılı kalmıyor:** Görüntü bozulunca kamera tam kare isteğini bir kez yapıyordu; o istek kaybolursa görüntü birkaç saniye donuk kalıyordu. Kendi yayınını izlerken de istek yanlış yere (izlediğin kişiye) gidiyordu. Artık ikisi de istek cevaplanana kadar tekrar soruyor, kendi yayınında istek kendi kodlayıcına gidiyor.

</details>

<details>
<summary><b>0.9.68</b></summary>

- ⚡ **Az önce kaydedilen dosyalar her taramada yeniden okunmuyor:** Kaydedilip hemen gönderilen bir dosya (ör. büyük bir video) sonraki her taramada baştan okunup kontrol ediliyordu. Artık bir kez kontrol edilince bu bilgi saklanıyor.

</details>

<details>
<summary><b>0.9.67</b></summary>

- ⚡ **Büyük klasörlerde tarama daha hafif:** Klasör taranırken her dosya için ayrıca bir disk sorgusu daha yapılıyordu; artık tarama başına bir kez. Yüz binlerce dosyalı klasörlerde fark ediyor.

</details>

<details>
<summary><b>0.9.66</b></summary>

- 🛡️ **USB bellekte düzenleme kaçmıyor:** FAT32 gibi saati 2 saniyede bir yuvarlayan disklerde bir dosyayı aynı boyutta iki kez hızlıca değiştirince ikinci değişiklik görülmeyebiliyordu. Artık son birkaç saniyede değişen dosyalar her zaman yeniden okunuyor.
- 🖼️ **Yayında görüntü bozulması azaldı:** Bilgisayar ya da telefon yoğunken izlediğin yayından bir kare atlanınca sonraki kareler eksik parçayla çiziliyordu; görüntü bir sonraki tam kareye kadar lekeli ve kaymış görünüyordu. Artık o aradaki kareler atlanıyor ve hemen yeni bir tam kare isteniyor: bozuk görüntü yerine kısa bir duraklama oluyor. Kameralarda da aynısı geçerli.

</details>

<details>
<summary><b>0.9.65</b></summary>

- 🗂️ **Klasör sekmelerinin hepsi görünüyor:** Pencere en küçük boyuttayken sondaki **Silinenler** sekmesi yarıda kesiliyordu; sekmeler biraz sıkılaştı, hepsi sığıyor. Yine sığmazsa fare tekerleğiyle yana kaydırılabiliyor.

</details>

<details>
<summary><b>0.9.64</b></summary>

- 📱 **Telefonda Ekip sayfası düzgün:** Sürüm geçmişi seçenekleri (Hepsi, 3, 5, 10, 25, 50, 100) dar telefonlarda iki satıra bölünüp "100" alta tek başına düşüyordu; artık tek satırda.

</details>

<details>
<summary><b>0.9.63</b></summary>

- 💤 **Bilgisayar uykudan uyanınca senkron hemen başlıyor:** Uyanınca ağ tazeleniyor, üyelere hemen haber veriliyor ve otomatik senkronlu klasörler uyurken kaçırdıklarını alıyor; eskiden bunun için bir dakikaya kadar bekleniyordu.

</details>

<details>
<summary><b>0.9.62</b></summary>

- 📱 **Telefon öne gelince hemen çevrim içi görünüyor:** Uygulamayı arka plandan açınca ya da ağ değişince telefon diğer üyelere beklemeden haber veriyor; bekleyen değişiklikler de hemen gidip geliyor.

</details>

<details>
<summary><b>0.9.61</b></summary>

- 🎙️ **Ses kanalına girip çıkman hemen görünüyor:** Kanala girince ya da çıkınca diğer üyelere beklemeden haber veriliyor; eskiden bazen 5 saniye geç görüyorlardı, sesli bağlantı da o kadar geç kuruluyordu.

</details>

<details>
<summary><b>0.9.60</b></summary>

- 🧹 **Klasör bir an "bağlantı koptu" göstermiyor:** İki cihaz aynı anda senkronlamaya başlayınca biri diğerinin bağlantısını bırakıp kendi oturumunu sürdürüyor; bırakılan taraf bunu hata sanıp klasörü kısa süre hatalı gösteriyordu. Artık "senkronlanıyor" görünüyor, ardından senkronlandı.

</details>

<details>
<summary><b>0.9.59</b></summary>

- ⚡ **Yeni üyeye ilk bağlantı hemen kuruluyor:** Ekibe yeni katılan birinin adresi diğer üyelerden öğrenilince bağlantı tekrar deneniyor; eskiden bir sonraki tura kadar "çevrim dışı" sayılıyordu. Testte paylaşılan klasöre katılınca ilk dosya artık yaklaşık 0,3 saniyede geliyor.

</details>

<details>
<summary><b>0.9.58</b></summary>

- 🚀 **Paylaşılan klasöre katılınca dosyalar çok daha hızlı geliyor:** Katılan ve paylaşan iki cihaz aynı anda birbirine bağlanmaya çalışınca ikisi de düşüyor, artan beklemeyle yeniden deniyordu; ilk dosyalar 10-20 saniye geç geliyordu. Artık biri bekliyor, diğeri gönderiyor. Katıldığını da diğer üyelere hemen haber veriyor.
- 🧹 **Klasör bir an "hatalı" görünmüyor:** O klasörde olmayan bir üyeye boşuna bağlanmaya çalışıp "early eof" hatası göstermiyor; önce o üyenin hangi klasörlerde olduğunu soruyor.

</details>

<details>
<summary><b>0.9.57</b></summary>

- 🧠 **Önceden ısıtma artık boşuna bellek tutmuyor:** Fare menünün ya da sekmelerin üstünden sadece geçip gidiyorsa arka planda ekran hazırlanmıyor; biraz durunca başlıyor.
- ⚡ **Yayın ve ses biraz daha hafif:** Her görüntü karesinde ve ses paketinde yeni bir yazı çözücü açılmıyor; özellikle telefonda yayın izlerken çöp toplama azaldı.

</details>

<details>
<summary><b>0.9.56</b></summary>

- 📱 **Telefon yan dönünce yayın da dönüyor:** Telefonunun ekranını paylaşırken telefonu yatay çevirirsen yayın artık dik kalmıyor; izleyenler yatay görüntüyü tam boyutta görüyor, uzaktan kontrolde dokunuşlar da doğru yere düşüyor.

</details>

<details>
<summary><b>0.9.55</b></summary>

- ⚡ **Daha çok ekran önceden ısınıyor:** Sol menüdeki **Ses kanalı** satırı ve klasörün **Dosyalar**, **Geçmiş**, **Çakışmalar**, **Bu bilgisayara inenler**, **Hariç tutulanlar**, **Silinenler** sekmeleri de fareyle üstüne gelince arkada hazırlanmaya başlıyor; tıklayınca beklemeden açılıyor.

</details>

<details>
<summary><b>0.9.54</b></summary>

- 💬 **Uzun sohbet daha hızlı açılıyor:** Her yanıt alıntısı için yanıtlanan mesaj bütün listede baştan aranıyordu; yüzlerce mesajlık sohbette açılış ve her yeni mesajda yeniden çizim yavaşlıyordu. Artık tek seferlik bir dizinden bulunuyor (bilgisayarda da telefonda da).
- ⚡ **Isıtma daha akıllı:** Fareyle üstüne gelinen ekran zaten kuruluyorsa tıklayınca ikinci kez geçiş yapılmıyor, doğrudan öne geliyor.

</details>

<details>
<summary><b>0.9.53</b></summary>

- ⚡ **Sohbet ilk seferde de hemen açılıyor:** Fareyi sol menüde **Sohbet**, **Etkinlik** ya da **Ayarlar**'ın üstüne getirince o ekranın penceresi arkada gizlice kurulmaya başlıyor; tıkladığında genelde hazır oluyor. Tıklamazsan 10 dakika sonra kapanıyor. Düşük bellek modunda bu ısıtma kapalı.

</details>

<details>
<summary><b>0.9.52</b></summary>

- 🪟 **Ekranlar arası geçiş tek pencere gibi:** Sohbete, ayarlara ya da ses ekranına girerken bir pencere kapanıp yenisi açılıyor gibi görünüyordu. Artık iki pencere de kapanmıyor, gizlenip bekliyor: geri dönüşte baştan kurulmuyor, anında geliyor. Windows'un pencere açılış/kapanış animasyonu bu pencerelerde kapalı, yeni ekran da hazır olunca öne geliyor; arada beyaz parlama ya da masaüstü görünmüyor. Gizli bekleyen pencere 10 dakika kullanılmazsa kapanıyor, bellek geri dönüyor (düşük bellek modunda eskisi gibi hemen kapanıyor).
- 📱 **Telefon ekranının oranı:** Telefon ekranını paylaşırken gezinme çubuğu hesaba katılmadığı için görüntünün oranı biraz kayıyordu, uzaktan kontrolde dokunuşlar da biraz yanlış yere düşebiliyordu. Artık gerçek ekran boyutu kullanılıyor.
- 🧹 **Ana alandaki solma geri alındı:** 0.9.50'de kaydırırken kartların üstü yumuşakça kaybolsun diye eklenen solma, ana alandaki açılır listeleri, sağ tık menüsünü ve onay pencerelerini de kenarda kesebiliyordu. Kaldırıldı.

</details>

<details>
<summary><b>0.9.51</b></summary>

- 🔊 **Yayın sesi:** Bilgisayardan ekran paylaşırken o an çalan ses de (oyun, video, müzik) yayını izleyenlere gidiyor. Seçicide **Bilgisayar sesini de paylaş** kutusu var, varsayılan olarak açık. RustSync'in kendi sesi (ses kanalı, bildirimler) yakalanmıyor, yani kanaldakiler kendi seslerini yankı olarak duymuyor. Sesi sadece yayını izleyenler duyuyor; ayrı bir kaynak gibi çalınıyor. Şimdilik Windows 10 (2004) ve sonrasında, telefon kendi sesini göndermiyor ama izlerken duyuyor.
- 📱 **Telefonu uzaktan kontrol:** Telefon ekranını paylaşırken artık izin verdiğin kişi ekranına dokunabiliyor, kaydırabiliyor, yazı yazabiliyor (sağ tık geri tuşu). Bunun için Android'in **Erişilebilirlik** ayarlarından "RustSync uzaktan kontrol"ü bir kez açman ve ses ekranında **Uzaktan kontrole izin ver**'i açman gerekiyor; ikisi de varsayılan kapalı. Biri kontrol isteyince başka uygulamadaysan bildirim geliyor, izin ya da red RustSync'te. "Bundan sonra sorma" ve **Geri al** bilgisayardaki gibi çalışıyor.

</details>

<details>
<summary><b>0.9.50</b></summary>

- 🎞️ **Yayın artık donmuyor:** Ekran paylaşırken pencere değiştirince görüntü takılıyordu. Üç sebebi vardı ve üçü de düzeldi: RustSync penceresinin üstüne başka pencere gelince Windows'un tarayıcı motoru (WebView2) onu yavaşlatıyordu, artık yavaşlatmıyor; ekranın hepsi değişince gelen büyük kareler küçük gönderme kuyruğunu dolduruyordu, kuyruk iki katına çıktı; ağ yine yetişemezse kodlayıcı bit hızını o an kısıyor, 3 saniye sorun çıkmazsa yavaş yavaş geri açıyor. Yani donmak yerine bir an biraz bulanıklaşıp toparlanıyor. Görüntü beklenirken anahtar kare isteği de artık tekrarlanıyor.
- 📱 **Telefon yayını:** Telefonun kendi ekran paylaşımı sabit bit hızıyla (destekleyen telefonlarda) ve aynı ağa göre ayarlanan bit hızıyla kodlanıyor, Wi-Fi'de donmuyor. Bilgisayarda telefonun dik ekranını izlerken sadece üst yarısı görünüyordu; artık ekranın tamamı oranı korunarak sığıyor.
- 🧩 **Görüntü bozuklukları:** Kendi paylaşımına bakarken çözücü geride kalınca ara kareler atılıp sonrakiler çözülüyordu, görüntü lekeleniyordu. Artık temiz bir anahtar kare bekleniyor.
- ⚙️ **Ayarlar düzeltmeleri:** Ses kalitesi gibi açılır listeler bazı Windows'larda tıklayınca açılmıyordu; bütün açılır listeler artık uygulamanın kendi listesi (ok tuşları, Enter, Escape çalışıyor). "Sormadan kontrol"deki anahtarın topuzu yazının üstüne biniyordu, düzeldi. Kaydırınca kartlar üstte keskin kesilmek yerine yumuşakça kayboluyor.

</details>

<details>
<summary><b>0.9.49</b></summary>

- 📲 **Telefon güncellemesi kurulmazsa Chrome:** Bazı telefonlarda (Eren'in Samsung'unda) **Kur**'a basınca kurulum ekranı açılmıyordu. Artık sırayla Android'in kurulum ekranı, eski kurulum isteği ve en son APK'nın Chrome'da açılması deneniyor; Chrome indirir, bildirime basınca kurulur. Güncelleme penceresinde her zaman **Chrome ile indir** düğmesi de var. Kurulum yine açılmazsa sebebi pencerede yazıyor. Asıl sebep de bulundu ve düzeldi: uygulamanın kendi dosya paylaşım ayarı (FileProvider) APK'ya hiç girmiyordu, çünkü Tauri'nin şablonunda zaten bir tane vardı ve biz onu görünce kendimizinkini eklemiyorduk. Bu yüzden telefonda bir dosyayı başka uygulamayla açmak da çalışmıyordu; o da düzeldi. 0.9.46 ya da 0.9.48 kullanıyorsan bu sürümü bir kez elle kurman gerekiyor: GitHub'daki son sürümün altındaki `RustSync-Android.apk`'yı Chrome'da indirip aç; uygulamayı silmene gerek yok.
- 🎙️ **Mikrofon başka uygulamadaysa da sese gir:** Bilgisayarda Discord ya da tarayıcıdaki bir görüşme mikrofonu tutarken sese girince "Mikrofon açılamadı" çıkıyor ve kanala hiç girilmiyordu. Artık mikrofon sırayla daha gevşek ayarlarla, varsayılan aygıtla ve bilgisayardaki öbür mikrofonlarla deneniyor. Hiçbiri açılmazsa yine kanala giriyorsun, herkesi duyuyorsun, adının yanında **dinliyor** yazıyor ve mikrofon 3 saniyede bir arkada tekrar deneniyor; açılınca kendiliğinden konuşmaya başlıyorsun.

</details>

<details>
<summary><b>0.9.48</b></summary>

- 📷 **Kameralar düzeldi:** Kamera açınca bazen sadece açan kişi kendini görüyordu; diğerlerinin ekranında görüntü hiç çizilmiyordu (kamera kutusu, izleme listesinden önce açılınca boşta kalıyordu). Artık herkes görür. Kalite de 640x360'tan 960x540'a, 30 fps'e çıktı. Telefonda kameralar artık kırpılmadan, büyük kutularda görünüyor; bir kameraya dokununca büyür.
- ⛶ **Telefonda tam ekran:** Ekran izlerken, kontrol ederken ve kameralarda sağ üstteki düğmeyle tam ekran olur: çubuklar gizlenir, yatay bir ekranı izlerken telefon yana döner. Tam ekranda klavye ve çıkış düğmeleri köşede durur.
- 🔓 **Sormadan kontrol:** **Ayarlar → Ses ve mikrofon → Sormadan kontrol**'de seçtiğin kişiler ekranını kontrol etmek isteyince sana sorulmaz, kontrol hemen onlara geçer. İzin penceresinde **Bundan sonra … için sorma** da aynı işi yapar. Şerit yine görünür, **Ctrl+Alt+Esc** yine çalışır.
- 🎞️ **Daha akıcı ekran paylaşımı:** Kodlayıcı artık hareketli sahnelerde kare atlamıyor, daha çok işlemci çekirdeği kullanıyor ve bit hızı biraz yükseldi. İzleyen tarafta kısa takılmalarda görüntü artık anahtar kare beklemek için donmuyor.
- 💬 **Sohbet:** Bilgisayarda mesaja sağ tıklayınca telefondaki gibi menü açılır: hızlı tepkiler, **Yanıtla**, **Kopyala**, **Düzenle**, **Sil**. Telefonda uzun basma menüsüne **Kopyala** eklendi. Yanıtlanan mesaj artık yazanın renginde bir şerit, adı ve iki satıra kadar metniyle görünüyor; dokununca asıl mesaja gidip onu bir an parlatır.

</details>

<details>
<summary><b>0.9.47</b></summary>

- 📱 **Telefon ekranını paylaşıyor:** Ses kanalındayken **Ses → Görüntü → Ekranımı paylaş**. Android kendi izin penceresini açar, bütün ekranı ya da tek uygulamayı seçersin. Bilgisayardakiler ve diğer telefonlar bilgisayar ekranı izler gibi izler. Paylaşırken bildirim çubuğunda bir bildirim durur, **Durdur** oradan da çalışır; ses kanalından çıkınca paylaşım biter. Telefon uzaktan kontrol edilemediği için telefonun ekranını izleyenlerde **Kontrol iste** çıkmaz.
- ✍️ **Telefonda birlikte düzenleme:** Telefona inen bir klasördeki metin dosyasının **⋯** menüsünde **Birlikte düzenle** var. Bilgisayardakilerle aynı belgeye girersin, aynı anda yazsanız da harf kaybolmaz, dosya kendiliğinden kaydedilir. Altta **Geri al** ve **Yinele**, üstte kimlerin içeride olduğu var. İzleyici rolünde **Canlı bak** olarak açılır.
- 🔄 Telefon 0.9.46'yı kurduysa bu sürüm uygulamanın içinden gelir: üstteki sürüm hapına bas.

</details>

<details>
<summary><b>0.9.46</b></summary>

- ⬆️ **Telefon kendini güncelliyor:** Yeni sürüm çıkınca telefonun üstündeki sürüm hapı **v0.9.46 → v0.9.47** gibi değişir. Basınca APK iner, ilerlemesi görünür; kurmadan önce paket adı, sürüm ve imzanın bu uygulamayla aynı olduğuna bakılır, sonra Android'in kendi kurulum ekranı açılır. Ekip, klasörler ve ayarlar yerinde kalır. **Ekip** sekmesinin altındaki **Güncellemeye bak** ile elle de bakabilirsin. Bu sürümü bir kez elle kurman gerekiyor, sonrakiler buradan gelir.
- 🖐️ **Telefondan uzaktan kontrol daha akıcı:** Parmak değer değmez tıklamak yerine dokunup kaldırınca tıklıyor; basılı tutmak sağ tık, dokunup sürüklemek sürükleme. İki parmakla kaydırma artık yatay da çalışıyor, iki parmağı açınca görüntü yakınlaşıyor (küçük düğmelere rahat basmak için), **Sığdır** ile geri döner. Peş peşe iki dokunuş bilgisayarda çift tık sayılıyor.
- ⌨️ **Telefondan klavye:** Kontrol ederken **Klavye**'ye bas, telefon klavyesiyle yaz. Harfler karşının klavye düzeninden bağımsız gidiyor; ç, ş, ğ ve emoji olduğu gibi çıkıyor. Üstteki çubukta Esc, Tab, Ctrl, Alt, Del ve oklar var; Ctrl'e dokunup **c** yazınca karşıda Ctrl+C olur. Yazının çıkması için bilgisayarda da 0.9.46 olmalı.
- 🔗 **Telefonda tek seferlik bağlantı:** Telefona inen bir dosyanın **⋯** menüsünde **Bağlantıyla gönder** var, gönderdiklerin klasörün **⋯** menüsünde. Sana gelen bağlantıyı **Dosyalar → Bağlantıyla dosya al** ile alırsın (ekipte değilsen açılış ekranında); inen dosya bayt bayt doğrulanır, sonra açar ya da paylaşırsın.
- 🐞 **Düzeltme:** Telefonda arka plan senkronu açıkken bile "klasörler uygulama açıkken senkronlanır" yazıyordu; artık ayara göre doğru yazıyor.

</details>

<details>
<summary><b>0.9.45</b></summary>

- 🏷️ **Sürüm hep üstte:** Kullandığın sürüm numarası artık bilgisayarda da telefonda da üst çubukta hep görünüyor. Güncelleme gelince aynı yerde "v0.9.45 → yeni sürüm hazır", inerken yüzdesi ve kurulurken durumu yazıyor. Telefonun kurulum ekranında da sağ üstte duruyor.

</details>

<details>
<summary><b>0.9.44</b></summary>

- 🪟 **Pencere düğmeleri eskisi gibi:** Sağ üstteki küçült, büyüt ve kapat düğmeleri yine yuvarlak bir kapsülün içinde küçük hap düğmeler; kapat'ın üstüne gelince kırmızı oluyor.
- 😀 **Yeni tepki seçici:** Mesajın üstündeki çubukta üç hızlı tepki, yanında tam seçici; yanıtla, düzenle ve sil artık aynı çizgide ikonlar. Seçici gruplu (yüzler, eller, kalpler, işler) ve en üstte son kullandıkların. Verdiğin tepkiler seçicide işaretli, yeni tepki küçük bir zıplamayla geliyor; tepkilerin yanındaki küçük düğmeyle de ekleyebilirsin. Telefonda uzun basınca büyük hızlı tepkiler ve **+** ile aynı seçici.

</details>

<details>
<summary><b>0.9.43</b></summary>

- 📱 **Telefonda arka planda senkron:** Uygulama kapalıyken de (son kartlardan kaydırsan bile) telefondaki klasörler senkronlanmaya devam eder. Android bunu bildirim çubuğunda küçük bir RustSync bildirimiyle gösterir. **Ekip → Bu telefon → Arka planda senkron** ile kapatılabilir. Android 15 ve üstü bu iş için günde en fazla 6 saat veriyor; dolunca uygulamayı açana kadar bekler.
- 📶 **Sadece Wi-Fi:** Telefon mobil verideyken klasörler varsayılan olarak Wi-Fi'yı bekler (sohbet ve ses beklemez). Klasörün **⋯** menüsünde **Mobil veriyle senkronla** dersen önce "şu kadar inecek, indirilsin mi?" diye boyutu sorar. **Wi-Fi ve mobil veri** seçersen küçük indirmeler kendiliğinden iner, eşikten büyükler (10 MB, 50 MB, 200 MB ya da her zaman) yine sorulur. Mobil veride büyük bir dosyayı açarken de aynı soru gelir.
- 👁️ **İzleyici rolü:** Sahip, bir üyeyi **İzleyici** yapabilir: dosyalara bakar ve senkronlar ama değiştiremez. Bu uygulamada değil motorda uygulanıyor: izleyiciden gelen değişikliği ekipteki hiçbir cihaz kabul etmez, telefondan yükleyemez, birlikte düzenlemede yazamaz. İzleyicinin bilgisayarında dosyalar salt okunur olur; yine de değiştirirse dosya ekipteki hâline döner, onun yazdığı yanında "(senin değişikliğin)" kopyası olarak kalır.
- 🎚️ **Ayarlanabilir rol izinleri:** **Ekip → Roller ne yapabilir?** tablosunda sahip; izleyici, üye ve yönetici için dosya değiştirme, klasör paylaşma, dosya kilitleme ve sohbete yazma izinlerini açıp kapatır. Eski ekipler aynen çalışır (varsayılanlar eskisiyle aynı).
- 🔳 **QR ile davet:** Davet penceresinde kodun QR'ı da çıkıyor. Telefonda **Davetle katıl → QR okut** deyip kamerayı tutman yeterli, 5 kutuya yazmaya gerek yok.

</details>

<details>
<summary><b>0.9.42</b></summary>

- 🖥️ **Telefonda ekran izleme:** Ses kanalındayken **Ses** sekmesinde ekran paylaşan kişinin yanındaki **İzle** ile ekranını telefonda izlersin.
- 📷 **Telefonda kamera:** Başkalarının kameralarını görürsün; **Kamerayı aç** ile telefonun kamerası da ekibe gider (izin ilk seferde sorulur).
- 👆 **Telefondan uzaktan kontrol:** İzlediğin kişi izin verirse **Kontrol iste** ile bilgisayarını parmağınla kullanırsın: dokunmak tıklama, sürüklemek sürükleme, iki parmakla kaydırmak tekerlek. Klavye tuşları telefondan gönderilmiyor.
- 🗑️ **Silinenler:** Klasörün yeni **Silinenler** sekmesinde o klasörde silinmiş ve şu an olmayan bütün dosyalar, kimin ne zaman sildiğiyle tek ekranda. **Geri getir** dosyayı silinmeden önceki hâliyle geri koyar; birkaçını seçip birden de getirebilirsin. Telefonda klasörün **⋯** menüsünde.
- 🔎 **Klasörlerde dosya arama:** **Ctrl+K** kutusuna dosya adının bir kısmını yaz; bütün klasörlerdeki eşleşen dosyalar **Dosyalar** başlığıyla çıkar, seçince Dosya Gezgini'nde gösterilir. Telefonda **Dosyalar** sekmesinin üstündeki kutu telefondaki klasörlerde arar.
- 🖼️ **Resim farkı:** Geçmişte değişen bir resmin eski ve yeni hâli yan yana görünüyor; **Üst üste** ile sürgüyle karşılaştırabilirsin. Telefonda da resmin sürüm geçmişinde yan yana.
- 🚦 Telefonda klasörün **Hariç tutulanlar** kuralları düzenlenebiliyor; **Ekip → Bu telefon**'da yükleme ve indirme için hız sınırı var.
- 🔕 **Rahatsız etme:** Sohbet ve senkron bildirimlerini 1 saat, 3 saat, yarın sabaha kadar ya da sen kapatana kadar sustur; bu sırada sadece biri seni @ ile anınca haber gelir. **Ayarlar → Uygulama** ya da Ctrl+K; telefonda **Ekip → Bu telefon**. Telefonda sohbet sekmesi dışındayken yeni mesajlar artık kısa bir bildirimle görünüyor.

</details>

<details>
<summary><b>0.9.41</b></summary>

- 📲 **Telefonda gerçek klasör senkronu:** Telefon artık klasörlere bilgisayar gibi katılıyor. **Dosyalar**'da klasörün yanındaki **İndir** ile istediğin alt klasörleri seçip telefona indir; telefonda eklediğin, değiştirdiğin, sildiğin dosyalar herkese gider, başkalarının değişiklikleri telefona iner.
- ➕ **Telefondan dosya ekle, sil, yeniden adlandır:** Telefondaki klasörde **+** ile galeriden ya da dosyalardan ekle; var olan dosyanın üstüne asla yazılmaz, aynı ad varsa "ad (2)" olur. Dosyanın **⋯** menüsünde başka uygulamayla açma, Android'in Paylaş menüsü, sürüm geçmişi, yeniden adlandırma ve silme var.
- 🕘 **Telefonda geçmiş ve geri dönüş:** Klasör geçmişi ve dosyanın sürümleri, metin dosyalarında satır satır farkla. **Bu sürüme dön** hiçbir şeyi silmez; silinen dosyayı silinmeden önceki hâliyle geri getirir.
- ⚖️ **Telefonda çakışma:** Aynı dosya iki yerde değiştiyse her dosya için **Benimki / Onunki / İkisi de** seçilir.
- 📦 **Bu telefona inenler:** Hangi alt klasörlerin telefonda duracağını seç; kaldırdıklarının telefondaki kopyasını silip yer açabilirsin, ekipte silinmez. Telefonda kaydedilmemiş bir düzenleme varsa silmeden önce sürüm olarak saklanır.
- 📁 **Telefondan klasör paylaş:** Telefonda yeni bir klasör açıp ekiple paylaşabilirsin.
- 🔒 Telefonda da dosya kilitlenip açılabiliyor (dosyanın ⋯ menüsü); kilitli dosyanın yanında kimin kilitlediği yazıyor.
- ⏸️ Telefonda da senkronu 1 saatliğine ya da sen açana kadar duraklatabilirsin.

</details>

<details>
<summary><b>0.9.40</b></summary>

- 📱 **Telefondan ekip kur:** Telefonun açılış ekranında artık **Davetle katıl** ve **Ekip kur** var. Telefondan kurduğun ekibin sahibi telefon olur; bilgisayarları ve diğer telefonları davet kodu ile eklersin.
- 🔑 **Telefondan davet:** **Ekip** sekmesindeki **Davet et** bilgisayardakiyle aynı RS kodunu oluşturur (2 dakika, tek kullanımlık, kalan süre halkada). Kodu kopyalayabilir ya da Android'in **Paylaş** menüsüyle WhatsApp, Telegram veya SMS ile gönderebilirsin.
- 👥 **Telefonda ekip yönetimi:** Üyelerin rolleri ve katılma tarihleri görünüyor. Bir üyeye dokununca rolüne göre **Yönetici yap**, **Üyeliğe indir** ya da **Ekipten çıkar** çıkıyor. Ekip adı, "Üyeler davet edebilsin" ve saklanacak sürüm sayısı da telefondan değişiyor.
- 🔎 **Telefonda sohbette arama:** Sohbetin sağ üstündeki büyüteçle bütün geçmişte ararsın; sonuca dokununca mesaja gidilir.

</details>

<details>
<summary><b>0.9.39</b></summary>

- ⎋ Davet, sürüm geçmişi, bağlantıyla dosya gönderme ve alma pencereleri ile sohbetteki büyütülmüş görsel artık Escape ile kapanıyor; önce pencereye tıklamak gerekiyordu.

</details>

<details>
<summary><b>0.9.38</b></summary>

- 🛠️ **Klasör menüsü çalışıyor:** Hafif ekranda kenar çubuğundaki klasörün ⋯ menüsündeki seçenekler (Şimdi senkronla, Klasörü aç, Otomatik senkron, Geçmiş, Hariç tutulanlar, Klasör ayarları, Kaldır) basınca hiçbir şey yapmıyordu; artık çalışıyor.
- ⌨️ Hafif ekranda da Ctrl+Shift+1–9 ile ekipler arasında geçebiliyorsun.

</details>

<details>
<summary><b>0.9.37</b></summary>

- 🎧 **Hafif ekranda ses düğmeleri:** Ses kanalındayken kenar çubuğunda mikrofonu kapatma, sesi kapatma ve kanaldan ayrılma düğmeleri var; bunun için artık ses ekranına geçmen gerekmiyor. Ctrl+Shift+M de mikrofonu açıp kapatıyor.
- 🧹 Hafif ekrandan kanaldan ayrılınca arkada bekleyen ses penceresi de kapanıyor, bellek geri dönüyor.
- 🗂️ Gezginde sağ tıkla "sürüm geçmişi" açınca ana pencere bir an görünüp kaybolmuyor; doğrudan geçmiş ekranı geliyor.
- 📍 Uygulama tepsideyken açılan ekranlar pencerenin en son durduğu yerde açılıyor.

</details>

<details>
<summary><b>0.9.36</b></summary>

- 🎯 **Geçişte kayma yok:** Yerel ekranla web ekranı arasında gidip gelirken kenar çubuğu, başlık, sekmeler ve düğmeler artık yerinden oynamıyor; iki ekran aynı hizada.
- 📏 **Dar pencere:** Pencere daraltılınca üyeler paneli kendiliğinden kapanıyor, klasör başlığındaki düğmeler alt satıra iniyor, kartlar alt alta diziliyor ve sekmeler kaydırılabiliyor; hiçbir şey birbirinin üstüne binmiyor.
- 👥 Üyeler panelini kapattıysan ekran değişince kapalı kalıyor.
- ⌨️ **Kısayollar:** Hafif ekranda da Ctrl+K komut paleti, Ctrl+Enter senkron, Ctrl+, ayarlar, Ctrl+1–4 ekranlar çalışıyor. Arama kutusunda "Ctrl K" yazıyordu ama önceden bir şey yapmıyordu.
- 🧾 Geçmiş'teki dosya ayrıntısında düğmeler dar alanda alt satıra iniyor, "Bu hâline geri yükle" artık kesilmiyor.

</details>

<details>
<summary><b>0.9.35</b></summary>

- 📂 **Yerel pencereye sürükle bırak:** Bir klasörü yerel pencereye sürükleyince "Bırak, ekiple paylaşalım" perdesi çıkıyor, bırakınca klasör ekiple paylaşılıyor. Önceki sürümlerde yazısı vardı ama yerel pencerede çalışmıyordu.
- 🎧 **Ses kanalına tek tıkla katıl:** Yerel penceredeki "Katıl"a basınca artık doğrudan kanala giriyorsun; ikinci kez basman gerekmiyor.
- ↩️ Davet, komut paleti, hata kaydı ya da sürüm geçmişi kapanınca hafif yerel ekrana geri dönülüyor.
- 🟢 Web ekranlarında klasörlerin durum noktası açılır açılmaz doğru renkte; bir sonraki değişikliğe kadar gri kalmıyor.

</details>

<details>
<summary><b>0.9.34</b></summary>

- 🪟 **Tek pencere:** Yerel pencerede Sohbet, Etkinlik, Ayarlar ya da bir klasörün başka sekmesine basınca artık ayrı bir pencere açılmıyor; ekran aynı pencerenin yerinde, aynı boyutta değişiyor. Klasörlere ya da bir klasörün Genel sekmesine dönünce yine hafif yerel ekrana geçiliyor.
- 🧭 Web ekranlarında da kenar çubuğu ve üyeler duruyor; uygulama her ekranda aynı görünüyor.
- 📍 Pencereyi taşıyıp büyüttüysen ekranlar arasında gidip gelince yeri ve boyutu korunuyor; kapatıp tepsiden açınca da aynı yerde açılıyor.

</details>

<details>
<summary><b>0.9.33</b></summary>

- 🩹 **Windows'ta açılmama düzeltildi:** 0.9.32 Windows'ta açılışta hemen kapanıyordu; yerel pencere, ekip motoru hazır olmadan ona bakıyordu. Artık önce motor kuruluyor, sonra pencere.
- 🧪 **Windows açılış denemesi:** CI artık her gönderimde kurulumu Windows'ta gerçekten kurup açıyor; uygulama 20 saniye ayakta kalmazsa kırmızı yanıyor.

</details>

<details>
<summary><b>0.9.32</b></summary>

- 🪶 **Ana pencere artık yerel (Windows ve Linux):** Kenar çubuğu, klasör panosu, üyeler, bildirimler ve durum çubuğu WebView yerine doğrudan Rust ile ([Slint](https://slint.dev)) çiziliyor. Ölçümde pencere açıkken özel bellek 165 MB → 23 MB, süreç sayısı 3 → 1.
- 🪟 **Canlı pencere:** Sohbet, ses kanalı, ekran paylaşımı, ortak düzenleme, ayarlar ve klasörün Genel dışındaki sekmeleri (Dosyalar, Geçmiş, Çakışmalar…) ayrı bir pencerede açılıyor. O pencereyi kapatınca bellekten tamamen çıkıyor; ses kanalındaysan sadece gizleniyor, ses kesilmiyor.
- 🌐 Dil iki pencerede birlikte değişiyor; canlı penceredeki hata kayıtları ana penceredekilerle tek listede.
- 🐛 Linux'ta iki pencere kütüphanesi aynı süreçte çalışırken birinin X11 hatası öbürünü çökertebiliyordu; artık her hata kendi sahibine gidiyor.
- macOS'ta ana pencere eskisi gibi WebView.

</details>

<details>
<summary>0.9.31</summary>

- 🪶 **Az bellek modu (Windows):** Ayarlar > Uygulama'da açılır. Pencere açıkken WebView daha küçük önbellekle çalışır; karşılığında çizim ara ara biraz yavaşlayabilir. Uygulamayı yeniden başlatınca geçerli olur.
- 🪶 Windows'ta arayüzün ekran kartı işi ayrı bir süreç yerine ana süreçte yapılıyor; bir süreç ve onun belleği eksildi.
- 🪶 Bilgisayar açılınca tepside başlarken pencere artık hiç kurulmuyor; eskiden kurulup hemen kapatılıyordu. Ölçümde 163 MB → 115 MB (özel bellek 39 → 21 MB).

</details>

<details>
<summary>0.9.30</summary>

- 🐧 **Çalıştırılabilir dosyalar korunur:** Linux ve macOS'ta `chmod +x` yaptığın betik karşı tarafa da çalıştırılabilir gider; sadece izni değiştirmen de senkronlanır. Windows'ta düzenlenen bir betik bu iznini kaybetmez.
- 🐛 4 GB'tan büyük dosyalar her taramada baştan okunup özetleniyordu; büyük video klasörlerinde senkron gereksiz yere yavaşlıyordu. Artık değişmediyse dokunulmuyor.
- ⚡ **Daha akıcı arayüz:** Pencere artık ekran kartıyla çiziliyor; yeni tasarım işlemciyle çizilirken takılıyordu. Başka pencereye geçip dönünce de arayüz baştan ısınmıyor; bellek sadece pencereyi küçültünce kısılıyor.
- 🪶 **Daha az bellek:** Büyük bir dosya senkronundan sonra Linux'ta 100 MB'ı aşan şişkinlik kalıyordu (ölçümde 136 MB → 31 MB). Ortak düzenleyici, sohbet, ayarlar, ekran paylaşımı gibi ekranlar artık sadece açılınca yükleniyor (açılışta yüklenen JS 569 KB'tan 352 KB'a indi), tepsi simgesi durum değişmedikçe yeniden çizilmiyor.
- 🐛 Uygulama açılırken hâlâ kopyalanan büyük bir dosya ya da kilitli bir dosya ilk taramada atlanınca bir daha denenmiyordu; artık birkaç saniye sonra yeniden deneniyor.

</details>

<details>
<summary>0.9.29</summary>

- 💾 **Disk dolu koruması:** Gelen değişiklik diske sığmıyorsa RustSync hiçbir dosyaya dokunmadan bekler. Klasörde "Diskte yer kalmadı" yazar, ne kadar yer gerektiği görünür; biraz yer açınca kendiliğinden devam eder. Eskiden disk dolunca yarım yazılmış geçici dosyalar klasörde kalabiliyordu.
- 🐛 Seçici senkronda geri alınan bir dosya yazılırken hata olursa geçici kopyası klasörde kalıp ekibe gidebiliyordu; artık senkronun görmediği bir adla yazılıyor ve hata olursa siliniyor. Birlikte düzenlemede de yazma yarıda kalırsa geçici dosya kalmıyor.

</details>

<details>
<summary>0.9.28</summary>

- 🧹 Gönderilmeden bırakılan resim önizlemeleri ve telefonda açık kalan dosya önizlemesi artık sekme değişince bellekte kalmıyor; yarım kalan indirme de duruyor.

</details>

<details>
<summary>0.9.27</summary>

- 📸 README'deki ana ekran ve ses ayarları görüntüleri yeni görünümle güncellendi.

</details>

<details>
<summary>0.9.26</summary>

- ✨ Dosyalar sekmesi, gönderdiğin bağlantıların durumunu artık sadece bekleyen ya da inen bağlantı varken 3 saniyede bir soruyor; liste boşken boşuna sormuyor.

</details>

<details>
<summary>0.9.25</summary>

- 🐞 Etkinlik ekranı açık kaldığı sürece, hiçbir şey değişmese de 0,8 saniyede bir bütün klasörlerin geçmişini baştan okuyordu (6,5 saniyede 24 okuma). Artık yalnızca bir şey değişince okuyor (aynı sürede 6).
- 🐞 Geçmiş ekranı da senkron beklerken her dosya kaydında geçmişi yeniden okuyordu (20 kayıtta 24 okuma, şimdi 3).

</details>

<details>
<summary>0.9.24</summary>

- 🐞 Klasör ekranı açıkken, senkron beklerken her dosya kaydında tüm klasörü baştan tarıyordu (20 kayıtta 22 tarama). Artık yalnızca durum gerçekten değişince bakıyor (aynı denemede 3). Çok dosya yazan işlerde (derleme gibi) boşuna CPU ve disk harcamıyor.
- 🐞 Klasör ayarlarında, ayarlar arka planda yenilenince "Senkronlanmayacak dosyalar" kutusuna yazıp kaydetmediğin satırlar silinebiliyordu. Düzeldi.

</details>

<details>
<summary>0.9.23</summary>

- ✨ Ekip menüsünde her satırdaki kısayol yazısı kalktı (İngilizcede tarih iki satıra taşıyordu); kısayol menünün altında tek satırda yazıyor.

</details>

<details>
<summary>0.9.22</summary>

- ✨ Dünkü değişiklikler Pano'da "15 Aralık" yerine "dün" diye yazıyor, Geçmiş ekranıyla aynı. Geçen yıldan kalan tarihlerde yıl da görünüyor.

</details>

<details>
<summary>0.9.21</summary>

- ✨ Boyutlar daha sade yazıyor: "512.0 MB" yerine "512 MB", "2.0 KB" yerine "2 KB". Bilgisayarda ve telefonda aynı kural.

</details>

<details>
<summary>0.9.20</summary>

- 🐞 Küçük telefonlarda davet kodu kutularına harfler sığmıyor, "RS···" kenara yapışıyordu. Düzeldi.
- ✨ Telefon İngilizceyken alttaki ses sekmesinin adı "Audio" değil "Voice".

</details>

<details>
<summary>0.9.19</summary>

- ✨ Klasörü kaldırma düğmeleri klasör menüsünde ve ayarlarda artık aynı adı taşıyor (biri "Senkrondan çıkar", öbürü "RustSync'ten kaldır" diyordu).
- ✨ Etkinlik'te gün başlığının arkasındaki koyu şerit kalktı.

</details>

<details>
<summary>0.9.18</summary>

- 🐞 Sol üstteki ekip adının altında "2 / 3 üye çevrim içi" yazıyordu, ayarlarda ise 4 üye. Artık her yerde sen dahil sayılıyor.
- ✨ Anahtarların etrafındaki mavi parlama kalktı, daha sade duruyor. Ctrl+K menüsünde her klasörün yanında "Aç" yazmıyor; seçili satırda Enter ipucu var.
- ✨ Telefonda sohbetteki @isimler masaüstündeki gibi renkli görünüyor.

</details>

<details>
<summary>0.9.17</summary>

- 🐞 Hız sınırı testlerinden bir tanesi daha yüklü makinede arada bir boşuna kırılıyordu; o da düzeldi.
- ✨ İngilizce arayüzde Etkinlik'teki "... bilgisayarından" yazısı daha doğal okunuyor.

</details>

<details>
<summary>0.9.16</summary>

- 🐞 Dar pencerede klasör sekmelerinin adları iki satıra bölünüyordu ("Bu bilgisayara / inenler") ve Dosyalar'daki "Bağlantıyla dosya al" düğmesinin yazısı kesiliyordu. Artık tek satır; sığmazsa sekmeler yana kayıyor.
- ✨ Geniş ekranda sohbet alanı biraz daha geniş, sağda koca boşluk kalmıyor.

</details>

<details>
<summary>0.9.15</summary>

- ✨ Etkinlik'te dosya yolları Geçmiş ekranıyla aynı görünüyor (klasör soluk, dosya adı belirgin). Ekip ayarlarındaki "Üyeler davet edebilsin" anahtarının yanında da artık Açık/Kapalı yazıyor.
- 🐞 Hız sınırı testlerinden biri yüklü makinede arada bir boşuna kırılıyordu. Düzeldi.

</details>

<details>
<summary>0.9.14</summary>

- ✨ **Telefonda düzenli listeler:** Klasörler ve ses kanalındakiler de Ekip ekranı gibi tek çerçeveli bir listede; konuşan kişinin satırı hafifçe yeşilleniyor.

</details>

<details>
<summary>0.9.13</summary>

- ✨ **Telefonda dosya kartı:** Sohbetteki dosya ekleri telefonda da masaüstündeki gibi küçük bir kartla görünüyor (uzantı, ad, boyut).
- 🖼 README'deki ekran görüntüleri yeni görünümle yenilendi.

</details>

<details>
<summary>0.9.12</summary>

- 🐞 **İşlemci düzeltmesi:** Klasörde çakışma yokken Çakışmalar sekmesi açık kalırsa uygulama çakışma listesini durmadan yeniden istiyordu (boşuna işlemci ve pil). Artık sadece klasör değişince ya da gerçekten çakışma çıkınca bakıyor.

</details>

<details>
<summary>0.9.11</summary>

- ✨ **Daha sade görünüm (2. adım):** Dosyalar sekmesinde satır butonları artık sadece üzerine gelince görünüyor, boyutlar hep aynı hizada. Kenar çubuğundaki "Ekipte paylaşılan" kartı tek satıra indi. Telefonda Ekip ekranı tek parça bir liste oldu; avatarlar, renkler ve "Bugün / Dün" başlıkları masaüstüyle aynı.
- 🐞 Dosya listesinde boyut yazısı satırdan satıra kayıyordu. Düzeldi.
- 🐞 Etkinlik ve klasör özetinde sadece resim/ses gibi ikili dosyalar değişince "+0 −0" yazıyordu, tek dosyalık değişiklikte toplam iki kez görünüyordu. Artık sıfırlar yazılmıyor.
- 🐞 Klasör özetinde üst kart "2 üye", yandaki kart "3" diyordu. İkisi de artık seni de sayıyor.

</details>

<details>
<summary>0.9.10</summary>

- ✨ **Daha sade görünüm (1. adım):** Klasörün Genel ekranındaki büyük kadran, kablolar ve kayan ışıklar kalktı; yerine tek bir özet kartı geldi: solda küçük durum halkası (tıklayınca senkronlar), ortada durum, sağda bu klasördeki üyeler. Son değişiklikler artık ilk bakışta görünüyor. Alt çubuktaki tekrar eden yazılar (üye sayısı, "uçtan uca şifreli", Ctrl K) ve üstteki sürüm hapı kalktı; sürüm hapı sadece güncelleme varken çıkıyor, sürümü Ayarlar'da görürsün.
- 🐞 Linux ve macOS'ta "Windows açılınca başlat", "Dosya Gezgini'nde aç" ve Windows'a göre yazılmış kamera/mikrofon izin uyarıları çıkıyordu. Artık her sistemde kendi adıyla yazıyor (Finder, dosya yöneticisi, Sistem Ayarları).

</details>

<details>
<summary>0.9.9</summary>

- 📎 **Sohbete her şey gider:** Sohbete bir klasör sürükleyince artık "sadece dosya gönderebilirsin" uyarısı çıkmıyor; klasör alt klasörleriyle birlikte `.zip` yapılıp gönderilir. Türü ne olursa olsun her dosya gider. Ek sınırı 25 MB'tan **100 MB**'a çıktı (ekler ekibin ortak alanında herkese gider ve geçmişte kalır; daha büyükleri için paylaşılan bir klasör kullan).
- 🐞 16 MB'tan büyük ekler karşı tarafa hiç ulaşmayabiliyordu (mesaj gidiyor, dosya gitmiyordu). Düzeldi.
- 📱 **Telefondan sohbete dosya:** Telefonda sohbetteki ataş düğmesiyle fotoğraf, video ya da herhangi bir dosyayı sohbete gönder. Kutuya yazdığın metin ilk dosyanın açıklaması olur; gönderirken ilerleme görünür ve **×** ile vazgeçilir.

</details>

<details>
<summary>0.9.8</summary>

- 🐧🍎 **Linux ve macOS:** RustSync artık Linux (`.AppImage` ve `.deb`) ve macOS (Apple Silicon, `.dmg`) için de her sürümde paketleniyor. Senkron, sürüm geçmişi, ekip, sohbet, ses kanalı ve telefon bağlantısı aynı. Motorun bütün testleri artık her gönderimde macOS'ta da çalışıyor. Ekran paylaşımı, bas-konuş tuşu, Dosya Gezgini sağ tık menüsü ve cihaz anahtarının şifrelenmesi şimdilik sadece Windows'ta; Linux ve macOS'ta cihaz anahtarı sadece senin okuyabildiğin bir dosyada durur. **Bu paketler gerçek bir Linux ya da Mac bilgisayarda henüz denenmedi**, sorun görürsen bildir.

</details>

<details>
<summary>0.9.7</summary>

- 📤 **Telefondan klasöre yükle:** Telefonda **Dosyalar** sekmesinde bir klasörü açıp üstteki yukarı ok simgesine bas; telefonundaki fotoğrafları, videoları ya da herhangi bir dosyayı (birden fazla seçebilirsin) o klasöre gönder. Dosya, klasörü tutan ve açık olan bir bilgisayara doğrulanarak iner, oradan normal senkronla ekipteki herkese gider. Var olan bir dosyanın üstüne asla yazılmaz; aynı ad varsa "ad (2).jpg" olur. Dosya başına en fazla 4 GB. Bunun için klasörü tutan bilgisayarda da RustSync 0.9.7 ya da yenisi olmalı.

</details>

<details>
<summary>0.9.6</summary>

- 💬 **Yanıtla, düzenle, sil, tepki ver:** Sohbette bir mesajın üstüne gelince sağda küçük bir araç çubuğu çıkar. **↩ Yanıtla** mesajı alıntılayarak cevap verir (alıntıya tıklayınca asıl mesaja gidilir), **✎ Düzenle** kendi mesajını değiştirir (yanında "düzenlendi" yazar; boş kutuda **↑** son mesajını düzenler), **🗑 Sil** iki kez basınca siler, **☺** ile emoji tepkisi verilir; tepkiye tıklayınca sen de eklenirsin ya da geri alırsın. Kendi mesajını herkes silebilir; ekip sahibi ve yöneticiler başkasının mesajını da silebilir. Telefonda mesaja uzun basınca aynı menü açılır.
- 📱 Telefonda yeni sohbet mesajları ve ekip değişiklikleri artık uygulamayı yeniden açmadan anında görünüyor (olaylar yanlış okunuyordu).

</details>

<details>
<summary>0.9.5</summary>

- 🚦 **Hız sınırı:** **Ayarlar → Genel → Hız sınırı** ile yükleme ve indirme için ayrı ayrı KB/sn sınırı koyabilirsin; senkron internetini tamamen kaplamaz, aynı bağlantıda oyun ya da görüntülü görüşme rahat çalışır. Sınır bütün klasörlerin toplamına uygulanır, kaydettiğin an o sırada giden aktarım da yeni hıza geçer. 0 = sınırsız (varsayılan). Sınır klasör senkronuna uygulanır; ses kanalı, ekran paylaşımı ve sohbet etkilenmez.

</details>

<details>
<summary>0.9.4</summary>

- 🔎 **Sohbette arama:** Sohbetin üstündeki büyüteç ya da **Ctrl+F** ile bütün sohbet geçmişinde arayabilirsin; dosya ekleri de adlarıyla bulunur. Büyük/küçük harf ve Türkçe harf farkı yok ("subat" yazınca "Şubat" da çıkar). Bir sonuca tıklayınca sohbette o mesaja gidilir.
- @ **Bahsetme:** Mesajda `@` yazınca ekipteki kişiler önerilir; `@herkes` bütün ekibi çağırır. Senden bahsedilince bildirim gelir, RustSync arkadaysa görev çubuğunda yanıp söner, sohbet sekmesindeki sayının yanında `@` görünür ve mesaj sohbette turuncu çizgiyle işaretlenir.

</details>

<details>
<summary>0.9.3</summary>

- ⏸️ **Senkronu duraklat:** Durum çubuğundaki **Duraklat**, tepsi menüsü ya da komut paleti ile senkronu 30 dakika, 1 saat, 3 saat, yarın sabaha (08:00) kadar ya da sen sürdürene kadar durdurabilirsin. Süre dolunca kendiliğinden devam eder, uygulamayı kapatıp açsan da duraklatma kalır. Bu sırada kaydettiğin her şey yine sürüm olarak tutulur, ekip sohbeti çalışmaya devam eder; **Sürdür** deyince bekleyen değişiklikler gönderilir.

</details>

<details>
<summary>0.9.2</summary>

Kasma ve donma düzeltmeleri:

- ⚡ **Daha akıcı pencere:** Kartların ve açılan pencerelerin arkasındaki bulanıklık kaldırıldı. RustSync az bellek için ekran kartını kullanmıyor; bulanıklık her karede işlemciyle hesaplanıp pencereyi kasıyordu. Hep dönen küçük animasyonlar (çalışılan dosyanın yanındaki nokta, güncelleme işareti) birkaç kez yanıp sönüp duruyor. Windows'ta animasyonları kapattıysan RustSync'te de kapalı.
- 🧊 **Donma yok:** Sohbetteki ekleri açma ve kaydetme, klasör içeriğini listeleme ve sohbet geçmişini yükleme artık pencerenin ana iş parçacığında çalışmıyor; yavaş bir diskte ya da büyük dosyada pencere donmuyor.
- 📂 **Binlerce dosyalı klasörler:** **Dosyalar** ve **Hariç tutulanlar** listeleri (telefonda da dosya listesi) önce ilk birkaç yüz öğeyi gösteriyor, gerisi **daha göster** ile geliyor; eskiden hepsi birden çizilirken pencere donabiliyordu.
- 📜 **Büyük dosya farkları:** Geçmişte çok büyük bir dosyanın farkını açmak artık donmuyor ve belleği doldurmuyor; değişmeyen baş ve son kısım önce ayrılıyor, ekranda en fazla 5000 satır gösteriliyor.
- 💬 Uzun süre açık kalan pencerede sohbet listesi sınırsız büyümüyor.

</details>

<details>
<summary>0.9.1</summary>

Telefon uygulaması için düzeltme sürümü:

- 📱 **Ekrana tam oturuyor:** Üst çubuk artık saatin, alt sekmeler gezinme çubuğunun altında kalmıyor; durum çubuğundaki simgeler açık temalı telefonlarda da okunuyor.
- ⌨️ **Klavye:** Klavye açılınca mesaj kutusu klavyenin altında kalmıyor ve sohbet son mesajda duruyor. Eski mesajları okurken yeni mesaj gelince sayfa aşağı zıplamıyor.
- 🎬 **Büyük videolar çökertmiyor:** Fotoğraf, video ve ses dosyaları belleğe kopyalanmadan, telefona indiği yerden oynatılıyor; eskiden büyük bir video uygulamayı kapatabiliyordu. Artık 2 GB'a kadar dosya açılıyor. Önizlemeyi kapatınca indirme duruyor, aynı dosyayı tekrar açınca kaldığı yerden devam ediyor.
- 🧹 **Önbellek sınırı:** Açılan dosyalar en fazla 1 GB yer kaplıyor; dolunca en eski açılanlar kendiliğinden siliniyor.
- 🔄 **Uykudan dönüş:** Uygulama arka plandan dönünce ya da Wi-Fi ile mobil veri arasında geçiş olunca bağlantılar hemen tazeleniyor, sohbet güncelleniyor.
- ◀️ **Geri tuşu:** Önce açık dosya ve klasör kapanıyor, sonra Dosyalar sekmesine dönülüyor; ana sayfada iki kez basınca uygulama kapanıyor.

</details>

<details>
<summary>0.9.0</summary>

- 🖱️ **Uzaktan kontrol:** Ekran paylaşımını izlerken **Kontrol iste**'ye bas. Paylaşan kişide RustSync'in kendi penceresi açılır; o **İzin ver** demeden tek bir tıklama bile gitmez. İzin verince paylaşılan ekranı farenle ve klavyenle kullanırsın. Paylaşan kişi **Kontrolü geri al** ile ya da her an **Ctrl+Alt+Esc** ile kontrolü anında geri alır; yayını bitirmek de kontrolü kapatır.
- ✍️ **Birlikte düzenleme:** Yeni **Dosyalar** sekmesinde bir metin dosyasını aç, **Birlikte düzenle**. Aynı dosyayı açan herkes aynı anda yazar, her kişinin imleci kendi rengi ve adıyla görünür. Dosyayı tek bir bilgisayar kaydeder, diğerlerine her zamanki senkronla gider; böylece aynı dosya iki yerden yazılıp çakışmaz. 1 MB'a kadar metin dosyaları için.
- 🔗 **Ekip dışına tek seferlik dosya bağlantısı:** Bir dosyayı ekipte olmayan birine göndermek için **Dosyalar**'da dosyayı seç, **Bağlantıyla gönder**, süresini seç (1 saat, 1 gün ya da 7 gün). `RSL1-` ile başlayan bağlantıyı gönder. Dosya sunucuya yüklenmez: doğrudan senin bilgisayarından, uçtan uca şifreli gider ve bir kez indirildikten sonra bağlantı kapanır. Ayrıntılar aşağıda, [Tek seferlik dosya bağlantısı](#tek-seferlik-dosya-bağlantısı) bölümünde.
- 📷 **Ses kanalında kamera:** Alt çubuktaki kamera düğmesiyle kameranı aç. Kamerası açık olanın adının yanında kamera simgesi çıkar; ona ya da açık kamera sayısını gösteren **Kameraları göster** düğmesine tıklayınca görüntüleri büyük alanda izlersin. Görüntü, ekran paylaşımı gibi sadece izleyenlere ve şifreli gider.
- 📱 **Android uygulaması:** Telefonundan ekibe katıl; paylaşılan klasörlerdeki dosyalara ekipteki bilgisayar üzerinden bak (fotoğraf, video, ses ve metin dosyaları uygulamanın içinde açılır), sohbete yaz ve ses kanalına katıl. Telefon klasörleri indirmez, yer kaplamaz. Ayrıntılar [Telefon (Android)](#telefon-android) bölümünde.
- 🔑 **Daha kısa ve daha güvenli davet kodu:** Kod artık **RS** ile başlıyor ve 5 kutucuktan oluşuyor (eskiden 15 kutuydu). **2 dakika** geçerli, tek kullanımlık; 5 yanlış denemede kendiliğinden kapanıyor. Katılırken kodu kutulara yazman ya da bütün olarak yapıştırman yeterli, kutular kendiliğinden dolar. Eski `OS1-` kodlar da hâlâ çalışır.
- 🖥️ **Daha anlaşılır izleme ekranı:** Kimin ekranını izlediğin, görüntü kalitesi ve kontrolün kimde olduğu üst şeritte yazıyor; izleme ekranından çıkmadan başka yayına geçebilirsin.
- 🧪 **Daha sıkı testler:** Yeni özelliklerin her biri için testler eklendi (birlikte düzenlemede yazılanların kaybolmaması, bağlantıyla 24 MB'lık ve 40 farklı boyutta dosyanın bayt bayt aynı inmesi, yarıda kalan indirmenin devam etmesi, telefonun dosyaları doğrulayarak açması). 2 ve 3 cihazlı rastgele stres testleri bu sürüm için her biri 300 farklı senaryoyla çalıştırıldı; eski sürüm temizliği açıkken senkronun takılabildiği nadir bir durum bulunup düzeltildi.

</details>

</details>

<details>
<summary>0.8'de gelenler</summary>

- ⚡ **Seçici artık kasmıyor (0.8.2):** Seçici açıkken arka plandaki bulanıklık ve animasyonlar duruyor, önizlemeler sırayla ve sadece görünen kartlar için, üç saniyede bir yenileniyor. RustSync'in kendi penceresi önizlenmiyor, çünkü bu arayüzü her seferinde dondurup baştan çizdiriyordu. Küçültme de daha hızlı bir yöntemle yapılıyor.
- 🖥️ **RustSync'in kendi paylaşım seçicisi:** Ekran düğmesine basınca artık Windows'un ve tarayıcının sade listesi değil, uygulamanın kendi penceresi açılır. Pencereler ve ekranlar ayrı sekmelerde, canlı küçük önizlemeleri ve uygulama simgeleriyle listelenir. Simge durumundaki pencereler de görünür. Kaliteyi ve kare hızını aynı pencerede seçersin; **Enter** ya da çift tıklama paylaşımı başlatır.
- 🚫 **Altta açılan paylaşım çubuğu yok:** Paylaşırken ekranın altında açılan "paylaşılıyor" çubuğu ve görev çubuğundaki ayrı pencere kalktı. Yakalama ve kodlama artık RustSync'in içinde yapılıyor.
- 🔁 **Kaynağı değiştir:** Yayını bitirmeden başka bir pencereye ya da ekrana geç; izleyenlerin yayını kesilmez.
- 🔔 **Yayın bitince haber:** Paylaştığın pencereyi kapatırsan yayın kendiliğinden biter ve bunu söyleyen bir bildirim çıkar.
- 🪶 **Kimse izlemiyorsa iş yok:** Görüntü sadece biri izlerken ya da sen kendi yayınına bakarken kodlanır. Önizlemeler sadece seçici açıkken üretilir, kapatınca bellekten çıkar.
- 🕘 **Sürüm geçmişi:** Dosya Gezgini'nde herhangi bir dosyaya sağ tıkla → **RustSync: Sürüm geçmişi**. Ya da uygulamada **Geçmiş**'te dosyaya sağ tıkla. Dosyanın bütün sürümleri gün gün, kimin değiştirdiğiyle birlikte listelenir; tek tıkla farkı gör, tek tıkla geri dön. Geri dönmek hiçbir şeyi silmez: şu anki hâl de geçmişte durur. Silinmiş bir dosyayı da silinmeden önceki hâliyle geri getirebilirsin.
- ⏯️ **Kaldığı yerden devam eden aktarım:** Büyük bir dosya giderken bağlantı koparsa ya da bilgisayar kapanırsa aktarım baştan başlamaz, kaldığı yerden sürer. Gelen her parça doğrulanır; eksik ya da bozuk veri asla dosyaya yazılmaz. Kenar çubuğunda ve ana ekranda ne kadarının tamamlandığını gösteren ilerleme çubuğu var.
- 🔔 **Senkron bildirimleri:** Dosyaların karşıya giderken "karşı tarafa yükleniyor", bitince "yüklendi, senkron tamamlandı" der; karşıdan gelenler için de "bu bilgisayara geldi" yazar.
- 🎙️ **Daha temiz ses:** Klavye tıkırtısı filtresi konuşmuyorken tuş seslerinin mikrofonu açmasını engeller. **Bas-konuş** (push-to-talk): istediğin tuşa ya da farenin yan tuşuna bas, konuş; pencere arkadayken de çalışır. Konuşanın yanında küçük bir ses dalgası oynar.
- 📡 **Yayında rozeti:** Ekran paylaşan herkesin adının yanında **YAYINDA** yazar, ekipteki herkes görür. Rozete tıklayıp yayını izlersin. Kendi rozetine tıklayınca küçük bir pencere açılır: **Yayınımı izle** ile başkalarının ne gördüğünü küçük önizlemede, **Büyük izle** ile tam alanda izlersin. Önizleme kapalıyken ek bellek ya da işlemci harcanmaz.
- 🚀 **Akıcı yayın başlangıcı:** Görüntü kodlayıcı artık ayrı bir iş parçacığında çalışıyor; yayını açarken arayüzdeki kısa kasma gitti.
- 🔐 **Cihaz anahtarı Windows ile korunuyor:** Bilgisayarının RustSync kimliği artık Windows'un kendi şifrelemesiyle (DPAPI) saklanıyor; ayar dosyası başka bir bilgisayara ya da kullanıcıya kopyalansa işe yaramaz. Güncelleyince kendiliğinden geçer, hiçbir şey kaybolmaz.
- 🧪 **Sıfır dosya kaybı testleri:** İkili, boş, büyük, Türkçe/Japonca/emoji adlı ve 260 karakteri aşan yollu dosyaların bit bit aynı gittiği; aktarım yarıda kesilip uygulama yeniden açılınca dosyanın bozulmadan tamamlandığı; iki kişinin aynı anda yaptığı değişikliklerin hiçbirinin kaybolmadığı yeni testlerle doğrulanıyor.
- ✨ **Yeni güncelleme ekranı:** Güncellerken klasik kurulum penceresi yerine uygulamanın kendi ekranı açılır: logo, ilerleme çubuğu ve sürüm notları. Kurulum arkada sessizce yapılır, uygulama kendiliğinden yeniden açılır. İlk kurulum sihirbazı da yeni logoyla yenilendi. (Bu ekran 0.8.0'dan sonraki güncellemelerde görünür.)
- 🎨 **Yeni logo:** Uygulama simgesi, tepsi simgeleri, kurulum dosyası ve uygulama içi logo yenilendi.
- ☕ **Destek ol:** **Ayarlar → Genel**'de Patreon sayfasını tarayıcıda açan bir **Destek ol** düğmesi var.
</details>

<details>
<summary>0.7'de gelenler</summary>

- 🖥️ **Ekran paylaşımı:** Ses kanalındayken alt çubuktaki ekran düğmesine bas, kaliteyi (720p ya da 1080p) ve kare hızını (15, 30, 45, 60) seç, paylaşacağın ekranı ya da pencereyi seç. Aynı anda birden fazla kişi paylaşabilir; kimi izleyeceğini sen seçersin. Kareler sadece izleyenlere gider, kimse izlemiyorsa ağ kullanılmaz.
- 🔒 **Dosya kilidi:** Bir dosyayı kilitlediğinde ekipteki diğer herkeste salt okunur olur, sen açana kadar kimse üstüne kaydedemez. İlk kilitleyen kazanır; kilidi zorla açmayı sadece sahip ve yöneticiler yapabilir. Kilit kendiliğinden kalkmaz. Klasörün **Genel** sekmesinden ya da **Geçmiş**'teki dosyadan kilitle.
- 📥 **Bu bilgisayara inenler (seçici senkron):** Klasörün yeni sekmesinden hangi alt klasörlerin ve dosyaların bu bilgisayara ineceğini kutucuklarla seç. Seçim sadece senin bilgisayarın için geçerlidir; işaretini kaldırdığın şey burada kalır ama artık güncellenmez, ekipte kimseden silinmez. Yeni eklenenler varsayılan olarak iner.
- 📈 **Etkinlik:** Son 7 günde kimin hangi dosyada ne değiştirdiği, zaman sırasıyla ve satır sayılarıyla. Kişiye ya da klasöre göre süz, dosyaya tıklayıp farkını gör. Kısayol: **Ctrl+3**.
- 📏 **Klasör boyutu:** **Genel** sekmesinde dosyaların ve geçmişin ne kadar yer kapladığı.
- 🧯 **Hata izleme:** Bir şey ters giderse sağ alttaki **Hatalar** düğmesi kırmızıya döner; tıklayınca ne olduğu listelenir.
- 🗂️ Klasörü sadece kendi bilgisayarından kaldırmak ya da paylaşımı herkes için kapatmak için klasör menüsüne **RustSync'ten kaldır** eklendi. Sohbete dosya sürükleyince önce mesajın altına eklenir, yazını yazıp birlikte gönderirsin.
</details>

<details>
<summary>0.6'da gelenler</summary>

- 🦀 **Yeni ad: RustSync.** OtonomSync artık RustSync. Güncelleme kendiliğinden geçer: ekiplerin, klasörlerin, geçmişin ve ayarların olduğu gibi kalır, eski kurulum kaldırılır, "Windows açılınca başlat" ayarı aktarılır.
- 👥 **Birden fazla ekip:** Aynı bilgisayarda istediğin kadar ekibe üye ol. Kenar çubuğunun en üstündeki ekip adına tıkla, listeden ekibini seç ya da **Ekip ekle** ile yeni ekip kur veya davetle katıl. Kısayol: **Ctrl+Shift+1…9**. Aynı anda yalnızca seçili ekip senkronlanır; diğer ekiplerin değişiklikleri o ekibe geçince gelir. Uygulama hep en son seçtiğin ekiple açılır.
- 🧠 Daha az bellek: arayüz düşük bellek modunda çalışır, pencere arka plandayken önbelleklerini bırakır.

</details>

<details>
<summary>0.5'te gelenler</summary>


- 📎 **Sohbette dosya, fotoğraf ve sesli mesaj:** Ataş düğmesiyle ya da sohbet ekranına sürükleyerek 100 MB'a kadar dosya ya da klasör (`.zip` olarak) gönder, panodan fotoğraf yapıştır. Mikrofon düğmesine basıp sesli mesaj kaydet. Fotoğraflar büyütülerek açılır, sesli mesajlar dalga çubuğuyla oynatılır, dosyalar tek tıkla kaydedilir.
- 🛡️ **Ekip rolleri ve yetkiler:** Ekibi kuran **Sahip**, istediğini **Yönetici** yapabilir. Üye çıkarmak, ekip adını ve kurallarını değiştirmek yöneticilere ait; üyelerin davet edip edemeyeceğini ekip belirler. Ayarlar → **Ekip** sekmesi baştan tasarlandı.
- 🗜️ **Geçmiş artık şişmiyor:** Ekip, her dosyanın son kaç sürümünün saklanacağını seçer (3, 5, 10, 25, 50, 100 ya da hepsi). Eski sürümler uygulama boştayken temizlenir; dosyaların şu anki hâli ve son 48 saat her zaman korunur, senkron bozulmaz.
- 🔑 **Yeni davet kodu:** `OS1-` ile başlayan, 5'li gruplara ayrılmış kod. Her yeni kod baştan sona farklıdır, bilgisayarının adresi kodun içinde şifreli durur ve eksik kopyalanırsa katılmadan önce fark edilir.
- 🎧 **Kendini duy:** Ses kanalındayken alt çubuktaki kulak düğmesiyle kendi sesini dinleyip ekibin seni nasıl duyduğunu kontrol edebilirsin.
- 🌐 **İngilizce arayüz:** Ayarlar → Genel → **Dil**.
- 🪟 **Yeni başlık çubuğu:** Sürüm rozeti pencere düğmelerinin yanında; güncelleme varsa rozet "Güncelle"ye dönüşür, indirirken dolar. Pencere düğmeleri yenilendi.
- ✨ Geçmişte modern **+/−** göstergeleri, baştan tasarlanan **Hariç tutulanlar** ekranı, daha küçük ve hızlı derleme.
</details>

<details>
<summary>0.4'te gelenler</summary>


- ✨ **Baştan tasarlanan arayüz:** Tek kenar çubuğunda ekip, bölümler, klasörler ve ses kanalı. Senkron düğmesi kronograf kadranına dönüştü: çentikler geri sayımı ve durumu gösteriyor. Yeni yazı tipleri, daha sakin ve düzenli ekranlar.
- ⌨️ **Komut paleti ve kısayollar:** **Ctrl+K** ile her klasöre ve komuta yazarak ulaş. **Ctrl+Enter** senkronlar, **Ctrl+1/2/3** bölümler arasında geçer, **Ctrl+,** ayarları açar, **Ctrl+Shift+M** mikrofonu kapatıp açar.
- 📊 **Durum çubuğu:** Altta kaç üyenin çevrim içi olduğu, süren aktarım ve ses durumu her an görünüyor.
- 🗄️ **Açık veritabanı koruması:** Bir program SQLite veritabanını (`.db`, `.sqlite`) açık tutarken yarım hâli gönderilmiyor, karşıdaki açık veritabanının üzerine yazılmıyor. Program kapanınca son hâli gidiyor. `-wal`, `-shm`, `-journal` günlükleri hiç senkronlanmıyor.
- 🖼️ **Görev çubuğu simgesi:** Bazı bilgisayarlarda görünmeyen simge düzeltildi.
</details>

<details>
<summary>0.3.3'te gelenler</summary>


- 🚫 **Hariç tutulanlar sekmesi:** Klasördeki dosya ve klasörleri gez, hangisinin senkronlandığını, hangisinin hangi kural yüzünden hariç tutulduğunu gör. Birini ya da topluca seçip **Hariç tut** / **Dahil et**. Kuralları listeden topluca kaldır, yeni kural ekle.
- 🔔 **Bildirimler toparlandı:** Aynı kişinin mesajları tek bildirimde birleşir, en fazla 4 bildirim görünür ve hepsi kendiliğinden kapanır. Sürekli değişen dosyalar tek tek değil, ortak klasörüyle tek öneri olarak gelir ("Hariç tut" tüm klasörü kapsar).
- 🧹 **Önbellekler varsayılan olarak hariç:** `__pycache__/`, `*.pyc`, `.venv/`, `.next/` gibi her çalıştırmada değişen klasörler artık senkronlanmaz.
- 🎧 **Bluetooth kulaklıkla ses:** Bluetooth kulaklıkta mikrofon açılınca Windows stereo çıkışı susturuyordu; ses artık kendiliğinden kulaklığın "Kulaklık (…)" çıkışından veriliyor.
- 🩺 **Ses bağlantı tanısı:** Üye başına gönderilen/alınan paket, bağlantı hatası ve **Tanıyı kopyala**.
</details>

<details>
<summary>0.3.2'de gelenler</summary>


- 🧭 **Daha sade arayüz:** Ayarlar artık bölümlere ayrıldı (Genel, Ses ve mikrofon, Ekip, Klasörler). Üye paneli üstteki düğmeyle açılıp kapanıyor, dar pencerede kendiliğinden gizleniyor.
- 📂 **Ekipte paylaşılan klasörler:** Kimin paylaştığı ve kimin senkronladığı görünüyor. Senkronunu durdurduğun kendi klasörün "Sen paylaşmıştın · Yeniden katıl" olarak çıkıyor; **×** ile paylaşımı herkes için kapatabiliyorsun.
- ➕ **Katılmak kolay:** Dolu bir klasör seçersen içinde klasörün adıyla yeni bir klasör açılıp oraya iniyor; oradaki dosyalarına dokunulmuyor.
- 🗑️ **Senkrondan çıkarırken seçim:** "Sadece bu bilgisayarda durdur" ya da "Paylaşımı herkes için kapat". İkisinde de dosyaların yerinde kalıyor.
- 🛠️ Ses ayarlarında taşan aygıt listeleri ve diğer arayüz hataları düzeltildi.
</details>

<details>
<summary>0.3.1'de gelenler</summary>


- 📦 **Büyük dosyalar sorunsuz:** İki tarafta aynı anda büyük dosya varken senkronun takılması düzeltildi. Aktarım sırasında **gönderilen / alınan MB** görünür. Hâlâ kopyalanan dosya yarım gönderilmez, bitince gider.
- ☁️ **OneDrive ve kilitli dosyalar senkronu durdurmaz:** Okunamayan dosya (OneDrive'da "yalnızca çevrimiçi", başka programda açık) atlanır, eski hâli korunur, ne yapman gerektiği ekranda yazar ve kendiliğinden yeniden denenir.
- 🗂️ **Daha rahat klasör yönetimi:** Klasörlerin altında canlı durum satırı, **⋯ menüsü** ve sağ tık (senkronla, Dosya Gezgini'nde aç, otomatik senkron, geçmiş, ayarlar, çıkar), klasörü pencereye **sürükleyip bırakarak** paylaşma, geçmişte **Klasörde göster**.
- 🎚️ **Ses ayarları:** Mikrofon ve hoparlör seçimi, giriş/çıkış ses düzeyi, mikrofon testi ve kendini duyma, giriş hassasiyeti (otomatik ya da elle), gürültü bastırma / yankı engelleme / otomatik kazanç, ses kalitesi, üye başına ses düzeyi, bildirim sesleri.
- 🔊 **Ses bağlantısı düzeltmesi:** Windows'ta ses motorunun sessiz başlaması ve bağlantının kurulamaması giderildi; kimin bağlı, kimin "bağlanıyor" olduğu görünür.
</details>

<details>
<summary>0.3'te gelenler</summary>

Discord tarzı ses kanalı, tek tıkla güncelleme (**Şimdi güncelle**), kullanım lisansı.
</details>

<details>
<summary>0.2'de gelenler</summary>

Ekip modu (sınırsız üye, sohbet, "kim hangi dosyada" göstergesi), süreli ve tek kullanımlık davet kodları, klasör başına otomatik senkronu kapatma, geçmişte dosya başına **+eklenen / −silinen** satır sayısı ve çok sayıda veri güvenliği düzeltmesi.
</details>

</details>

## Özellikler

### 👥 Ekip

| | |
|---|---|
| **Ekip modu** | Davet koduyla istediğin kadar üye ekle. Klasörler kanal gibi listelenir; her klasöre katılmak zorunlu değil. |
| **Kim neyle uğraşıyor** | Üye listesinde herkesin çevrim içi olup olmadığını ve **henüz göndermediği değişikliklerin hangi dosyalarda olduğunu** görürsün. Aynı dosyaya girmeden önce haber verirsin, çakışma hiç çıkmaz. |
| **Sohbet** | Ekip içi mesajlaşma, okunmamış sayacıyla. Dosya, fotoğraf ve sesli mesaj gönderilebilir. Mesajlar da diğer her şey gibi doğrudan ve şifreli gider. |
| **Roller** | Sahip, yönetici ve üye. Kim üye çıkarabilir, kim davet edebilir, kurallar kimde: hepsi Ayarlar → Ekip'te. |
| **Ses kanalı** | Discord tarzı, Opus ile sıkıştırılmış, uçtan uca şifreli ses. Gürültü bastırma, klavye tıkırtısı filtresi ve bas-konuş; mikrofon/hoparlör seçimi, hassasiyet ve üye başına ses düzeyi ayarlanır. Kanaldayken pencereyi kapatsan bile görüşme sürer. |
| **Kamera** | Ses kanalında kameranı aç; görüntü sadece izleyenlere ve şifreli gider. |
| **Ekran paylaşımı** | 720p ya da 1080p, 60 fps'e kadar. Uygulamanın kendi seçicisiyle pencere ya da ekran seç (önizlemeli), yayını kesmeden kaynağı değiştir. Paylaşanın adında **YAYINDA** rozeti; kendi yayınını da izleyebilirsin. Görüntü H.264 ile sadece biri izlerken kodlanır ve sadece izleyenlere gider. |
| **Uzaktan kontrol** | İzleyen kontrol ister, paylaşan izin verirse ekranı farenle ve klavyeyle kullanır. Paylaşan her an geri alır (**Ctrl+Alt+Esc**). |
| **Birlikte düzenleme** | Bir metin dosyasını aynı anda birden fazla kişi düzenler, herkesin imleci görünür. |
| **Telefon** | Android uygulamasıyla dosyalara bak, sohbet et, ses kanalına katıl. |

### 🛡️ Senkron ve güvenlik

| | |
|---|---|
| **Otomatik ya da elle** | Kaydedince 20 sn'lik sayaç başlar, değişiklik durunca gönderilir. İstersen klasör başına kapat: o zaman sen **Senkronla**'ya basmadan hiçbir şey gidip gelmez. |
| **Sürüm geçmişi** | Her senkron bir sürüm. Dosya Gezgini'nde sağ tık → **RustSync: Sürüm geçmişi** ile bir dosyanın bütün sürümlerini gör, tek tıkla geri dön. Tüm klasörü de eski hâline döndürebilirsin. Geri yükleme geçmişi silmez. Ekip isterse her dosyanın sadece son N sürümü saklanır, geçmiş şişmez. |
| **Akıllı birleştirme** | Farklı satırlardaki değişiklikler kendiliğinden birleşir. Aynı satırdaysa iki sürüm yan yana gelir: **Benimki**, **Onunki**, **İkisi de** ya da **Düzenle**. |
| **Sıfır veri kaybı** | Kaydettiğin dosya senkron sırasında asla ezilmez. Dosyalar bayt bayt aynen aktarılır. 2 ve 3 cihazlı rastgele stres testleriyle doğrulanır. |
| **Disk dolu koruması** | Gelen değişiklik diske sığmıyorsa hiçbir dosyaya dokunulmaz, yarım dosya kalmaz. Yer açılınca senkron kendiliğinden sürer. |
| **Az bellek modu** | Windows'ta pencere açıkken daha az RAM için WebView'i küçük önbellekle çalıştırır. Ayarlar'dan açılır. |
| **İzinler korunur** | Linux ve macOS'ta çalıştırılabilir dosyalar (betikler) karşı tarafa da çalıştırılabilir gider. Windows'ta düzenlenen dosya bu iznini kaybetmez. |
| **Doğrudan ve şifreli** | Bilgisayarlar [iroh](https://iroh.computer) (QUIC) ile birbirine bağlanır. Port açmak gerekmez, aynı ağda olmanız gerekmez, trafik uçtan uca şifreli. Cihaz anahtarın Windows'ta Windows'un kendi şifrelemesiyle (DPAPI) korunur. |
| **Tek seferlik bağlantı** | Ekip dışındaki birine dosyayı süreli, tek kullanımlık ve şifreli bir bağlantıyla doğrudan kendi bilgisayarından gönder. Sunucuya hiçbir şey yüklenmez. |
| **Büyük dosyalar** | Gigabaytlık dosyalar parça parça gider; bağlantı koparsa kaldığı yerden devam eder, her parça doğrulanır. İlerleme çubuğu ve "yükleniyor / yüklendi / senkron tamamlandı" bildirimleri. Okunamayan dosya senkronu durdurmaz, atlanır ve yeniden denenir. |
| **Projene karışmaz** | Klasöre `.git` ya da gizli dosya koymaz. Geçmiş `%APPDATA%\RustSync` altında durur, kendi Git deponuz varsa ona dokunulmaz. |

### 🪶 Hafiflik

Rust çekirdek. Boştayken **~17 MB RAM**, açık ağ oturumu ya da sürekli çalışan zamanlayıcı yok. Windows ve Linux'ta ana pencere WebView'siz, doğrudan Rust ile çizilir; pencere açıkken bile özel bellek **~23 MB** (eskiden 165 MB). Sohbet, ses, ayarlar gibi ekranlarda aynı pencere WebView ile çizilir; klasörlere dönünce WebView bellekten tamamen çıkar. O ekranlar açıkken WebView2 düşük bellek modunda çalışır (ekran kartı süreci yok, tek arayüz süreci). Ses kanalı da sadece içindeyken çalışır.

## Ekranlar

| Ekran paylaşımı seçicisi | Yayındayken |
|---|---|
| <img src="docs/images/ekran-paylasimi.png" alt="Kendi ekran paylaşımı seçicisi" /> | <img src="docs/images/yayin.png" alt="YAYINDA rozeti ve kendi yayınını izleme penceresi" /> |
| **Bir dosyanın sürüm geçmişi** | **Geçmiş: dosya başına satır değişimi** |
| <img src="docs/images/surum-gecmisi.png" alt="Tek dosyanın bütün sürümleri ve farkı" /> | <img src="docs/images/gecmis.png" alt="Geçmiş ekranı" /> |
| **Çakışma çözücü** | **Ekip sohbeti** |
| <img src="docs/images/cakisma.png" alt="Çakışma ekranı" /> | <img src="docs/images/sohbet.png" alt="Sohbet ekranı" /> |
| **Ses kanalı** | **Ses ayarları** |
| <img src="docs/images/ses.png" alt="Ses kanalında konuşan ve yayın yapan üyeler" /> | <img src="docs/images/ses-ayarlari.png" alt="Ses ve mikrofon ayarları" /> |
| **Klasör yönetimi ve aktarım ilerlemesi** | **Ekipte paylaşılan klasörler** |
| <img src="docs/images/klasor-yonetimi.png" alt="Klasör menüsü, aktarım ilerlemesi ve atlanan dosyalar" /> | <img src="docs/images/klasorler.png" alt="Katılabileceğin klasörler, yeniden katıl ve paylaşımı kapat" /> |
| **Davet kodu** | **Hariç tutulanlar** |
| <img src="docs/images/invite.png" alt="Davet penceresi" /> | <img src="docs/images/haric.png" alt="Hariç tutulanlar: dosya listesi ve kurallar" /> |
| **Ekip rolleri ve kuralları** | |
| <img src="docs/images/ekip.png" alt="Ekip ayarları: üyeler, roller ve sürüm saklama sınırı" /> | |

## Kurulum

1. [**Son sürümü indir**](https://github.com/Watercityli/rustsync/releases/latest): `RustSync_x.y.z_x64-setup.exe` dosyasını indir ve çalıştır. Yönetici izni istemez.
2. Mavi **"Windows bilgisayarınızı korudu"** ekranı çıkarsa **Ek bilgi** → **Yine de çalıştır**. Kurulum dosyası ücretli bir kod imzalama sertifikası taşımadığı için çıkar, bir kez görünür.
3. Lisansı onayla, **Masaüstü kısayolu oluştur** işaretli kalsın, **Bitir**.

Gereksinim: Windows 10 ya da 11. WebView2 Windows 11'de hazır gelir; Windows 10'da eksikse kurulum kendisi indirir.

**Linux:** Aynı sayfadaki `RustSync_x.y.z_amd64.AppImage` dosyasını indir, çalıştırılabilir yap (`chmod +x RustSync_*.AppImage`) ve aç. Kendini güncelleyebilen sürüm budur. Ubuntu/Debian'da istersen `.deb` paketini de kurabilirsin (`sudo apt install ./RustSync_*.deb`), ama `.deb` kendini güncelleyemez; yeni sürümü elle kurarsın. Tepsi simgesi için masaüstünün AppIndicator desteği olmalı (GNOME'da "AppIndicator" eklentisi).

**macOS (Apple Silicon, M1 ve sonrası):** `RustSync_x.y.z_aarch64.dmg` dosyasını aç, RustSync'i **Uygulamalar** klasörüne sürükle. Uygulama Apple'ın ücretli geliştirici imzasını taşımadığı için ilk açılışta "doğrulanamadı" uyarısı çıkar: **Sistem Ayarları → Gizlilik ve Güvenlik → Yine de Aç**. "Hasar görmüş" derse Terminal'de bir kez `xattr -dr com.apple.quarantine /Applications/RustSync.app` çalıştır. Intel Mac'ler için paket yok.

Linux ve macOS paketleri her sürümde otomatik derleniyor ama henüz gerçek bilgisayarlarda denenmedi.

Bir kez kurman yeterli: sonraki sürümleri uygulama kendisi bulur ve **Şimdi güncelle** der.

**Telefon:** Android uygulaması aynı sayfada `RustSync-Android.apk` olarak duruyor. Kurulumu [Telefon (Android)](#telefon-android) bölümünde.

## Kullanım

### 1. Ekip kur ya da katıl

<img src="docs/images/welcome.png" width="640" alt="Karşılama ekranı" />

- **Ekibi kuran:** Ekip adını yaz, **Ekibi kur**.
- **Katılan:** Sana gelen davet kodunu **Davetle katıl** kutusuna yapıştır, **Katıl**.

### 2. Üye davet et

1. Sağ üstteki **Davet et**'e bas, **Kodu kopyala**. Kod **RS** ile başlar ve 5 kutudan oluşur.
2. Kodu güvendiğin bir yoldan gönder (WhatsApp, Discord…).
3. Karşı taraf kodu karşılama ekranındaki 5 kutuya yazar ya da bütün olarak yapıştırır. Katılınca pencerede "… ekibe katıldı" yazar.

Kod **2 dakika** geçerli ve **tek kullanımlık**; 5 yanlış denemede kendiliğinden kapanır. Kodun içinde 115 bitlik rastgele bir sır var: tahmin edilmesi pratikte imkânsız, kod tutulsa bile 2 dakika sonra işe yaramaz. Bağlanma adresi ve eşleşme anahtarı bu sırdan türetilir, kodun kendisi ağda hiç gönderilmez. Süresi dolunca pencere bunu gösterir; **Yeni kod** eskisini geçersiz kılar ve her yeni kod tamamen farklıdır. Varsayılan olarak ekipteki herkes davet edebilir; sahip ya da yöneticiler bunu **Ayarlar → Ekip**'ten sadece yöneticilere bırakabilir. Yeni üyeyi herkes otomatik tanır.

### 3. Klasör paylaş

- **Paylaşan:** Sol alttaki **Klasör paylaş** → klasörü seç (ör. `robot-projesi`). Ya da klasörü Dosya Gezgini'nden pencereye **sürükle bırak**.
- **Diğerleri:** Klasör, kenar çubuğunda **Ekipte paylaşılan** altında (hiç klasörün yoksa ana ekranda) belirir. **Katıl**'a bas ve bir yer seç: boş bir klasör seçersen içerik oraya iner, dolu bir klasör seçersen içinde klasörün adıyla yeni bir klasör açılır.
- **Paylaşımı kapatmak:** Klasörü paylaşan (ya da bir yönetici), **⋯ → RustSync'ten kaldır… → Kaldır ve paylaşımı herkes için kapat** ile ya da listedeki **×** ile klasörü ekip listesinden kaldırabilir. Dosyalara ve zaten senkronlayanların kopyalarına dokunulmaz.

### Birden fazla ekip

Kenar çubuğunun en üstündeki ekip adına tıklayınca ekiplerin listelenir. Birine tıklayınca (ya da **Ctrl+Shift+1…9**) o ekibe geçersin: senkron, sohbet ve ses o ekibe döner, birkaç saniye sürer. **Ekip ekle** yeni bir ekip kurmanı ya da davet koduyla katılmanı sağlar; vazgeçersen önceki ekibine dönersin.

- Aynı anda yalnızca seçili ekip çalışır. Diğer ekiplerin üyeleri o sırada sana bağlanamaz; değişiklikler sen o ekibe geçince karşılıklı gider.
- Bir klasör aynı anda tek bir ekipte senkronlanabilir.
- Uygulama her açılışta en son seçtiğin ekiple başlar.

### 4. Çalış

- Dosyayı kaydettiğinde halkada 20 saniyelik geri sayım başlar, bitince değişiklik ekibe gider. Kaydetmeye devam ettikçe sayaç baştan başlar.
- Üye listesinde bir ismin altında yeşil noktalı dosya görürsen o kişinin o dosyada **henüz göndermediği** değişikliği var demektir.
- Kapalı bir bilgisayar açılınca bekleyen değişiklikler kendiliğinden gider. Başka bir üye çevrim içiyse değişikliği o da iletir.
- **Otomatik senkron** anahtarını kapatırsan klasör elle moda geçer; hazır olunca **Senkronla**'ya basarsın.

<img src="docs/images/manual.png" width="640" alt="Elle senkron modu" />

Klasörün üzerine sağ tıklayınca ya da **⋯** düğmesine basınca kısayollar açılır: şimdi senkronla, Dosya Gezgini'nde aç, otomatik senkronu aç/kapat, geçmiş, klasör ayarları, senkrondan çıkar.

> **OneDrive uyarısı:** Ekip klasörünü OneDrive'ın eşitlediği bir yere (çoğu bilgisayarda Masaüstü ve Belgeler) koyma. OneDrive kapalıyken "yalnızca çevrimiçi" dosyalar okunamaz. RustSync bu dosyaları atlayıp uyarır, ama en iyisi klasörü `C:\Projeler` gibi bir yere almak.

Pencereyi kapatmak uygulamayı kapatmaz, tepside çalışmaya devam eder. Tamamen çıkmak için tepsi simgesine sağ tıkla → **Çıkış**.

| Tepsi simgesi | Anlamı |
|---|---|
| 🟢 Yeşil | Her şey senkron |
| 🔵 Mavi | Değişiklik bekliyor ya da aktarılıyor |
| 🔴 Kırmızı | Çakışma ya da hata var, uygulamayı aç |
| ⚪ Gri | Ekipte çevrim içi kimse yok |

### Sohbet

Yaz, Enter'a bas. Ek göndermek için ataş düğmesini kullan, dosyaları sohbete sürükle ya da fotoğrafı yapıştır. Mikrofon düğmesine bir kez basınca sesli mesaj kaydı başlar; **Gönder** ya da **Vazgeç**. Klasör sürüklersen `.zip` olarak gider. Ekler en fazla 100 MB; daha büyük dosyalar için paylaşılan bir klasör kullan.

Bir mesaja cevap vermek, onu düzenlemek, silmek ya da emojiyle tepki vermek için üstüne gel; sağda çıkan araç çubuğunu kullan (telefonda mesaja uzun bas). Silinen mesajın yerinde "Bu mesaj silindi" yazar; ama sohbet de RustSync'in sürüm geçmişinde tutulduğu için silinen yazı ekibin bilgisayarlarındaki geçmişten tamamen kazınmaz, bunu bilerek paylaş. Eski sürümü kullanan üyeler yanıtları düz mesaj olarak görür, düzenleme ve tepkileri görmez.

Eski bir mesajı bulmak için sohbetin üstündeki büyüteci ya da **Ctrl+F**'yi kullan. Birine seslenmek için `@` yazıp adını seç; `@herkes` ekipteki herkese haber verir. Senden bahsedilince bildirim gelir ve pencere arkadaysa görev çubuğunda yanıp söner.

### Ses kanalı

1. Sol alttaki **Ses kanalı** → **Katıl**. İlk seferde Windows mikrofon izni isteyebilir.
2. Kanaldakiler altta listelenir, konuşanın avatarı yeşil halkayla yanar. Bir üyenin adına tıklayıp sesini kısıp açabilirsin.
3. Alttaki çubuktan mikrofonu kapat/aç, sesi kes, 👂 ile kendi sesini duy (kulaklıkla), ⚙ ile ses ayarlarını aç ya da kanaldan ayrıl.

**Bas-konuş:** Ayarlar → **Ses ve mikrofon** → **Bas-konuş**'u aç, **Tuş:** yanındaki düğmeye basıp istediğin tuşa ya da farenin yan tuşuna bas. Tuşu basılı tuttuğun sürece sesin gider; pencere arkadayken de çalışır. **Klavye seslerini engelle** açıkken (varsayılan) konuşmuyorken tuş vuruşları mikrofonu açmaz.

**Ses ayarları** (Ayarlar → **Ses ve mikrofon** sekmesi): mikrofon ve hoparlör seçimi, giriş/çıkış ses düzeyi, **Mikrofonu test et** ve **Kendimi duy**, giriş hassasiyeti (göstergedeki çizginin altındaki sesler gönderilmez), gürültü bastırma, yankı engelleme, otomatik kazanç, ses kalitesi ve üye başına ses düzeyi. Bir üye "bağlanıyor" olarak kalırsa altta **Bağlantı tanısı** neyin gidip gelmediğini gösterir.

5–6 kişiye kadar rahat çalışır.

### Ekran paylaşımı

1. Ses kanalına katıl, alt çubuktaki ekran düğmesine bas. RustSync'in paylaşım seçicisi açılır.
2. **Pencereler** ya da **Ekranlar** sekmesinden paylaşacağın şeyi seç; her birinin canlı önizlemesi ve simgesi görünür. **Kalite** (720p / 1080p) ve **Kare hızı** (15 / 30 / 45 / 60) seç, **Paylaşmaya başla** (ya da çift tıkla, Enter'a bas).
3. Paylaşan kişinin adının yanında **YAYINDA** rozeti, altında **Ekranını izle** belirir; rozet üye listesinde de görünür. Rozete ya da düğmeye tıklayınca izlemeye başlarsın. Birden fazla kişi paylaşıyorsa izleme ekranının üstünden kimi izleyeceğini seç. **F** ya da çift tıklama tam ekran, **Esc** izlemeyi bırakır.
4. **Kendi yayınını izlemek için** kendi adına ya da **YAYINDA** rozetine tıkla: küçük pencerede **Yayınımı izle** önizlemeyi açar, **Büyük izle** izleme alanında gösterir, **Kaynağı değiştir** seçiciyi yeniden açar (yayın kesilmez), **Yayını bitir** paylaşımı kapatır.

Paylaştığın pencereyi kapatırsan yayın kendiliğinden biter ve bildirim çıkar. Yavaş bilgisayarlarda ya da zayıf bağlantıda 720p ve 30 fps daha akıcıdır.

### Kamera

Ses kanalındayken alt çubuktaki kamera düğmesine bas. İlk seferde Windows kamera izni isteyebilir. Kamerası açık olanların adının yanında kamera simgesi çıkar; simgeye ya da **Kameraları göster**'e tıklayınca görüntüler büyük alanda açılır. Kendi kameranı açınca kendi görüntün de görünür. Kimse izlemiyorsa görüntü gönderilmez.

### Uzaktan kontrol

1. Birinin ekranını izlerken izleme ekranının üst şeridindeki **Kontrol iste**'ye bas.
2. Paylaşan kişide RustSync'in kendi **Kontrol isteği** penceresi açılır: **İzin ver** ya da **Reddet**. İzin verilmeden hiçbir tıklama ya da tuş gitmez.
3. Kontrol sendeyken üst şeritte "Kontrol sende" yazar; paylaşılan ekranı kendi farenle ve klavyenle kullanırsın. **Kontrolü bırak** ile bırakırsın.
4. Paylaşan kişi **Kontrolü geri al**'a basarak ya da her an **Ctrl+Alt+Esc** ile kontrolü anında geri alır. Yayın biterse ya da kanaldan çıkılırsa kontrol de kapanır.
5. **Sormadan kontrol:** Güvendiğin kişilere her seferinde izin vermek istemezsen **Ayarlar → Ses ve mikrofon → Sormadan kontrol**'de o kişiyi **Tam yetki** yap (ya da izin penceresinde **Bundan sonra … için sorma**'yı işaretle). O kişi **Kontrol iste**'ye basınca pencere çıkmaz, kontrol hemen ona geçer. Liste sadece o bilgisayarda geçerlidir; şerit yine görünür, **Ctrl+Alt+Esc** yine çalışır. Başkası o an kontrol ediyorsa elinden alınmaz, istek normal sorulur.

Kontrol sadece paylaşılan pencerenin ya da ekranın içinde çalışır. Windows'un yönetici izni isteyen pencerelerine (UAC) tıklama gönderilemez.

### Birlikte düzenleme

1. Klasörün **Dosyalar** sekmesini aç, bir metin dosyası seç (kod, not, `.md`, `.txt`…).
2. **Birlikte düzenle**'ye bas. Aynı dosyayı açan herkesin yazdıkları anında birbirine görünür, her kişinin imleci adıyla ve rengiyle durur.
3. Değişiklikler kendiliğinden kaydedilir. Dosyayı ekipten tek bir bilgisayar diske yazar ve üst şeritte kimin yazdığı görünür; diğerlerine her zamanki senkronla gelir. Böylece aynı dosya iki yerden yazılıp çakışmaz.

1 MB'a kadar metin dosyalarında çalışır. Oturumdayken dosyayı başka bir programda (ör. Not Defteri) değiştirirsen o değişiklik de belgeye işlenir, kaybolmaz.

### Tek seferlik dosya bağlantısı

Ekipte olmayan birine bir dosya göndermek için:

1. **Dosyalar** sekmesinde dosyayı seç, **Bağlantıyla gönder**.
2. Süreyi seç (**1 saat**, **1 gün** ya da **7 gün**), **Bağlantı oluştur**, **Kopyala**. Bağlantı `RSL1-` ile başlar.
3. Bağlantıyı karşı tarafa gönder. Gönderdiğin bağlantılar **Dosyalar**'daki **Gönderdiğin bağlantılar** listesinde durur: bekliyor, indirildi, süresi doldu ya da iptal. İstediğin zaman **İptal et**.

**Alan kişinin ihtiyacı olanlar:**

- RustSync **0.9.0 ya da üstü**. Ekibe katılması, hesap açması gerekmez.
- Karşılama ekranındaki **Bağlantıyla dosya al**'a (ya da ekipteyse **Dosyalar → Bağlantıyla dosya al**'a) basıp bağlantıyı yapıştırır. Dosyanın adı ve boyutu görünür, **İndir** der. Dosya **İndirilenler** klasörüne iner; aynı adda dosya varsa üstüne yazılmaz, `ad (2).uzantı` olarak kaydedilir.

**Bilmen gerekenler:**

- Dosya senin bilgisayarından gider, sunucu yok. İndirme bitene kadar bilgisayarın açık ve RustSync çalışıyor olmalı.
- Bağlantı tek kullanımlık: dosya eksiksiz indirilip karşı taraf doğruladıktan sonra kapanır. İndirme yarıda kalırsa aynı bağlantıyla kaldığı yerden devam edilir.
- Bağlantıyı oluşturduktan sonra dosyayı değiştirirsen bağlantı çalışmaz; yenisini oluştur.
- Aktarım uçtan uca şifreli. İnen dosyanın her baytı gönderilenle karşılaştırılır; tutmazsa dosya kaydedilmez. Bağlantıda yanlış anahtarla 5 deneme yapılırsa bağlantı kilitlenir.

### Telefon (Android)

1. [Son sürümün](https://github.com/Watercityli/rustsync/releases/latest) altındaki `RustSync-Android.apk` dosyasını telefonuna indir ve kur (Android 8 ya da üstü). Telefon bilinmeyen kaynaktan kurulum için izin isteyebilir.
2. Ekipteki bir cihazda **Davet et**'e bas, telefonda adını yaz ve RS ile başlayan kodu 5 kutuya gir. Ya da telefonda **Ekip kur** sekmesinden yeni bir ekip kur; telefon ekibin sahibi olur.
3. Alttaki sekmeler: **Dosyalar**, **Sohbet**, **Ses**, **Ekip**.

- **Telefona indir (gerçek senkron):** Bir klasörün yanındaki **İndir**'e bas, istemediğin üst klasörlerin işaretini kaldır, **Telefona indir**. Klasör bilgisayardaki gibi senkronlanır: telefonda **+** ile eklediğin fotoğraf ve dosyalar, sildiğin ya da adını değiştirdiğin dosyalar herkese gider; başkalarının değişiklikleri telefona iner. Dosyaya dokununca uygulamada açılır, **⋯** menüsünde **Başka uygulamayla aç**, **Paylaş**, **Sürüm geçmişi**, **Yeniden adlandır** ve **Sil** var. Klasörün **⋯** menüsünde **Şimdi senkronla**, **Yeni klasör**, **Klasör geçmişi**, **Bu telefona inenler** (hangi alt klasörlerin telefonda duracağı; kaldırdıklarının kopyasını silip yer açabilirsin, ekipte silinmez), otomatik senkron ve **Telefonda senkronu bırak** var. Çakışma olursa her dosya için **Benimki / Onunki / İkisi de** seçilir (satır satır birleştirme bilgisayarda). Telefondan yeni klasör de paylaşabilirsin: **Telefondan klasör paylaş**. Klasörler uygulamanın kendi alanında durur (`Android/data/dev.egun.rustsync/files/RustSync`) ve **Ekip → Bu telefon → Arka planda senkron** açıksa uygulama kapalıyken de senkronlanır (bildirim çubuğunda küçük bir bildirim durur); kapalıysa uygulama açıkken senkronlanır.
- **Dosyalar (indirmeden bakma):** İndirmediğin klasörleri yine eskisi gibi gezersin. Dosyalar telefona inmez; açtığın dosya ekipteki, o klasörü tutan ve açık olan bir bilgisayardan doğrulanarak gelir. Fotoğraf, video, ses ve 2 MB'a kadar metin dosyaları uygulamanın içinde açılır. 2 GB'a kadar dosya açılır. Açılanlar en fazla 1 GB'lık bir önbellekte durur (dolunca en eskiler silinir), **Ekip → Açılan dosyaların önbelleğini temizle** ile hepsi silinir. Klasörü tutan bilgisayarların hepsi kapalıysa bunu söyler.
- **Yükleme:** Bir klasörün içindeyken üstteki yukarı ok simgesine bas ve telefondan dosya seç. Seçilenler sırayla gider: önce telefonda hazırlanır, sonra bilgisayara gönderilir; her birinin ilerlemesi listede görünür, istersen ✕ ile vazgeçersin. Dosya klasörü tutan açık bir bilgisayara iner (özeti tutmazsa atılır), aynı ad varsa yeni bir ad alır, sonra senkronla herkese gider. Geçmişte o dosyayı ekleyen olarak o bilgisayar görünür. En fazla 4 GB.
- **Sohbet:** Ekip sohbetini okur ve yazarsın; fotoğraf eklerini açarsın. Sağ üstteki büyüteçle bütün sohbet geçmişinde ararsın.
- **Ses:** Ses kanalına katılırsın; mikrofon izni ilk seferde sorulur. Uygulama arka plana alınınca Android sesi kesebilir.
- **Kurallar ve hız:** Telefondaki klasörün **⋯** menüsünde **Hariç tutulanlar** (ekipteki herkes için geçerli kurallar) var; **Ekip → Bu telefon → Hız sınırı** ile mobil veride yükleme ve indirme hızını sınırlarsın.
- **Silinenler ve arama:** Telefondaki klasörün **⋯** menüsünde **Silinenler** var: silinen dosyalar tek dokunuşla geri gelir. **Dosyalar** sekmesinin üstündeki kutu telefondaki bütün klasörlerde dosya adıyla arar. Bir resmin sürüm geçmişinde eski ve yeni hâli yan yana görünür.
- **Görüntü:** Ses kanalındayken **Ses** sekmesindeki **Görüntü** bölümünden ekran paylaşanı **İzle**, kameraları gör ya da **Kamerayı aç** ile telefonun kamerasını göster (kamera izni ilk seferde sorulur). İzlediğin kişi izin verirse **Kontrol iste** ile bilgisayarını parmağınla kullanırsın: dokunmak tıklama, basılı tutmak sağ tık, dokunup sürüklemek sürükleme, iki parmakla kaydırmak tekerlek, iki parmağı açmak yakınlaştırma. **Klavye** ile telefon klavyesinden yazarsın; harfler karşının klavye düzeninden bağımsız gider (ç, ş, ğ, emoji de). Üstteki tuş çubuğunda Esc, Tab, Ctrl, Alt, Del ve oklar var; Ctrl'e dokunup **c** yazınca karşıda Ctrl+C olur.
- **Tek seferlik bağlantı:** Telefona inen bir klasördeki dosyanın **⋯** menüsünde **Bağlantıyla gönder** var; bilgisayardakiyle aynı `RSL1-` bağlantısı, dosya bu telefondan gider. Klasörün **⋯** menüsündeki **Gönderdiğin bağlantılar**'da durumlarını görür, iptal edersin. Sana gönderilen bağlantıyı **Dosyalar → Bağlantıyla dosya al** (ekipte değilsen açılış ekranının altında) ile alırsın; inen dosyayı açar ya da paylaşırsın.
- **Güncelleme:** Yeni sürüm çıkınca üstteki sürüm hapı **v0.9.46 → v0.9.47** gibi değişir. Basınca APK iner, imzası bu uygulamayla aynı mı diye bakılır, sonra Android'in kendi kurulum ekranı açılır. İlk seferde Android, RustSync'in uygulama kurmasına izin vermeni ister. **Ekip** sekmesinin altındaki **Güncellemeye bak** ile elle de bakarsın.
- **Ekranını paylaş:** Ses kanalındayken **Ses → Görüntü → Ekranımı paylaş**. Android önce kendi izin penceresini açar (bütün ekran ya da tek uygulama seçebilirsin); paylaşırken bildirim çubuğunda bir bildirim durur, **Durdur** oradan da çalışır. Görüntü 30 fps, uzun kenarı en çok 1280 piksel. Ses kanalından çıkınca paylaşım biter.
- **Birlikte düzenle:** Telefona inen bir klasördeki metin dosyasının **⋯** menüsünde **Birlikte düzenle** var. Bilgisayardakiyle aynı oturuma girersin; ikiniz aynı anda yazsanız da hiçbir harf kaybolmaz, dosya kendiliğinden kaydedilir. Altta **Geri al** ve **Yinele** var, üstte kimlerin içeride olduğu görünür. İzleyici rolündeysen **Canlı bak** olarak açılır, yazamazsın.
- **Ekip:** Bilgisayardaki Ekip ayarlarının aynısı. **Davet et** ile RS kodunu oluşturur, kopyalar ya da Android'in **Paylaş** menüsüyle (WhatsApp, Telegram…) gönderirsin. Bir üyeye dokununca yönetici yapabilir ya da ekipten çıkarabilirsin (rolüne göre). Ekip adını, üyelerin davet edip edemeyeceğini ve kaç eski sürüm saklanacağını buradan değiştirirsin.

Telefon 0.9.51'den beri uzaktan kontrol edilebiliyor. 0.9.99'dan beri bunun için ayrı küçük bir ek gerekiyor (RustSync Kontrol; Play Protect ana uygulamayı engellemesin diye). Ses ekranındaki **Eki indir** ile kurup Android'in Erişilebilirlik ayarlarından "RustSync Kontrol"ü açman ve ses ekranında **Uzaktan kontrole izin ver**'i açman gerekir; yoksa telefonun ekranını izleyenlerde **Kontrol iste** çıkmaz. Uygulama içi güncelleme 0.9.46'dan beri var; 0.9.45 ya da daha eskiyi bir kez elle güncellemen gerekir. 0.9.45'ten eski APK'lar geçici anahtarla imzalandığı için onları önce kaldırman gerekir.

### Dosya kilidi

Başkasıyla aynı dosyada çakışmak istemiyorsan dosyayı kilitle: klasörün **Genel** sekmesinde **Kilitli dosyalar → Dosya kilitle…**, ya da **Geçmiş**'te dosyayı açıp **Kilitle**. Dosya diğerlerinde salt okunur olur; sen **Kilidi aç** diyene kadar öyle kalır. Kilit sende kalmışken ulaşılamıyorsan sahip ya da bir yönetici **Zorla aç** diyebilir.

### Bu bilgisayara inenler

Klasörün **Bu bilgisayara inenler** sekmesinde ekipteki her alt klasör ve dosya bir kutucukla listelenir. Kutucuğu kaldırdığın şey bu bilgisayara inmez ve güncellenmez; buradaki kopyası yerinde kalır, silsen bile ekipte silinmez. Kutucuğu geri işaretleyince ekibin son hâli iner. Bu seçim **Hariç tutulanlar**'dan farklıdır: hariç tutma ekipteki herkes için geçerlidir, bu ise sadece senin bilgisayarın için.

### Aynı satırı değiştirdiyseniz

1. **Çakışmalar** sekmesinde kırmızı bir sayı belirir.
2. Her parça için **Benimki**, **Onunki**, **İkisi de** ya da **Düzenle**'yi seç.
3. **Uygula**. Sonuç ekibe gider.

### Eski bir sürüme dönmek

**Tek bir dosya için en kolayı:** Dosya Gezgini'nde dosyaya sağ tıkla → **RustSync: Sürüm geçmişi** (Windows 11'de önce **Daha fazla seçenek göster**). RustSync açılır, dosyanın bütün sürümleri listelenir; birine tıklayıp farkını gör, **Bu sürüme dön**. Uygulamada **Geçmiş**'te dosyaya sağ tıklayarak da açabilirsin.

Tüm klasör için:

1. **Geçmiş** sekmesinde her sürümün altında hangi dosyada kaç satır eklenip silindiği yazar.
2. Dosyaya tıkla, farkı gör.
3. **Bu hâline geri yükle** ya da tüm klasör için **Bu sürüme döndür**. Döndüğün hâl de yeni bir sürüm olur, istersen geri alırsın.

**Silinen bir dosyayı geri getirmek:** Klasörün **Silinenler** sekmesinde o klasörde silinmiş ve şu an olmayan her dosya, kimin ne zaman sildiğiyle listelenir. **Geri getir** dosyayı silinmeden önceki hâliyle geri koyar; birkaçını işaretleyip **Seçilenleri geri getir** de diyebilirsin.

**Resim değiştiyse:** Geçmişte ya da sürüm geçmişinde bir resme (png, jpg, webp, gif, svg…) tıklayınca eski ve yeni hâli **Yan yana** görünür; **Üst üste** seçip sürgüyle aradaki farkı karşılaştırırsın.

### Dosya aramak

**Ctrl+K** ile açılan kutuya dosya adının bir kısmını yaz: komutların altında **Dosyalar** başlığıyla bütün klasörlerdeki eşleşen dosyalar çıkar, seçince dosya Dosya Gezgini'nde gösterilir. Telefonda **Dosyalar** sekmesinin en üstündeki arama kutusu telefondaki klasörlerde arar.

### Rahatsız etme

**Ayarlar → Uygulama → Rahatsız etme** (ya da Ctrl+K → "rahatsız") ile sohbet ve senkron bildirimlerini 1 saat, 3 saat, yarın sabaha kadar ya da sen kapatana kadar susturursun. Bu sırada sadece biri seni @ ile anınca ya da @herkes yazınca haber gelir; okunmamış sayısı yine artar, hiçbir mesaj kaybolmaz. Telefonda **Ekip → Bu telefon → Rahatsız etme**.

### Senkronu duraklatmak

Yavaş bir bağlantıdaysan ya da bir süre dosyaların gitmesini istemiyorsan durum çubuğundaki **Duraklat**'a bas (ya da tepsi simgesine sağ tıklayıp **Senkronu duraklat**). Süreyi seç: 30 dakika, 1 saat, 3 saat, yarın sabaha kadar ya da sen sürdürene kadar. Duraklatılmışken hiçbir klasör gönderip almaz ama kaydettiğin her şey sürüm olarak tutulur; ekip sohbeti etkilenmez. Tek bir klasörü yine de şimdi senkronlamak istersen klasördeki **Şimdi senkronla** çalışır. Süre dolunca ya da **Sürdür**'e basınca bekleyenler gönderilir.

Tamamen durdurmak yerine sadece yavaşlatmak istersen **Ayarlar → Genel → Hız sınırı**'na yükleme ve indirme için KB/sn yaz (ör. 512 KB/sn ≈ 4 Mbit). Sınır bütün klasörlerin toplamı içindir, kaydedince hemen uygulanır ve uygulama kapanıp açılınca da kalır; 0 sınırı kaldırır.

### Disk dolarsa

Gelen değişiklikler diske sığmıyorsa RustSync o klasörde hiçbir dosyaya dokunmaz; yarım yazılmış dosya ya da bir kısmı gelmiş bir kısmı gelmemiş klasör olmaz. Klasörde **Diskte yer kalmadı** yazar, ne kadar yer gerektiği ve ne kadar boş olduğu görünür (sistemin rahat çalışması için 64 MB pay bırakılır), tepsi simgesi kırmızıya döner. Biraz yer açınca dakikada bir yapılan denemede ya da **Şimdi senkronla**'ya basınca senkron kaldığı yerden sürer. Sadece silme gelirse disk dolu olsa bile uygulanır, çünkü yer açar.

### Güncelleme

Uygulama açılışta yeni sürüm olup olmadığına bakar; **Ayarlar → Güncellemeleri denetle** ile elle de bakabilirsin. Yeni sürüm varsa başlık çubuğundaki sürüm rozeti **Güncelle**'ye dönüşür; basınca uygulamanın kendi güncelleme ekranı açılır, indirme ilerlemesini ve sürüm notlarını gösterir, kurulumu arkada sessizce yapıp kendiliğinden yeniden açılır. Dosyaların, geçmişin ve ayarların olduğu gibi kalır.

### Senkronlanmayan dosyalar (Hariç tutulanlar)

Klasördeki **Hariç tutulanlar** sekmesi klasörünü dosya dosya gösterir: her satırda "Senkronlanıyor" ya da "Hariç · kural" yazar. Etikete tıklayarak tek tek, ya da kutucuklarla seçip **Hariç tut** / **Dahil et** ile topluca değiştirebilirsin. Sağdaki (dar pencerede alttaki) **Kurallar** listesinden kuralları topluca kaldırabilir, yenisini ekleyebilirsin. Kurallar ekipteki herkes için geçerlidir ve hariç tutmak hiçbir yerde dosya silmez.

`node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `.vs/`, `.idea/`, veritabanı günlükleri (`*.db-wal`, `*.db-shm`, `*.db-journal`), `__pycache__/`, `*.pyc`, `.venv/`, `venv/`, `.next/`, `.pytest_cache/`, `*.tmp`, `desktop.ini`, `Thumbs.db` ve `~$*` zaten hariç (istersen **Dahil et** ile açabilirsin). Kuralları elle yazmak istersen **Ayarlar → Klasörler → Senkronlanmayacak dosyalar** alanına ya da klasör kökündeki `.rustsyncignore` dosyasına `.gitignore` sözdizimiyle yaz. Zaten senkronlanan bir dosyayı sonradan hariç tutarsan kimsede silinmez, son hâlinde kalır.

## Nasıl çalışır?

```mermaid
flowchart LR
    A["Dosyayı kaydet"] --> B["20 sn sayaç<br/>(ya da Senkronla)"]
    B --> C["Yerel sürüm<br/>(geçmişe eklenir)"]
    C --> D{"Ekipte çevrim içi<br/>biri var mı?"}
    D -- yok --> W["Bekler, biri gelince gider"]
    D -- var --> E["Şifreli doğrudan bağlantı<br/>(iroh / QUIC)"]
    E --> F{"Aynı satır mı?"}
    F -- hayır --> G["Otomatik birleşir"]
    F -- evet --> H["Çakışma ekranı:<br/>sen seçersin"]
    G --> I["Herkesin klasörü güncellenir"]
    H --> I
```

Her klasörün geçmişi bilgisayarında, klasörün dışında küçük bir Git deposu olarak tutulur. Senkron sırasında iki taraf sadece eksik sürümleri birbirine gönderir. Diske yazmadan önce dosyanın sen dokunmadan önceki hâliyle aynı olduğu kontrol edilir; değilse yazılmaz ve senin değişikliğin bir sonraki turda birleştirilir. Ayrıntılar [Mimari](docs/MIMARI.md) ve [Güvenlik](docs/GUVENLIK.md) belgelerinde.

## Sık sorulanlar

<details>
<summary><b>Yanlışlıkla bir dosyayı sildim, geri gelir mi?</b></summary>

Evet. **Geçmiş** sekmesinde silindiği sürümü bul, dosyaya tıkla, **Dosyayı geri getir**.
</details>

<details>
<summary><b>"Bulut dosyası sağlayıcısı çalışmıyor" ya da "N dosya okunamadı" diyor.</b></summary>

Klasör OneDrive'ın eşitlediği bir yerde ve bazı dosyalar sadece bulutta duruyor. OneDrive'ı başlat ya da dosyaya sağ tıklayıp **Bu cihazda her zaman tut**'u seç. Kalıcı çözüm: klasörü OneDrive dışına (ör. `C:\Projeler`) taşıyıp **⋯ → Senkrondan çıkar** ve yeni yerden yeniden paylaş. Atlanan dosyaların eski hâlleri korunur, kimsede silinmez.
</details>

<details>
<summary><b>Geçmiş çok yer kaplıyor, ne yapabilirim?</b></summary>

Sahip ya da bir yönetici **Ayarlar → Ekip → Sürüm geçmişi**'nden her dosyanın kaç eski sürümünün tutulacağını seçer (ör. 10). Uygulama boştayken fazlası temizlenir ve ne kadar yer açıldığı bildirilir. Dosyaların şu anki hâli ve son 48 saatin sürümleri her zaman korunur. Temizlenen bir sürüm geçmişte görünmeye devam eder ama içeriği açılamaz.
</details>

<details>
<summary><b>Farklı şehirlerdeysek de çalışır mı?</b></summary>

Evet. iroh önce bilgisayarları doğrudan bağlamayı dener, olmazsa ücretsiz bir aktarma (relay) sunucusundan geçer. İki durumda da trafik uçtan uca şifreli; aktarma sunucusu içeriği göremez.
</details>

<details>
<summary><b>Bir üye ekipten çıkarılırsa ne olur?</b></summary>

Üyeleri sahip ve yöneticiler çıkarabilir (yönetici, sahibi çıkaramaz). Çıkarılan üye artık kimseye bağlanamaz. Onun bilgisayarındaki dosyalar ve geçmiş olduğu gibi kalır. Kendin **Ayarlar → Ekipten ayrıl** dersen de dosyaların yerinde durur, sadece senkron durur.
</details>

<details>
<summary><b>Davet kodu çalışmıyor.</b></summary>

Kod 2 dakika geçerli ve tek kullanımlık; 5 yanlış denemede kapanır. Kutular kodun biçimini hemen kontrol eder; eksik ya da yanlış harf varsa katılmadan önce söyler. `OS1-` ile başlayan eski kodlar ve 0.4 ve öncesinin uzun kodları da hâlâ çalışır. Tamamını kopyaladığından ve davet edenin uygulamasının açık olduğundan emin ol. Olmazsa **Yeni kod** iste.
</details>

<details>
<summary><b>Ses gelmiyor ya da mikrofonum çalışmıyor.</b></summary>

1. İki tarafın da en son sürümde olduğundan emin ol.
2. **Ayarlar → Ses ve mikrofon → Mikrofonu test et**: konuşunca çubuk yeşile dönmeli. Dönmüyorsa doğru mikrofonu seç ya da hassasiyeti düşür.
3. Windows **Ayarlar → Gizlilik ve güvenlik → Mikrofon** altında masaüstü uygulamalarının mikrofona erişimi açık olmalı.
4. **Bluetooth kulaklık** kullanıyorsan çıkışı "Varsayılan" bırak: uygulama mikrofon açıkken sesi kulaklığın "Kulaklık (…)" çıkışına kendisi verir. Elle seçtiysen "Kulaklıklar (…)" değil "Kulaklık (…)" olanı seç.
5. Kanalda üyenin yanında "bağlanıyor" yazıyorsa bağlantı kuruluyordur; birkaç saniye bekle. **Ayarlar → Ses ve mikrofon → Bağlantı tanısı**'nda "alınan" sayısı artıyorsa ses geliyordur, çıkış aygıtını ve ses düzeyini kontrol et; artmıyorsa karşı tarafın "gönderilen" sayısına bakın. **Tanıyı kopyala** ile ayrıntıları paylaşabilirsin.
</details>

<details>
<summary><b>OtonomSync kullanıyordum, RustSync'e geçince ne olur?</b></summary>

Uygulama kendini güncelleyince RustSync olarak açılır. Ekip, klasörler, geçmiş, sohbet ve ayarlar aynen kalır (veriler `%APPDATA%\RustSync` altına taşınır). Eski OtonomSync kurulumu kendiliğinden kaldırılır. Ekip arkadaşların henüz güncellememiş olsa da birbirinizle senkronlanmaya devam edersiniz.
</details>

<details>
<summary><b>0.1 ya da 0.2 kullanıyorduk, ne yapmalıyız?</b></summary>

Yeni sürümü kurmanız yeterli; klasörler, geçmiş ve ekip aynen kalır. 0.1'den geçen iki kişi otomatik olarak aynı ekibe alınır.
</details>

## Geliştirme

Gereksinimler: [Rust](https://rustup.rs) (stable), Node.js 20+, Windows'ta WebView2. Linux'ta ayrıca: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

```bash
# senkron motorunun testleri (stres testleri dahil)
cargo test -p rustsync-core

# ekran yakalama ve kodlayıcının testleri
cargo test -p rustsync-capture

# uygulamayı geliştirme modunda çalıştır
cd apps/desktop
npm install
npx tauri dev

# aynı bilgisayarda ikinci bir örnek (ayrı veri klasörüyle)
set RUSTSYNC_DATA_DIR=C:\temp\rustsync-ikinci
npx tauri dev
```

Tauri olmadan, sahte verilerle sadece arayüzü görmek için `apps/desktop` içinde `npx vite` çalıştırıp `http://localhost:5173/preview/index.html?s=pano` adresini aç. `s` şunlardan biri olabilir: `pano`, `syncing`, `synced`, `manual`, `gecmis`, `surum`, `cakisma`, `sohbet`, `ayarlar`, `welcome`, `invite`, `update`, `voice`, `paylas`, `yayin`, `sesayar`, `buyuk`, `bos`, `haric`, `ekip`. README'deki ekran görüntüleri bu sahnelerden, örnek verilerle alındı.

### Sürüm yayınlama

1. Sürüm numarasını `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/package.json` (ve `package-lock.json`), üç `Cargo.toml` (`crates/core`, `crates/capture`, `apps/desktop/src-tauri`) ve `Cargo.lock` içinde artır, commit'le ve gönder. Telefon uygulamasının sürümü `apps/mobile/package.json` ve `apps/mobile/src-tauri` altındaki `Cargo.toml` ile `tauri.conf.json` içinde.
2. GitHub'da **Actions → Release → Run workflow**, etikete sürümü yaz (ör. `v0.5.0`). Ya da terminalden `git tag v0.5.0 && git push origin v0.5.0`.

İş akışı Windows'ta testleri çalıştırır, kurulum dosyasını üretir (ardından Linux, macOS ve Android paketlerini de ekler), güncelleme için imzalar ve `latest.json` ile birlikte Releases'e yükler. İmzalama için depo ayarlarında `TAURI_SIGNING_PRIVATE_KEY` gizli değeri tanımlı olmalı.

Aynı iş akışı Android APK'sını da derleyip sürüme ekler. APK'nın her sürümde aynı anahtarla imzalanması için depo ayarlarında (**Settings → Secrets and variables → Actions**) iki gizli değer tanımla:

```bash
# bir kez, kendi bilgisayarında (Java'nın keytool'u gerekir)
keytool -genkeypair -v -storetype PKCS12 -keystore rustsync.p12 -alias rustsync -keyalg RSA -keysize 4096 -validity 10000
# ANDROID_KEYSTORE: dosyanın base64 hâli
base64 -w0 rustsync.p12
```

- `ANDROID_KEYSTORE`: yukarıdaki base64 çıktısı
- `ANDROID_KEYSTORE_PASSWORD`: anahtar deposunun parolası

Bu değerler yoksa APK her derlemede geçici bir anahtarla imzalanır ve telefona yeni sürümü kurmak için önce eskisini kaldırmak gerekir. Anahtar dosyasını kaybetme ve kimseyle paylaşma.

### Proje yapısı

```
rustsync/
├── crates/core/          Senkron motoru: depolama, birleştirme, ağ, ekip, ses
├── crates/capture/       Ekran paylaşımı: pencere/ekran listesi, önizlemeler, yakalama ve H.264 kodlama
├── apps/desktop/
│   ├── src-tauri/        Tauri kabuğu: komutlar, sistem tepsisi, güncelleyici
│   ├── src/              Svelte 5 arayüz
│   ├── public/           Ses işleme (AudioWorklet)
│   └── preview/          Tarayıcıda sahte verilerle arayüz önizlemesi
├── apps/mobile/          Android uygulaması (Tauri 2 + Svelte 5): dosyalar, sohbet, ses
└── docs/                 Mimari, güvenlik, tasarım dokümanı ve planlar
```

## Durum

Sürüm **0.9.110**. 200'den fazla otomatik test her gönderimde Linux'ta, Windows'ta ve macOS'ta çalışır; Windows, Linux, macOS ve Android uygulamaları da her gönderimde derlenir. Neleri doğruladıkları:

- **Veri bütünlüğü:** Her türden dosya (ikili, boş, büyük, Unicode adlı, 260 karakteri aşan yollu) bit bit aynı gider. Yarıda kopan aktarım, uygulama yeniden açılınca kaldığı yerden bozulmadan tamamlanır. Aynı anda yapılan değişikliklerin hiçbiri kaybolmaz; Windows'ta kilitli dosyaya gelen sürüm kilit kalkınca yazılır.
- **Senkron:** Birleştirme, çakışma, yarıda kesilen ve eşzamanlı senkron, eski sürümler temizlendikten sonra senkron, 2 ve 3 cihazlı rastgele stres testleri (herkes aynı sonuca varır, hiçbir sürüm kaybolmaz) ve üç motorun gerçek ağ üzerinden uçtan uca ekip senkronu. Stres testleri istenirse daha çok senaryoyla çalıştırılabilir (`FUZZ_SEEDS=1000 cargo test --release -p rustsync-core --test fuzz`).
- **Ekip ve güvenlik:** Roller ve yetkiler, yeni üye katılımı, davet saldırıları, güvensiz dosya yolları, cihaz anahtarının Windows şifrelemesine kayıpsız geçişi, ekip profillerine taşıma ve ekip değiştirirken motorun güvenle kapanması.
- **0.9.0'ın yenileri:** Birlikte düzenlemede iki kişinin yazdıklarının hiçbirinin kaybolmaması ve dosyanın tek yerden yazılması; tek seferlik bağlantıyla 24 MB'lık ve 0 bayttan 3 MB'a 40 farklı boyutta dosyanın bayt bayt aynı inmesi, yarıda kalan indirmenin devam etmesi, yanlış anahtarın reddedilip bağlantının kilitlenmesi, süresi dolan ya da değişen dosyanın gönderilmemesi, var olan dosyanın üstüne yazılmaması; telefonun dosyaları doğrulayarak açması, ekip dışındakilerin dosyalara bakamaması; yeni davet kodunun tek kullanımı, 2 dakikalık süresi ve yanlış denemelerde kapanması; uzaktan kontrolün izin olmadan çalışmaması ve geri alınabilmesi.
- **0.9.5–0.9.7'nin yenileri:** Hız sınırında yükleme ve indirmenin sınırı aşmaması, çalışan aktarımın yeni hıza geçmesi ve sınır altında senkronlanan dosyaların bozulmaması; sohbette düzenleme, silme, yanıt ve tepkilerin iki bilgisayar arasında doğru görünmesi, sadece yetkilinin düzenleyip silebilmesi, aynı saniyedeki işlemlerin sırasını koruması; telefondan yüklenen 6 MB'lık dosyanın iki bilgisayara da bayt bayt aynı gitmesi, var olan dosyanın üstüne yazılmaması, klasörün dışına yazılamaması ve geride geçici dosya kalmaması.
- **0.9.9'un yenileri:** Sohbete gönderilen klasörün alt klasörleri ve boş klasörleriyle zip'e içeriği bayt bayt aynı girmesi, `.git` ve kısayolların alınmaması, her türden dosyanın gitmesi, 100 MB sınırının ve boş klasörün açık uyarı vermesi; 30 MB'lık sıkışmayan, türü bilinmeyen ekin ve zip'lenmiş klasörün karşı bilgisayara bayt bayt aynı ulaşması.
- **0.9.29'un yenileri:** Disk doluyken gelen değişikliğin hiçbir dosyaya dokunmaması, geride geçici dosya kalmaması ve yer açılınca aynı değişikliğin eksiksiz uygulanması; sadece silmenin dolu diskte de çalışması; iki bilgisayar arasında alan tarafın diski dolu olunca bekleyip yer açılınca dosyayı alması.
- **0.9.33'ün yenileri:** Kurulum dosyasının Windows'ta sessiz kurulup açılması ve 20 saniye ayakta kalması (her gönderimde, CI).
- **0.9.32'nin yenileri:** Yerel ana pencere ile canlı pencerenin 20 kez art arda açılıp kapanması (çökme yok, bellek artmıyor), bu sırada 200 dosya değişikliğinin senkronlanması; ekip kurma, sohbet, ayarlar ve dil değişikliğinin iki pencere arasında doğru gitmesi (Linux, Xvfb).
- **0.9.31'in yenileri:** Az bellek modu ayarının açıp kapatınca kaydedilmesi, kapalıyken de hata vermemesi.
- **0.9.30'un yenileri:** Linux/macOS'ta çalıştırılabilir iznin kaydedilmesi, sadece izin değişikliğinin yakalanması, alan tarafta iznin verilip geri alınması ve iki bilgisayar arasında betiğin çalıştırılabilir gitmesi; 4 GB'tan büyük dosyaların değişmediyse yeniden okunmaması; açılışta atlanan dosyanın yeniden denenmesi.
- **Özellikler:** Dosya kilitleri, bilgisayara özel seçici senkron, dosya bazında senkron bildirimleri, sadece izleyenlere giden ekran paylaşımı ve ekran kodlayıcısı (kimse izlemiyorken kodlamaması, kaynak değişince ve istek gelince anahtar kare üretmesi, renk dönüşümü).

Bilinen sınırlar:
- Windows için tasarlandı. Linux ve macOS paketleri derleniyor ve motor testleri orada da geçiyor, ama uygulama gerçek bir Linux ya da Mac bilgisayarda henüz denenmedi. Ekran paylaşımı, bas-konuş ve sağ tık menüsü sadece Windows'ta.
- Android uygulaması otomatik olarak derleniyor, ama henüz gerçek telefonlarda geniş çaplı denenmedi. Sorun görürsen bildir.
- Kurulum dosyası kod imzalama sertifikası taşımadığı için ilk kurulumda SmartScreen uyarısı çıkar. Güncellemeler ise ayrı bir anahtarla imzalanır ve doğrulanır.

## Destek ol

RustSync'i beğendiysen, bir kahve ısmarlar gibi Patreon'dan geliştirilmesine destek olabilirsin. Uygulamada da **Ayarlar → Genel → Destek ol** ile aynı sayfaya ulaşırsın.

<p align="center">
  <a href="https://www.patreon.com/cw/ErenGun/membership"><img src="https://img.shields.io/badge/%E2%98%95%20Patreon%27da%20destek%20ol-5b8cff?style=for-the-badge&logo=patreon&logoColor=white" alt="Patreon'da destek ol" /></a>
</p>

## Lisans

Ana pencere [Slint](https://slint.dev) ile yapıldı (Made with Slint, royalty-free lisansıyla).

Telif hakkı © 2026 Eren Gün. Tüm hakları saklıdır.

RustSync'i kurup kullanabilir, kaynak kodunu inceleyip kendi kullanımın için derleyebilirsin. **Yayınlama, dağıtma, paylaşma ve türetilmiş sürüm yayınlama hakları yalnızca hak sahibine aittir.** Ayrıntılar için [LICENSE](LICENSE).
