// Klasör eklenirken (ya da uygulama açılırken) atlanan dosya sonradan kendiliğinden gönderilmeli.
// Eskiden açılış taramasında atlananlar yeniden denenmiyordu: az önce kopyalanmış büyük bir video,
// klasörde başka bir şey değişene kadar karşıya hiç gitmiyordu.
use rustsync_core::engine::Engine;
use rustsync_core::net::NetMode;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_still_copying_at_startup_is_sent_later() {
    let data = tempfile::tempdir().unwrap();
    let (a, _rx) = Engine::start(data.path().to_path_buf(), NetMode::LocalOnly).await.unwrap();
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("proje");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("not.txt"), "selam").unwrap();
    // 16 MB üstü ve az önce yazılmış: "hâlâ kopyalanıyor" sayılıp ilk taramada atlanır.
    std::fs::write(dir.join("video.bin"), vec![7u8; 17 * 1024 * 1024]).unwrap();
    let id = a.add_folder(dir.clone(), true, None).await.unwrap();
    a.set_debounce(id, 1, 3).await.unwrap();

    let has_video = |h: &[rustsync_core::store::CommitInfo]| h.iter().any(|c| c.changed.iter().any(|f| f.path == std::path::Path::new("video.bin")));
    let first = a.history(id, 10).await.unwrap();
    assert!(!has_video(&first), "ilk taramada atlanmalıydı");

    let start = std::time::Instant::now();
    loop {
        if has_video(&a.history(id, 10).await.unwrap()) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(45), "atlanan dosya kendiliğinden gönderilmedi");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}
