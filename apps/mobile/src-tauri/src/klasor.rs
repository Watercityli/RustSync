//! Telefonda gerçek klasör senkronu. Bilgisayardaki motorun aynısı: telefon bir klasöre katılınca dosyalar
//! telefona iner, telefonda eklenen/değişen dosyalar herkese gider, geçmiş ve geri dönüş aynı.
//!
//! Klasörler uygulamanın kendi depolama alanında durur (`Android/data/dev.egun.rustsync/files/RustSync`).
//! Bilerek "tüm dosyalara erişim" izni istemiyoruz: izin sonradan kapatılırsa Android başka uygulamaların
//! koyduğu dosyaları göstermez, motor da onları silinmiş sanabilirdi. Kendi alanımızda bu hiç olmaz.
//! Dosyalar başka uygulamalarla Android'in "Birlikte aç / Paylaş" menüsüyle açılır (bkz. android-prepare.py).

use crate::{err, uuid, App, CmdResult};
use rustsync_core::engine::{BrowseEntry, FolderState, SelectEntry};
use rustsync_core::merge::{ConflictKind, Resolution};
use rustsync_core::store::{ChangeKind, FileVersion};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::State;
use uuid::Uuid;

/// İzleyici (ya da sahibin dosya değiştirme iznini kapattığı rol) telefondan da dosya ekleyip silemez.
/// Motor zaten geri alıyor ve ekibe göndermiyor; burada baştan söyleyelim ki boşuna uğraşmasın.
fn duzenleyebilir(app: &App) -> CmdResult<()> {
    match app.engine.team() {
        Some(t) if !t.my_perms.edit => Err("Bu ekipte dosya değiştirme iznin yok (izleyicisin).".into()),
        _ => Ok(()),
    }
}

/// Her klasörün son durumu (motor olaylarından); arayüz açılınca buradan okur.
pub type States = Arc<Mutex<HashMap<Uuid, FolderState>>>;

/// Senkron klasörlerinin kökü: uygulamanın dış depolamadaki kendi alanı; yoksa iç alan.
pub fn sync_root(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager;
    let p = app.path();
    // document_dir Android'de .../files/Documents; bir üstüne "RustSync" açıyoruz.
    let base = p
        .document_dir()
        .ok()
        .and_then(|d| d.parent().map(Path::to_path_buf))
        .or_else(|| p.app_data_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("RustSync")
}

fn oid(s: &str) -> CmdResult<git2::Oid> {
    git2::Oid::from_str(s).map_err(err)
}

/// `rel` klasörün içinde kalan, düzgün bir göreli yol mu (.., kök, sürücü harfi yok).
fn safe_rel(rel: &str) -> CmdResult<PathBuf> {
    let p = PathBuf::from(rel.replace('\\', "/").trim_matches('/'));
    if p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return Err("geçersiz yol".into());
    }
    Ok(p)
}

fn folder_root(app: &App, id: Uuid) -> CmdResult<PathBuf> {
    app.engine
        .settings()
        .folders
        .into_iter()
        .find(|f| f.id == id)
        .map(|f| f.path)
        .ok_or_else(|| "bu klasör telefonda yok".to_string())
}

/// Dosya/klasör adı için güvenli hâl (telefonun dosya sistemi bazı işaretleri kabul etmiyor).
fn safe_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c })
        .collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { "klasor".into() } else { s }
}

/// `dir` içinde boşta bir ad: "ad", "ad (2)", "ad (3)"... Var olan hiçbir şeyin üstüne yazılmaz.
fn free_name(dir: &Path, name: &str, empty_dir_ok: bool) -> PathBuf {
    let p = Path::new(name);
    let (stem, ext) = match (p.file_stem(), p.extension()) {
        (Some(s), Some(e)) if !name.starts_with('.') => (s.to_string_lossy().into_owned(), format!(".{}", e.to_string_lossy())),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..10_000 {
        let n = if i == 1 { format!("{stem}{ext}") } else { format!("{stem} ({i}){ext}") };
        let c = dir.join(n);
        let free = match std::fs::symlink_metadata(&c) {
            Err(_) => true,
            Ok(m) => empty_dir_ok && m.is_dir() && std::fs::read_dir(&c).map(|mut r| r.next().is_none()).unwrap_or(false),
        };
        if free {
            return c;
        }
    }
    dir.join(format!("{stem}-{}{ext}", std::process::id()))
}

/// Diskte henüz sürüm olmamış değişiklikleri hemen sürüm yapar (motor dosya geçmişini açarken bunu yapıyor).
/// Telefondaki kopyayı silmeden önce: son düzenleme en azından geçmişte dursun.
async fn commit_now(app: &App, id: Uuid) {
    let _ = app.engine.file_history(id, Path::new(".rustsync-yok"), 1).await;
}

#[derive(Serialize)]
pub struct LocalFolder {
    id: String,
    name: String,
    path: String,
    auto_sync: bool,
    state: Option<FolderState>,
}

/// Telefonda senkronlanan klasörler ve son durumları.
#[tauri::command]
pub fn m_folders(app: State<'_, App>) -> Vec<LocalFolder> {
    let states = app.states.lock().unwrap().clone();
    app.engine
        .settings()
        .folders
        .into_iter()
        .map(|f| LocalFolder {
            id: f.id.to_string(),
            name: f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: f.path.to_string_lossy().into_owned(),
            auto_sync: f.auto_sync,
            state: states.get(&f.id).cloned(),
        })
        .collect()
}

/// Ekipteki bir klasöre telefondan katılır. `exclude`: telefona hiç inmeyecek üst düzey öğeler
/// ("videolar/" gibi; klasörler `/` ile biter). Katılınan yolu döner.
#[tauri::command]
pub async fn m_join_folder(app: State<'_, App>, folder_id: String, exclude: Vec<String>) -> CmdResult<String> {
    let id = uuid(&folder_id)?;
    let name = app
        .engine
        .team()
        .and_then(|t| t.folders.into_iter().find(|f| f.id == id).map(|f| f.name))
        .ok_or("klasör ekipte bulunamadı")?;
    std::fs::create_dir_all(&app.root).map_err(|_| "Telefonda klasör açılamadı (yer dolmuş olabilir).".to_string())?;
    // Daha önce ayrılınca kalan kopyanın üstüne inmesin: boş değilse "Ad (2)".
    let target = free_name(&app.root, &safe_name(&name), true);
    app.engine.join_shared_except(id, target, exclude).await.map(|p| p.display().to_string()).map_err(err)
}

/// Telefonda yeni bir klasör açıp ekiple paylaşır (içine sonra telefondan dosya eklenir).
#[tauri::command]
pub async fn m_share_folder(app: State<'_, App>, name: String) -> CmdResult<String> {
    let name = safe_name(&name);
    std::fs::create_dir_all(&app.root).map_err(err)?;
    let target = free_name(&app.root, &name, true);
    std::fs::create_dir_all(&target).map_err(err)?;
    app.engine.add_folder(target, true, None).await.map(|u| u.to_string()).map_err(err)
}

/// Klasörü telefonda bırakır. Ekipte ve diğer cihazlarda hiçbir şey silinmez. `delete_copy`: telefondaki
/// kopya da silinsin (yer açmak için); sadece bizim alanımızdaki klasörse.
#[tauri::command]
pub async fn m_leave_folder(app: State<'_, App>, folder_id: String, delete_copy: bool) -> CmdResult<()> {
    let id = uuid(&folder_id)?;
    let root = folder_root(&app, id)?;
    if delete_copy {
        // Ekibe henüz gitmemiş bir değişiklik varken kopya silinirse o değişiklik kaybolur: sadece
        // senkron tamamken izin ver.
        commit_now(&app, id).await;
        let synced = matches!(app.states.lock().unwrap().get(&id), Some(FolderState::Synced { .. }) | Some(FolderState::Idle));
        if !synced {
            return Err("Telefonda henüz ekibe gitmemiş değişiklik olabilir. Senkronun bitmesini bekle ya da kopyayı silmeden bırak.".into());
        }
    }
    app.engine.remove_folder(id).await.map_err(err)?;
    app.states.lock().unwrap().remove(&id);
    if delete_copy && root.starts_with(&app.root) && root != app.root {
        // Senkron durduktan sonra siliyoruz: silme ekibe gitmez.
        let _ = tokio::fs::remove_dir_all(&root).await;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn m_browse(app: State<'_, App>, folder_id: String, dir: String) -> CmdResult<Vec<BrowseEntry>> {
    let rel = safe_rel(&dir)?;
    app.engine.browse(uuid(&folder_id)?, &rel).map_err(err)
}

/// Telefondaki dosyanın tam yolu (önizleme ve "Birlikte aç" için).
#[tauri::command]
pub fn m_local_path(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<String> {
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let p = root.join(safe_rel(&path)?);
    if !p.is_file() {
        return Err("Dosya telefonda yok.".into());
    }
    Ok(p.to_string_lossy().into_owned())
}

/// Küçük bir metin dosyasının içeriği (önizleme).
#[tauri::command]
pub async fn m_local_read(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<tauri::ipc::Response> {
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let p = root.join(safe_rel(&path)?);
    let len = tokio::fs::metadata(&p).await.map_err(err)?.len();
    if len > crate::MAX_INLINE {
        return Err("Dosya önizleme için çok büyük.".into());
    }
    Ok(tauri::ipc::Response::new(tokio::fs::read(&p).await.map_err(err)?))
}

/// Telefonda hazırlanan dosyayı (up_begin/up_part) klasöre koyar; motor görüp herkese gönderir.
/// Aynı ad varsa "ad (2).jpg" olur, var olan dosyanın üstüne asla yazılmaz. Kaydedilen göreli yolu döner.
#[tauri::command]
pub async fn m_add_file(app: State<'_, App>, folder_id: String, dir: String, name: String) -> CmdResult<String> {
    duzenleyebilir(&app)?;
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let rel_dir = safe_rel(&dir)?;
    let target_dir = root.join(&rel_dir);
    let src = crate::take_upload(&app)?;
    let res = async {
        tokio::fs::create_dir_all(&target_dir).await.map_err(err)?;
        // Önce aynı klasörde ".tmp" adıyla (motor .tmp'ye bakmaz), bitince gerçek ada taşı: yarım dosya gitmez.
        let tmp = target_dir.join(format!(".rustsync-{:016x}.tmp", crate::rand_u64()));
        if let Err(e) = tokio::fs::copy(&src, &tmp).await {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(if rustsync_core::space::is_full_error(&e) { "Telefonda yer kalmadı.".to_string() } else { e.to_string() });
        }
        let dest = free_name(&target_dir, &safe_name(&name), false);
        if let Err(e) = tokio::fs::rename(&tmp, &dest).await {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(e.to_string());
        }
        let rel = rel_dir.join(dest.file_name().unwrap_or_default());
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }
    .await;
    let _ = tokio::fs::remove_file(&src).await;
    res
}

/// Telefonda yeni alt klasör.
#[tauri::command]
pub fn m_new_dir(app: State<'_, App>, folder_id: String, dir: String, name: String) -> CmdResult<String> {
    duzenleyebilir(&app)?;
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let rel_dir = safe_rel(&dir)?;
    let dest = free_name(&root.join(&rel_dir), &safe_name(&name), false);
    std::fs::create_dir_all(&dest).map_err(err)?;
    Ok(rel_dir.join(dest.file_name().unwrap_or_default()).to_string_lossy().replace('\\', "/"))
}

/// Dosyayı ya da klasörü siler (ekipte de silinir; geçmişte durur, geri getirilebilir).
#[tauri::command]
pub async fn m_delete(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<()> {
    duzenleyebilir(&app)?;
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let rel = safe_rel(&path)?;
    if rel.as_os_str().is_empty() {
        return Err("klasörün kendisi silinemez".into());
    }
    let p = root.join(rel);
    let m = tokio::fs::symlink_metadata(&p).await.map_err(err)?;
    if m.is_dir() { tokio::fs::remove_dir_all(&p).await } else { tokio::fs::remove_file(&p).await }.map_err(err)
}

/// Yeniden adlandırır (aynı klasörde). Yeni ad doluysa hata.
#[tauri::command]
pub async fn m_rename(app: State<'_, App>, folder_id: String, path: String, name: String) -> CmdResult<String> {
    duzenleyebilir(&app)?;
    let root = folder_root(&app, uuid(&folder_id)?)?;
    let rel = safe_rel(&path)?;
    let name = safe_name(&name);
    let from = root.join(&rel);
    let to = from.parent().ok_or("geçersiz yol")?.join(&name);
    if tokio::fs::symlink_metadata(&to).await.is_ok() {
        return Err("Bu adla bir dosya zaten var.".into());
    }
    tokio::fs::rename(&from, &to).await.map_err(err)?;
    Ok(rel.with_file_name(&name).to_string_lossy().replace('\\', "/"))
}

/// Dosyayı kilitler: ekipteki diğer herkeste salt okunur olur.
#[tauri::command]
pub async fn m_lock(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<()> {
    app.engine.lock_file(uuid(&folder_id)?, &path).await.map_err(err)
}

/// Kilidi açar (kendi kilidin; sahip ve yöneticiler başkasınınkini de zorla açabilir).
#[tauri::command]
pub async fn m_unlock(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<()> {
    app.engine.unlock_file(uuid(&folder_id)?, &path).await.map_err(err)
}

#[tauri::command]
pub async fn m_sync_now(app: State<'_, App>, folder_id: String) -> CmdResult<()> {
    app.engine.sync_now(uuid(&folder_id)?).await;
    Ok(())
}

#[tauri::command]
pub async fn m_set_auto_sync(app: State<'_, App>, folder_id: String, on: bool) -> CmdResult<()> {
    app.engine.set_auto_sync(uuid(&folder_id)?, on).await.map_err(err)
}

#[tauri::command]
pub fn m_pause(app: State<'_, App>, secs: u64) -> CmdResult<Option<i64>> {
    app.engine.pause_sync(secs).map_err(err)
}

#[derive(Serialize)]
pub struct PauseDto {
    paused: bool,
    /// Bitiş (Unix saniye); süresiz duraklatmada yok.
    until: Option<i64>,
}

#[tauri::command]
pub fn m_pause_state(app: State<'_, App>) -> PauseDto {
    match app.engine.pause_state() {
        Some(until) => PauseDto { paused: true, until },
        None => PauseDto { paused: false, until: None },
    }
}

#[tauri::command]
pub fn m_resume_sync(app: State<'_, App>) -> CmdResult<()> {
    app.engine.resume_sync().map_err(err)
}

#[derive(Serialize)]
pub struct ChangeDto {
    path: String,
    kind: &'static str,
    from: Option<String>,
}

#[derive(Serialize)]
pub struct CommitDto {
    id: String,
    author: String,
    time: i64,
    merge: bool,
    changed: Vec<ChangeDto>,
}

#[tauri::command]
pub async fn m_history(app: State<'_, App>, folder_id: String, limit: usize) -> CmdResult<Vec<CommitDto>> {
    let h = app.engine.history(uuid(&folder_id)?, limit.min(500)).await.map_err(err)?;
    Ok(h.into_iter()
        .map(|c| CommitDto {
            id: c.id.to_string(),
            author: c.author,
            time: c.time,
            merge: c.merge,
            changed: c
                .changed
                .into_iter()
                .map(|ch| {
                    let (kind, from) = match ch.kind {
                        ChangeKind::Added => ("added", None),
                        ChangeKind::Modified => ("modified", None),
                        ChangeKind::Deleted => ("deleted", None),
                        ChangeKind::Renamed { from } => ("renamed", Some(from.to_string_lossy().replace('\\', "/"))),
                    };
                    ChangeDto { path: ch.path.to_string_lossy().replace('\\', "/"), kind, from }
                })
                .collect(),
        })
        .collect())
}

#[tauri::command]
pub async fn m_file_history(app: State<'_, App>, folder_id: String, path: String) -> CmdResult<Vec<FileVersion>> {
    app.engine.file_history(uuid(&folder_id)?, &safe_rel(&path)?, 500).await.map_err(err)
}

/// Bir sürüme döner (dosya ya da tüm klasör). Hiçbir şey silinmez: şu anki hâl de geçmişte kalır.
#[tauri::command]
pub async fn m_restore(app: State<'_, App>, folder_id: String, commit_id: String, path: Option<String>) -> CmdResult<()> {
    duzenleyebilir(&app)?;
    let path = path.map(|p| safe_rel(&p)).transpose()?;
    app.engine.restore(uuid(&folder_id)?, oid(&commit_id)?, path).await.map_err(err)
}

/// Silinmiş ve şu an olmayan dosyalar.
#[tauri::command]
pub async fn m_deleted(app: State<'_, App>, folder_id: String) -> CmdResult<Vec<rustsync_core::store::DeletedFile>> {
    app.engine.deleted_files(uuid(&folder_id)?).await.map_err(err)
}

/// Telefondaki bütün klasörlerde adla arama.
#[tauri::command]
pub async fn m_search_files(app: State<'_, App>, query: String) -> CmdResult<Vec<rustsync_core::engine::FileHit>> {
    Ok(app.engine.search_files(&query, 200).await)
}

/// Bir sürümdeki dosyanın içeriği (resim farkı için). En fazla 20 MB.
#[tauri::command]
pub async fn m_file_bytes(app: State<'_, App>, folder_id: String, commit_id: String, path: String, after: bool) -> CmdResult<tauri::ipc::Response> {
    let (fid, cid, path) = (uuid(&folder_id)?, oid(&commit_id)?, safe_rel(&path)?);
    let (sb, sa) = app.engine.file_sizes(fid, cid, &path).await.map_err(err)?;
    if (if after { sa } else { sb }).unwrap_or(0) > 20 * 1024 * 1024 {
        return Err("Resim telefonda göstermek için çok büyük.".into());
    }
    let (b, a) = app.engine.file_diff(fid, cid, &path).await.map_err(err)?;
    Ok(tauri::ipc::Response::new((if after { a } else { b }).unwrap_or_default()))
}

#[derive(Serialize)]
pub struct DiffDto {
    before: Option<String>,
    after: Option<String>,
    binary: bool,
    too_large: bool,
}

/// Bir sürümdeki değişiklik (metin dosyaları için önce/sonra).
#[tauri::command]
pub async fn m_file_diff(app: State<'_, App>, folder_id: String, commit_id: String, path: String) -> CmdResult<DiffDto> {
    const MAX: u64 = 1024 * 1024;
    let (fid, cid, path) = (uuid(&folder_id)?, oid(&commit_id)?, safe_rel(&path)?);
    let (sb, sa) = app.engine.file_sizes(fid, cid, &path).await.map_err(err)?;
    if sb.unwrap_or(0).max(sa.unwrap_or(0)) > MAX {
        return Ok(DiffDto { before: None, after: None, binary: true, too_large: true });
    }
    let (b, a) = app.engine.file_diff(fid, cid, &path).await.map_err(err)?;
    let binary = [&b, &a].iter().any(|x| x.as_ref().is_some_and(|v| v.contains(&0) || std::str::from_utf8(v).is_err()));
    let txt = |v: Option<Vec<u8>>| if binary { None } else { v.map(|v| String::from_utf8_lossy(&v).into_owned()) };
    Ok(DiffDto { before: txt(b), after: txt(a), binary, too_large: false })
}

#[derive(Serialize)]
pub struct ConflictDto {
    path: String,
    kind: ConflictKind,
}

#[tauri::command]
pub fn m_conflicts(app: State<'_, App>, folder_id: String) -> CmdResult<Vec<ConflictDto>> {
    Ok(app
        .engine
        .conflicts(uuid(&folder_id)?)
        .map_err(err)?
        .into_iter()
        .map(|c| ConflictDto { path: c.path.to_string_lossy().replace('\\', "/"), kind: c.kind })
        .collect())
}

/// Telefonda dosya başına seçim: "mine" (benimki), "theirs" (onunki), "both" (ikisi de).
#[tauri::command]
pub async fn m_resolve(app: State<'_, App>, folder_id: String, choices: Vec<(String, String)>) -> CmdResult<()> {
    let mut res = Vec::new();
    for (p, c) in choices {
        let r = match c.as_str() {
            "mine" => Resolution::KeepOurs,
            "theirs" => Resolution::KeepTheirs,
            "both" => Resolution::KeepBoth,
            _ => return Err("geçersiz seçim".into()),
        };
        res.push((safe_rel(&p)?, r));
    }
    app.engine.resolve(uuid(&folder_id)?, res).await.map_err(err)
}

#[tauri::command]
pub async fn m_selective_tree(app: State<'_, App>, folder_id: String, dir: String) -> CmdResult<Vec<SelectEntry>> {
    app.engine.selective_tree(uuid(&folder_id)?, &dir).await.map_err(err)
}

/// Bu telefona inecekleri değiştirir. `free_space`: yeni dışarıda bırakılanların telefondaki kopyası silinsin.
/// Dışarıda bırakılan yolun silinmesi ekibe gitmez (motor o yollara bakmaz).
#[tauri::command]
pub async fn m_set_local_exclude(app: State<'_, App>, folder_id: String, paths: Vec<String>, free_space: bool) -> CmdResult<()> {
    let id = uuid(&folder_id)?;
    let old = app.engine.local_exclude(id).map_err(err)?;
    if free_space {
        // Dışarıda bırakılacak dosyalarda kaydedilmemiş düzenleme varsa önce sürüm olsun, sonra silinsin.
        commit_now(&app, id).await;
    }
    app.engine.set_local_exclude(id, paths.clone()).await.map_err(err)?;
    if free_space {
        let root = folder_root(&app, id)?;
        let now = app.engine.local_exclude(id).map_err(err)?;
        for p in now.iter().filter(|p| !old.contains(p)) {
            let rel = safe_rel(p)?;
            if rel.as_os_str().is_empty() {
                continue;
            }
            let abs = root.join(rel);
            if let Ok(m) = tokio::fs::symlink_metadata(&abs).await {
                let _ = if m.is_dir() { tokio::fs::remove_dir_all(&abs).await } else { tokio::fs::remove_file(&abs).await };
            }
        }
    }
    Ok(())
}

/// Klasörün hariç tutma kuralları (.gitignore biçimi, ekipteki herkes için geçerli).
#[tauri::command(async)]
pub fn m_get_ignore(app: State<'_, App>, folder_id: String) -> CmdResult<String> {
    let root = app.engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    Ok(std::fs::read_to_string(rustsync_core::ignore::ignore_file_for(&root)).unwrap_or_default())
}

#[tauri::command(async)]
pub fn m_set_ignore(app: State<'_, App>, folder_id: String, text: String) -> CmdResult<()> {
    let root = app.engine.folder_root(uuid(&folder_id)?).map_err(err)?;
    let bozuk = rustsync_core::ignore::IgnoreMatcher::hatali_satirlar(&text);
    if !bozuk.is_empty() {
        return Err(format!("Şu kurallar geçersiz, düzeltip tekrar kaydet: {}", bozuk.join(", ")));
    }
    std::fs::write(rustsync_core::ignore::ignore_file_for(&root), text).map_err(err)
}

/// Yükleme/indirme hız sınırı (KB/sn, 0 = sınırsız).
#[tauri::command]
pub fn m_speed_limits(app: State<'_, App>) -> (u32, u32) {
    app.engine.speed_limits()
}

#[tauri::command]
pub fn m_set_speed_limits(app: State<'_, App>, up_kbps: u32, down_kbps: u32) -> CmdResult<()> {
    app.engine.set_speed_limits(up_kbps, down_kbps).map_err(err)
}

#[tauri::command]
pub fn m_local_exclude(app: State<'_, App>, folder_id: String) -> CmdResult<Vec<String>> {
    app.engine.local_exclude(uuid(&folder_id)?).map_err(err)
}

/// Senkron klasörlerinin telefondaki yeri ve oradaki boş alan.
#[tauri::command]
pub fn m_storage(app: State<'_, App>) -> (String, Option<u64>) {
    let _ = std::fs::create_dir_all(&app.root);
    (app.root.to_string_lossy().into_owned(), rustsync_core::space::free_space(&app.root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_rejects_escape() {
        assert!(safe_rel("../x").is_err());
        assert!(safe_rel("a/../../x").is_err());
        assert!(safe_rel("/etc/passwd").map(|p| p == PathBuf::from("etc/passwd")).unwrap_or(false), "baştaki / atılır, kökten çıkılmaz");
        assert_eq!(safe_rel("a/b.txt").unwrap(), PathBuf::from("a/b.txt"));
        assert_eq!(safe_rel("").unwrap(), PathBuf::from(""));
    }

    #[test]
    fn safe_name_strips_bad_chars() {
        assert_eq!(safe_name("a/b:c*?.txt"), "a_b_c__.txt");
        assert_eq!(safe_name("  . "), "klasor");
        assert_eq!(safe_name("Fotoğraflar"), "Fotoğraflar");
    }

    #[test]
    fn free_name_never_overwrites() {
        let d = std::env::temp_dir().join(format!("rs-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(free_name(&d, "a.jpg", false), d.join("a.jpg"));
        std::fs::write(d.join("a.jpg"), "1").unwrap();
        assert_eq!(free_name(&d, "a.jpg", false), d.join("a (2).jpg"));
        std::fs::write(d.join("a (2).jpg"), "1").unwrap();
        assert_eq!(free_name(&d, "a.jpg", false), d.join("a (3).jpg"));
        // Boş klasör katılmak için kullanılabilir, dolu klasör kullanılamaz.
        std::fs::create_dir_all(d.join("Ortak")).unwrap();
        assert_eq!(free_name(&d, "Ortak", true), d.join("Ortak"));
        std::fs::write(d.join("Ortak/x"), "1").unwrap();
        assert_eq!(free_name(&d, "Ortak", true), d.join("Ortak (2)"));
        assert_eq!(free_name(&d, ".gizli", false), d.join(".gizli"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
