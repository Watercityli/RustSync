# 0.7 özellikleri — kararlar

Kullanıcının seçimleri (2026-12-11). Hepsi tek sürümde (0.7.0) çıkar; ara sürüm yok.

## Klasör ve geçmiş boyutu
- Klasörün **Genel** sekmesinde küçük bir kart: senkronlanan dosyaların toplam boyutu ve dosya sayısı, geçmişin boyutu.
- Kota / sınır yok.

## Etkinlik akışı
- Kenar çubuğunda Sohbet'in altında **Etkinlik**.
- Bu bilgisayarda senkronlanan bütün ekip klasörlerindeki değişiklikler, zaman sırasıyla (en yeni üstte), **son 7 gün**, günlere bölünmüş.
- Satır: kişi · saat · klasör, altında dosyalar ve +/− satır sayısı. Dosyaya tıklayınca o değişikliğin farkı.
- Kişi ve klasör süzgeci. Canlı güncellenir.

## Dosya kilidi (gerçek kilit)
- Kilitli dosya diğer bilgisayarlarda **salt okunur**; kilit açılana kadar kaydedilemez. Kilitleyende yazılabilir kalır.
- Kilit ekip alanında tutulur. Aynı anda iki kişi kilitlerse önce kilitleyen kazanır.
- Kilidi kilitleyen açar; **zorla açma yalnızca sahip ve yöneticiler**.
- **Kendiliğinden düşmez** (ekipten çıkma dahil, elle açılana kadar sürer).
- Kilitleyenin değişiklikleri diğerlerine yine iner (yazıcı salt okunur dosyaya yazabilmeli).

## Seçici senkron
- Klasör başına, yalnızca bu bilgisayarda geçerli: **alt klasörler ve tek tek dosyalar** dışarıda bırakılabilir.
- Dışarıda bırakılan yollar diske yazılmaz ve yerel taramada yok sayılır; ama başkaları için silinmiş sayılmaz (silme yayılmaz).
- Ekipte yeni eklenen klasörler varsayılan olarak iner.

## Ekran paylaşımı
- Ses kanalında. Paylaşan **720p ya da 1080p** ve **15 / 30 / 45 / 60 fps** seçer.
- **Aynı anda birden fazla kişi** paylaşabilir; izleyen hangisini izleyeceğini seçer.
- Paylaşım ya da izleme yokken hiçbir kaynak kullanılmaz.
