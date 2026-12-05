# otonomsync-core

OtonomSync'in senkron motoru. Tauri'ye ya da herhangi bir arayüze bağlı değildir. Tüm mantık ve testler buradadır.

```bash
cargo test -p otonomsync-core
```

Dışarıya açılan ana tip `engine::Engine`'dir: klasör ekleme/çıkarma, senkron, geçmiş, geri yükleme, çakışma çözümü ve eşleşme. Durum değişiklikleri `EngineEvent` kanalından gelir.

Modüllerin ayrıntılı açıklaması: [docs/MIMARI.md](../../docs/MIMARI.md)
