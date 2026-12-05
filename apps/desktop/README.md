# OtonomSync masaüstü uygulaması

Tauri 2 kabuğu (`src-tauri/`) ve Svelte 5 arayüzü (`src/`).

```bash
npm install
npx tauri dev      # geliştirme
npx tauri build    # kurulum dosyası
npm run check      # tip kontrolü
```

- `src-tauri/src/commands.rs`: arayüzün çağırdığı komutlar
- `src-tauri/src/main.rs`: sistem tepsisi, pencere yaşam döngüsü (kapatınca WebView yok edilir), otomatik başlatma (`--hidden`)
- `src/routes/`: Pano, Geçmiş, Çakışmalar, Ayarlar, Eşleşme ekranları
- `src/lib/state.svelte.ts`: motordan gelen olayları tutan arayüz durumu
- `preview/`: Tauri olmadan, sahte verilerle tarayıcı önizlemesi (`npx vite` → `/preview/index.html?s=pano`)

Veri klasörü varsayılan olarak `%APPDATA%\OtonomSync`. `OTONOMSYNC_DATA_DIR` ortam değişkeniyle değiştirilebilir.
