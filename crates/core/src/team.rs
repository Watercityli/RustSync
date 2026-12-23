//! Takım alanı: üye listesi, paylaşılan klasörler ve sohbet.
//!
//! Takım alanı, uygulamanın kendi yönettiği ve diğer klasörler gibi senkronlanan gizli bir klasördür.
//! Çakışma çıkmasın diye her kayıt ayrı bir dosyadır ve her dosyayı tek bir üye yazar:
//! - `name.txt`                      takım adı (ilk boş olmayan satır)
//! - `members/<node>.json`           üye (davet eden yazar)
//! - `removed/<node>`                çıkarılan üye (mezar taşı)
//! - `folders/<uuid>.json`           paylaşılan klasör (paylaşan yazar)
//! - `chat/<node>.jsonl`             sohbet (her üye sadece kendi dosyasına ekler)
//! - `chatops/<node>.jsonl`          sohbette düzenleme, silme, emoji tepkisi (yine herkes kendi dosyasına)
//! - `attachments/<node>/<id>-<ad>`  sohbet ekleri (gönderen yazar, değişmez)
//! - `roles/<node>.json`             rol atamaları (sadece sahip yazar; hedef başına en yeni geçerli)
//! - `settings/<node>.json`          ekip ayarları (sahip/yönetici yazar; en yeni geçerli)
//! - `perms/<node>.json`             rollerin izinleri (sadece sahip yazar; en yeni geçerli). Ayrı dosya, çünkü eski
//!                                   sürümdeki bir yönetici ayarları yazınca bu alan bilmediği için silinirdi.
//!
//! Okuyucular hoşgörülüdür: birleştirmede iki kayıt yan yana gelirse ilki, bozuk satırlar atlanır.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Result;

pub const MAX_CHAT_CHARS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    #[serde(skip)]
    pub node: [u8; 32],
    pub name: String,
    #[serde(with = "opt_hex")]
    pub invited_by: Option<[u8; 32]>,
    pub joined_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFolder {
    #[serde(skip)]
    pub id: Uuid,
    pub name: String,
    #[serde(with = "hex_bytes")]
    pub shared_by: [u8; 32],
    pub at: i64,
}

pub const MAX_ATTACHMENT_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// Gösterilen dosya adı.
    pub name: String,
    /// Takım alanı köküne göre göreli yol (`attachments/<node>/...`).
    pub path: String,
    pub size: u64,
    pub mime: String,
    /// "image" | "audio" | "file"
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    #[serde(skip)]
    pub from: [u8; 32],
    pub at: i64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Attachment>,
    /// Yanıtlanan mesajın kimliği. Eski sürümler bu alanı görmez, mesajı düz yazı gibi gösterir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    // Aşağıdakiler dosyaya yazılmaz; okurken `chatops/` kayıtlarından hesaplanır.
    /// Son düzenleme zamanı (düzenlenmediyse yok).
    #[serde(skip)]
    pub edited_at: Option<i64>,
    /// Silindi: yazı ve ek gösterilmez, yerinde "silindi" yazar.
    #[serde(skip)]
    pub deleted: bool,
    /// Emoji → tepki veren üyeler (ilk tepki verilen emoji önce).
    #[serde(skip)]
    pub reactions: Vec<(String, Vec<[u8; 32]>)>,
}

/// Sohbet mesajına sonradan yapılan işlem. Herkes sadece kendi `chatops/<node>.jsonl` dosyasına yazar;
/// kimin yaptığı dosyanın adından anlaşılır, yani biri başkası adına işlem yazamaz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatOp {
    pub id: String,
    pub at: i64,
    /// Hedef mesajın kimliği.
    pub target: String,
    #[serde(flatten)]
    pub kind: ChatOpKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum ChatOpKind {
    /// Yazıyı değiştirir; sadece mesajın sahibi.
    Edit { text: String },
    /// Mesajı siler; sahibi ya da ekip yöneticisi/sahibi.
    Delete,
    /// Emoji tepkisi ekler (`on`) ya da geri alır; ekipteki herkes.
    React { emoji: String, on: bool },
}

/// Bir mesajda en fazla bu kadar farklı emoji; emoji en fazla bu kadar karakter.
pub const MAX_REACTION_KINDS: usize = 20;
pub const MAX_EMOJI_CHARS: usize = 16;

/// Sıra önemli: küçükten büyüğe yetki. İzleyici en altta, dosyalara bakar ama (varsayılan olarak) değiştiremez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Member,
    Admin,
    Owner,
}

/// Ekip ayarları (sahip ya da yönetici değiştirir; herkes için geçerli).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSettings {
    /// Her dosyanın en fazla kaç sürümü saklansın (yok: sınırsız).
    #[serde(default)]
    pub keep_versions: Option<u32>,
    /// Üyeler de davet edebilir mi (yoksa sadece sahip/yönetici).
    #[serde(default = "yes")]
    pub members_can_invite: bool,
}

fn yes() -> bool {
    true
}

impl Default for TeamSettings {
    fn default() -> Self {
        TeamSettings { keep_versions: None, members_can_invite: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SettingsFile {
    #[serde(flatten)]
    settings: TeamSettings,
    at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RolesFile {
    /// hedef üye (hex) → (rol, zaman)
    grants: HashMap<String, RoleGrant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RoleGrant {
    role: Role,
    at: i64,
    /// İzleyici. Dosyaya "role": "viewer" yazsak eski sürümler bütün rol dosyasını okuyamaz, yöneticiler bile
    /// onlarda üyeye düşerdi. O yüzden rolü "member" yazıp yanına bu işareti koyuyoruz: eski sürüm onu
    /// üye sanar (eskisi gibi çalışır), yenisi izleyici bilir.
    #[serde(default, skip_serializing_if = "is_false")]
    viewer: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Bir rolün yapabildikleri. Sahip her şeyi yapar; diğer rollerinkini sahip ayarlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perms {
    /// Klasörlerdeki dosyaları değiştirme, ekleme, silme (telefondan yükleme ve birlikte düzenleme de).
    #[serde(default = "yes")]
    pub edit: bool,
    /// Ekibe yeni klasör paylaşma.
    #[serde(default = "yes")]
    pub share: bool,
    /// Dosya kilitleme.
    #[serde(default = "yes")]
    pub lock: bool,
    /// Sohbete yazma.
    #[serde(default = "yes")]
    pub chat: bool,
}

impl Perms {
    pub const ALL: Perms = Perms { edit: true, share: true, lock: true, chat: true };
    /// İzleyicinin varsayılanı: bakar ve sohbet eder, değiştirmez.
    pub const VIEWER: Perms = Perms { edit: false, share: false, lock: false, chat: true };
}

fn viewer_default() -> Perms {
    Perms::VIEWER
}
fn all_default() -> Perms {
    Perms::ALL
}

/// Rollere göre izinler (sahip hariç; sahip hep her şeyi yapar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolePerms {
    #[serde(default = "viewer_default")]
    pub viewer: Perms,
    #[serde(default = "all_default")]
    pub member: Perms,
    #[serde(default = "all_default")]
    pub admin: Perms,
}

impl Default for RolePerms {
    fn default() -> Self {
        RolePerms { viewer: Perms::VIEWER, member: Perms::ALL, admin: Perms::ALL }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PermsFile {
    perms: RolePerms,
    at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct TeamView {
    pub name: String,
    pub members: Vec<Member>,
    pub removed: HashSet<[u8; 32]>,
    pub folders: Vec<SharedFolder>,
    pub roles: HashMap<[u8; 32], Role>,
    pub settings: TeamSettings,
    /// Geçerli dosya kilitleri (dosya başına en fazla bir tane).
    pub locks: Vec<FileLock>,
    /// Rollerin izinleri (sahip ayarlar).
    pub perms: RolePerms,
}

/// Bir dosyanın kilidi: sahibi dışındaki herkeste dosya salt okunurdur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLock {
    pub folder: Uuid,
    /// Klasör kökünden göreli, `/` ayraçlı yol.
    pub path: String,
    #[serde(with = "hex_bytes")]
    pub owner: [u8; 32],
    pub at: i64,
}

/// Yazarın kendi kilitleri: anahtar `klasör/yol`.
#[derive(Default, Serialize, Deserialize)]
struct LocksFile {
    #[serde(default)]
    locks: HashMap<String, LockAt>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct LockAt {
    at: i64,
}

fn lock_key(folder: Uuid, path: &str) -> String {
    format!("{folder}/{}", path.replace('\\', "/").trim_start_matches('/'))
}

/// Kendi kilidini alır (`on`) ya da bırakır.
pub fn write_lock(root: &Path, writer: [u8; 32], folder: Uuid, path: &str, on: bool, at: i64) -> Result<PathBuf> {
    let rel = format!("locks/{}.json", hex(&writer));
    let mut f: LocksFile = first_json(&root.join(&rel)).unwrap_or_default();
    let key = lock_key(folder, path);
    if on {
        f.locks.insert(key, LockAt { at });
    } else {
        f.locks.remove(&key);
    }
    let mut v = serde_json::to_vec_pretty(&f)?;
    v.push(b'\n');
    put(root, &rel, &v)
}

/// Bir kilidi zorla açar (sahip/yönetici). Bu andan önce alınmış bütün kilitler o dosyada düşer.
pub fn write_lock_break(root: &Path, writer: [u8; 32], folder: Uuid, path: &str, at: i64) -> Result<PathBuf> {
    let rel = format!("lockbreaks/{}.json", hex(&writer));
    let mut f: LocksFile = first_json(&root.join(&rel)).unwrap_or_default();
    f.locks.insert(lock_key(folder, path), LockAt { at });
    let mut v = serde_json::to_vec_pretty(&f)?;
    v.push(b'\n');
    put(root, &rel, &v)
}

impl TeamView {
    pub fn lock_of(&self, folder: Uuid, path: &str) -> Option<&FileLock> {
        let path = path.replace('\\', "/");
        self.locks.iter().find(|l| l.folder == folder && l.path == path)
    }
    pub fn is_member(&self, node: &[u8; 32]) -> bool {
        !self.removed.contains(node) && self.members.iter().any(|m| &m.node == node)
    }
    pub fn member(&self, node: &[u8; 32]) -> Option<&Member> {
        self.members.iter().find(|m| &m.node == node)
    }
    pub fn role(&self, node: &[u8; 32]) -> Role {
        self.roles.get(node).copied().unwrap_or(Role::Member)
    }
    /// Ekip yönetimi (davet ayarı, çıkarma, ad, saklama) yapabilir mi.
    pub fn can_manage(&self, node: &[u8; 32]) -> bool {
        self.role(node) >= Role::Admin
    }
    /// İzleyici davet edemez; üye ekip ayarı açıksa edebilir.
    pub fn can_invite(&self, node: &[u8; 32]) -> bool {
        match self.role(node) {
            Role::Viewer => false,
            Role::Member => self.settings.members_can_invite,
            _ => true,
        }
    }
    pub fn perms_of(&self, node: &[u8; 32]) -> Perms {
        perms_for(&self.perms, self.role(node))
    }
    /// Klasörlerdeki dosyaları değiştirebilir mi. Hayırsa onun gönderdiği değişiklikleri kimse kabul etmez.
    pub fn can_edit(&self, node: &[u8; 32]) -> bool {
        self.perms_of(node).edit
    }
    /// Bu klasörlerde dosya değiştiremeyen üyeler (senkronda onlardan değişiklik alınmaz).
    pub fn readonly_members(&self) -> std::collections::HashSet<[u8; 32]> {
        self.members.iter().map(|m| m.node).filter(|n| !self.can_edit(n)).collect()
    }
}

fn perms_for(p: &RolePerms, role: Role) -> Perms {
    match role {
        Role::Owner => Perms::ALL,
        Role::Admin => p.admin,
        Role::Member => p.member,
        Role::Viewer => p.viewer,
    }
}

pub fn hex(b: &[u8; 32]) -> String {
    data_encoding::HEXLOWER.encode(b)
}

pub fn unhex(s: &str) -> Option<[u8; 32]> {
    data_encoding::HEXLOWER.decode(s.as_bytes()).ok()?.try_into().ok()
}

mod hex_bytes {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(b: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::hex(b))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let s = String::deserialize(d)?;
        super::unhex(&s).ok_or_else(|| serde::de::Error::custom("geçersiz kimlik"))
    }
}

mod opt_hex {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(b: &Option<[u8; 32]>, s: S) -> Result<S::Ok, S::Error> {
        match b {
            Some(b) => s.serialize_str(&super::hex(b)),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[u8; 32]>, D::Error> {
        Ok(Option::<String>::deserialize(d)?.and_then(|s| super::unhex(&s)))
    }
}

/// Atomik yazma; dönen yol takım alanı köküne göre göreli.
fn put(root: &Path, rel: &str, data: &[u8]) -> Result<PathBuf> {
    let abs = root.join(rel);
    std::fs::create_dir_all(abs.parent().unwrap())?;
    let tmp = abs.with_extension("tmp-rustsync");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, &abs)?;
    Ok(PathBuf::from(rel))
}

/// Dosyadaki ilk geçerli JSON nesnesi (birleştirmede iki kayıt yan yana gelmiş olabilir).
fn first_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    serde_json::Deserializer::from_slice(&data).into_iter::<T>().next()?.ok()
}

fn list(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub fn write_name(root: &Path, name: &str) -> Result<PathBuf> {
    let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
    put(root, "name.txt", format!("{}\n", name.trim()).as_bytes())
}

pub fn write_member(root: &Path, m: &Member) -> Result<PathBuf> {
    let mut v = serde_json::to_vec_pretty(m)?;
    v.push(b'\n');
    put(root, &format!("members/{}.json", hex(&m.node)), &v)
}

pub fn write_removed(root: &Path, node: [u8; 32], by: [u8; 32]) -> Result<PathBuf> {
    put(root, &format!("removed/{}", hex(&node)), format!("{}\n", hex(&by)).as_bytes())
}

pub fn write_folder(root: &Path, f: &SharedFolder) -> Result<PathBuf> {
    let mut v = serde_json::to_vec_pretty(f)?;
    v.push(b'\n');
    put(root, &format!("folders/{}.json", f.id), &v)
}

/// Rol atar (sadece sahip çağırmalı; okuyucu da sahip olmayanın dosyasını yok sayar).
pub fn write_role(root: &Path, writer: [u8; 32], target: [u8; 32], role: Role, at: i64) -> Result<PathBuf> {
    let rel = format!("roles/{}.json", hex(&writer));
    let mut f: RolesFile = first_json(&root.join(&rel)).unwrap_or_default();
    let grant = match role {
        Role::Viewer => RoleGrant { role: Role::Member, at, viewer: true },
        r => RoleGrant { role: r, at, viewer: false },
    };
    f.grants.insert(hex(&target), grant);
    let mut v = serde_json::to_vec_pretty(&f)?;
    v.push(b'\n');
    put(root, &rel, &v)
}

/// Rollerin izinlerini yazar (sadece sahip; okuyucu da başkasınınkini yok sayar).
pub fn write_perms(root: &Path, writer: [u8; 32], perms: &RolePerms, at: i64) -> Result<PathBuf> {
    let mut v = serde_json::to_vec_pretty(&PermsFile { perms: *perms, at })?;
    v.push(b'\n');
    put(root, &format!("perms/{}.json", hex(&writer)), &v)
}

/// Ekip ayarlarını yazar (sahip/yönetici).
pub fn write_settings(root: &Path, writer: [u8; 32], settings: &TeamSettings, at: i64) -> Result<PathBuf> {
    let mut v = serde_json::to_vec_pretty(&SettingsFile { settings: settings.clone(), at })?;
    v.push(b'\n');
    put(root, &format!("settings/{}.json", hex(&writer)), &v)
}

/// Ek dosyasını takım alanına koyar; göreli yolunu döner.
pub fn write_attachment(root: &Path, me: [u8; 32], name: &str, data: &[u8]) -> Result<PathBuf> {
    if data.len() as u64 > MAX_ATTACHMENT_BYTES {
        anyhow::bail!("dosya çok büyük (en fazla {} MB)", MAX_ATTACHMENT_BYTES / (1024 * 1024));
    }
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' })
        .take(80)
        .collect();
    let safe = safe.trim().trim_matches('.').to_string();
    let rel = format!("attachments/{}/{:012x}-{}", hex(&me), rand::random::<u64>() >> 16, if safe.is_empty() { "dosya".into() } else { safe });
    put(root, &rel, data)
}

/// Kendi sohbet dosyasına bir mesaj ekler.
pub fn append_chat(root: &Path, me: [u8; 32], text: &str, at: i64) -> Result<(PathBuf, ChatMessage)> {
    append_chat_with(root, me, text, None, at)
}

/// Kendi sohbet dosyasına (isteğe bağlı ekli) bir mesaj ekler.
pub fn append_chat_with(root: &Path, me: [u8; 32], text: &str, attachment: Option<Attachment>, at: i64) -> Result<(PathBuf, ChatMessage)> {
    let text: String = text.trim().chars().take(MAX_CHAT_CHARS).collect();
    if text.is_empty() && attachment.is_none() {
        anyhow::bail!("boş mesaj gönderilemez");
    }
    append_chat_full(root, me, &text, attachment, None, at)
}

/// Yanıt olarak mesaj gönderir (`reply_to` = yanıtlanan mesajın kimliği).
pub fn append_chat_reply(root: &Path, me: [u8; 32], text: &str, attachment: Option<Attachment>, reply_to: Option<&str>, at: i64) -> Result<(PathBuf, ChatMessage)> {
    let text: String = text.trim().chars().take(MAX_CHAT_CHARS).collect();
    if text.is_empty() && attachment.is_none() {
        anyhow::bail!("boş mesaj gönderilemez");
    }
    let reply_to = reply_to.map(|r| r.chars().filter(|c| c.is_ascii_hexdigit()).take(32).collect::<String>()).filter(|r| !r.is_empty());
    append_chat_full(root, me, &text, attachment, reply_to, at)
}

fn append_chat_full(root: &Path, me: [u8; 32], text: &str, attachment: Option<Attachment>, reply_to: Option<String>, at: i64) -> Result<(PathBuf, ChatMessage)> {
    let msg = ChatMessage {
        id: format!("{:016x}", rand::random::<u64>()),
        from: me,
        at,
        text: text.to_string(),
        attachment,
        reply_to,
        edited_at: None,
        deleted: false,
        reactions: vec![],
    };
    let rel = format!("chat/{}.jsonl", hex(&me));
    let abs = root.join(&rel);
    std::fs::create_dir_all(abs.parent().unwrap())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&abs)?;
    f.write_all(serde_json::to_string(&msg)?.as_bytes())?;
    f.write_all(b"\n")?;
    f.sync_all()?;
    Ok((PathBuf::from(rel), msg))
}

pub fn read_view(root: &Path) -> TeamView {
    let name = std::fs::read_to_string(root.join("name.txt"))
        .ok()
        .and_then(|s| s.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string))
        .unwrap_or_else(|| "Ekip".into());
    let mut all: Vec<Member> = list(&root.join("members"))
        .into_iter()
        .filter_map(|(n, p)| {
            let node = unhex(n.strip_suffix(".json")?)?;
            let mut m: Member = first_json(&p)?;
            m.node = node;
            Some(m)
        })
        .collect();
    all.sort_by_key(|m| (m.joined_at, m.node));

    // Roller: kurucular (davet edeni olmayan) sahiptir; sahiplerin atamaları hedef başına en yeni olan geçerli.
    let mut roles: HashMap<[u8; 32], Role> = HashMap::new();
    let mut owners: Vec<[u8; 32]> = all.iter().filter(|m| m.invited_by.is_none()).map(|m| m.node).collect();
    if owners.is_empty() {
        owners.extend(all.first().map(|m| m.node));
    }
    for o in &owners {
        roles.insert(*o, Role::Owner);
    }
    let mut latest: HashMap<[u8; 32], (i64, Role)> = HashMap::new();
    for (n, p) in list(&root.join("roles")) {
        let Some(writer) = n.strip_suffix(".json").and_then(unhex) else { continue };
        if !owners.contains(&writer) {
            continue;
        }
        let Some(f) = first_json::<RolesFile>(&p) else { continue };
        for (t, g) in f.grants {
            let Some(t) = unhex(&t) else { continue };
            let role = if g.viewer && g.role == Role::Member { Role::Viewer } else { g.role };
            if latest.get(&t).is_none_or(|(at, _)| g.at > *at) {
                latest.insert(t, (g.at, role));
            }
        }
    }
    for (t, (_, r)) in latest {
        if !owners.contains(&t) {
            // Sahiplik atamayla verilmez/alınmaz.
            roles.insert(t, if r == Role::Owner { Role::Admin } else { r });
        }
    }
    let role_of = |n: &[u8; 32]| roles.get(n).copied().unwrap_or(Role::Member);

    // Çıkarma: sadece yönetici/sahip birini çıkarabilir, herkes kendini; sahip çıkarılamaz (kendisi ayrılabilir).
    let removed: HashSet<[u8; 32]> = list(&root.join("removed"))
        .iter()
        .filter_map(|(n, p)| {
            let node = unhex(n)?;
            let by = std::fs::read_to_string(p).ok().and_then(|s| unhex(s.trim()));
            let ok = match by {
                Some(by) if by == node => true,
                Some(by) => role_of(&by) >= Role::Admin && (role_of(&node) < Role::Owner) && role_of(&by) >= role_of(&node),
                None => true, // eski sürümlerin kaydı
            };
            ok.then_some(node)
        })
        .collect();
    let members: Vec<Member> = all.into_iter().filter(|m| !removed.contains(&m.node)).collect();

    // Ayarlar: sahip/yöneticinin en yeni kaydı.
    let mut settings = TeamSettings::default();
    let mut best = i64::MIN;
    for (n, p) in list(&root.join("settings")) {
        let Some(writer) = n.strip_suffix(".json").and_then(unhex) else { continue };
        if role_of(&writer) < Role::Admin {
            continue;
        }
        if let Some(f) = first_json::<SettingsFile>(&p) {
            if f.at > best {
                best = f.at;
                settings = f.settings;
            }
        }
    }
    // Rol izinleri: sahiplerin en yeni kaydı.
    let mut perms = RolePerms::default();
    let mut best = i64::MIN;
    for (n, p) in list(&root.join("perms")) {
        let Some(writer) = n.strip_suffix(".json").and_then(unhex) else { continue };
        if !owners.contains(&writer) {
            continue;
        }
        if let Some(f) = first_json::<PermsFile>(&p) {
            if f.at > best {
                best = f.at;
                perms = f.perms;
            }
        }
    }
    let mut folders: Vec<SharedFolder> = list(&root.join("folders"))
        .into_iter()
        .filter_map(|(n, p)| {
            let id = Uuid::parse_str(n.strip_suffix(".json")?).ok()?;
            let mut f: SharedFolder = first_json(&p)?;
            f.id = id;
            Some(f)
        })
        .collect();
    folders.sort_by_key(|f| f.at);

    // Kilitler: yalnızca sahip/yöneticinin zorla açması sayılır; açılmadan önce alınmış kilitler düşer.
    // Aynı dosyada birden çok kilit varsa önce alan kazanır (eşitlikte küçük düğüm kimliği).
    let mut breaks: HashMap<String, i64> = HashMap::new();
    for (n, p) in list(&root.join("lockbreaks")) {
        let Some(writer) = n.strip_suffix(".json").and_then(unhex) else { continue };
        if role_of(&writer) < Role::Admin {
            continue;
        }
        let Some(f) = first_json::<LocksFile>(&p) else { continue };
        for (k, b) in f.locks {
            let e = breaks.entry(k).or_insert(i64::MIN);
            *e = (*e).max(b.at);
        }
    }
    let mut best_lock: HashMap<String, FileLock> = HashMap::new();
    for (n, p) in list(&root.join("locks")) {
        let Some(owner) = n.strip_suffix(".json").and_then(unhex) else { continue };
        // Kilitleme izni olmayanın kilidi sayılmaz (izin sonradan kapatıldıysa kilitleri de düşer).
        if !perms_for(&perms, role_of(&owner)).lock {
            continue;
        }
        let Some(f) = first_json::<LocksFile>(&p) else { continue };
        for (k, l) in f.locks {
            if breaks.get(&k).is_some_and(|b| *b >= l.at) {
                continue;
            }
            let Some((fid, path)) = k.split_once('/') else { continue };
            let Ok(folder) = Uuid::parse_str(fid) else { continue };
            let cand = FileLock { folder, path: path.to_string(), owner, at: l.at };
            match best_lock.get(&k) {
                Some(cur) if (cur.at, cur.owner) <= (cand.at, cand.owner) => {}
                _ => {
                    best_lock.insert(k, cand);
                }
            }
        }
    }
    let mut locks: Vec<FileLock> = best_lock.into_values().collect();
    locks.sort_by(|a, b| (a.folder, &a.path).cmp(&(b.folder, &b.path)));

    roles.retain(|n, _| members.iter().any(|m| &m.node == n));
    TeamView { name, members, removed, folders, roles, settings, locks, perms }
}

/// Aramada büyük/küçük harf ve Türkçe harf farkı olmasın: "İlk", "ilk", "Ilk" ve "şart" ile "sart" aynı sayılır.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            // "İ" bazı yerlerde i + üst nokta diye gelir; noktayı atalım.
            '\u{307}' => {}
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ü' | 'ü' => out.push('u'),
            'Ö' | 'ö' => out.push('o'),
            'Ç' | 'ç' => out.push('c'),
            c => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Herkesi çağıran sözcükler: "@herkes" ya da "@everyone".
const EVERYONE: [&str; 2] = ["herkes", "everyone"];

/// Mesaj bu adı (`@Ad`) ya da herkesi (`@herkes`) anıyor mu? Ad boşluklu olabilir;
/// "@Ali" yazısı "@Alican"ı anmış sayılmaz.
pub fn mentions(text: &str, name: &str) -> bool {
    let t = fold(text);
    let name = fold(name.trim());
    let mut names: Vec<&str> = EVERYONE.to_vec();
    if !name.is_empty() {
        names.push(&name);
    }
    for (i, _) in t.match_indices('@') {
        // "eren@ornek.com" gibi e-postalar anma değil.
        if t[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let rest = &t[i + 1..];
        for n in &names {
            if let Some(after) = rest.strip_prefix(n) {
                if !after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    return true;
                }
            }
        }
    }
    false
}

/// Sohbet geçmişinin tamamında yazıda ya da ek adında `query` geçen mesajlar, en yeni önce.
pub fn search_chat(root: &Path, query: &str, limit: usize) -> Vec<ChatMessage> {
    let q = fold(query.trim());
    if q.is_empty() {
        return vec![];
    }
    let mut hits: Vec<ChatMessage> = read_chat(root, usize::MAX)
        .into_iter()
        .filter(|m| !m.deleted)
        .filter(|m| fold(&m.text).contains(&q) || m.attachment.as_ref().is_some_and(|a| fold(&a.name).contains(&q)))
        .collect();
    hits.reverse();
    hits.truncate(limit);
    hits
}

/// Kendi işlem dosyasına bir sohbet işlemi ekler. Yetki burada değil okurken denetlenir
/// (başkasının dosyasına bakan herkes aynı kuralı uyguladığı için sonuç her cihazda aynı).
pub fn append_chat_op(root: &Path, me: [u8; 32], target: &str, kind: ChatOpKind, at: i64) -> Result<(PathBuf, ChatOp)> {
    let kind = match kind {
        ChatOpKind::Edit { text } => {
            let text: String = text.trim().chars().take(MAX_CHAT_CHARS).collect();
            ChatOpKind::Edit { text }
        }
        ChatOpKind::React { emoji, on } => {
            let emoji: String = emoji.trim().chars().filter(|c| !c.is_control() && !c.is_whitespace()).take(MAX_EMOJI_CHARS).collect();
            if emoji.is_empty() {
                anyhow::bail!("emoji boş olamaz");
            }
            ChatOpKind::React { emoji, on }
        }
        k => k,
    };
    let op = ChatOp { id: format!("{:016x}", rand::random::<u64>()), at, target: target.to_string(), kind };
    let rel = format!("chatops/{}.jsonl", hex(&me));
    let abs = root.join(&rel);
    std::fs::create_dir_all(abs.parent().unwrap())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&abs)?;
    f.write_all(serde_json::to_string(&op)?.as_bytes())?;
    f.write_all(b"\n")?;
    f.sync_all()?;
    Ok((PathBuf::from(rel), op))
}

/// Bütün üyelerin sohbet işlemleri, zaman sırasında. Bozuk satırlar ve tekrarlar atlanır.
pub fn read_chat_ops(root: &Path) -> Vec<([u8; 32], ChatOp)> {
    let mut all = Vec::new();
    for (n, p) in list(&root.join("chatops")) {
        let Some(from) = n.strip_suffix(".jsonl").and_then(unhex) else { continue };
        let Ok(s) = std::fs::read_to_string(&p) else { continue };
        let mut seen = HashSet::new();
        for line in s.lines() {
            if let Ok(op) = serde_json::from_str::<ChatOp>(line) {
                if seen.insert(op.id.clone()) {
                    all.push((from, all.len(), op));
                }
            }
        }
    }
    // Aynı saniyedeki işlemler: aynı kişininkiler dosyadaki sırayla (kalp koy, hemen geri al → geri al kazanır).
    all.sort_by(|a, b| (a.2.at, a.0, a.1).cmp(&(b.2.at, b.0, b.1)));
    all.into_iter().map(|(f, _, op)| (f, op)).collect()
}

/// İşlemleri mesajlara uygular. Kurallar: düzenlemeyi sadece sahibi yapar; silmeyi sahibi ya da
/// `can_delete_others` için doğru dönen biri (ekip yöneticisi); tepkiyi herkes. Silinen mesaj geri gelmez,
/// silindikten sonraki düzenleme ve tepkiler yok sayılır. Aynı kişi aynı emojiye en son ne dediyse o geçer.
pub fn apply_chat_ops(msgs: &mut [ChatMessage], ops: &[([u8; 32], ChatOp)], can_delete_others: impl Fn(&[u8; 32]) -> bool) {
    let index: HashMap<String, usize> = msgs.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();
    // (mesaj, emoji) → (kişi → açık mı); emojilerin ilk görüldüğü sıra korunur.
    let mut reacts: HashMap<usize, Vec<(String, Vec<([u8; 32], bool)>)>> = HashMap::new();
    for (who, op) in ops {
        let Some(&i) = index.get(&op.target) else { continue };
        let m = &mut msgs[i];
        if m.deleted {
            continue;
        }
        match &op.kind {
            ChatOpKind::Edit { text } => {
                // Boş yazıya düzenleme sadece ekli mesajda anlamlı; yoksa yok say.
                if *who == m.from && (!text.is_empty() || m.attachment.is_some()) {
                    m.text = text.clone();
                    m.edited_at = Some(op.at);
                }
            }
            ChatOpKind::Delete => {
                if *who == m.from || can_delete_others(who) {
                    m.deleted = true;
                    m.text.clear();
                    m.attachment = None;
                    m.edited_at = None;
                    reacts.remove(&i);
                }
            }
            ChatOpKind::React { emoji, on } => {
                let list = reacts.entry(i).or_default();
                if let Some(pos) = list.iter().position(|(e, _)| e == emoji) {
                    let people = &mut list[pos].1;
                    match people.iter_mut().find(|(p, _)| p == who) {
                        Some(p) => p.1 = *on,
                        None => people.push((*who, *on)),
                    }
                } else if *on && list.len() < MAX_REACTION_KINDS {
                    list.push((emoji.clone(), vec![(*who, true)]));
                }
            }
        }
    }
    for (i, list) in reacts {
        msgs[i].reactions = list
            .into_iter()
            .map(|(e, people)| (e, people.into_iter().filter(|p| p.1).map(|p| p.0).collect::<Vec<_>>()))
            .filter(|(_, people)| !people.is_empty())
            .collect();
    }
}

/// Son `limit` mesaj, zamana göre sıralı; düzenleme, silme ve tepkiler uygulanmış.
pub fn read_chat(root: &Path, limit: usize) -> Vec<ChatMessage> {
    let mut all = read_chat_raw(root);
    let ops = read_chat_ops(root);
    if !ops.is_empty() {
        let view = read_view(root);
        apply_chat_ops(&mut all, &ops, |n| view.can_manage(n));
    }
    let skip = all.len().saturating_sub(limit);
    all.split_off(skip)
}

/// Bütün mesajlar, işlemler uygulanmadan.
pub fn read_chat_raw(root: &Path) -> Vec<ChatMessage> {
    let mut all = Vec::new();
    for (n, p) in list(&root.join("chat")) {
        let Some(from) = n.strip_suffix(".jsonl").and_then(unhex) else { continue };
        let Ok(s) = std::fs::read_to_string(&p) else { continue };
        let mut seen = HashSet::new();
        for line in s.lines() {
            if let Ok(mut m) = serde_json::from_str::<ChatMessage>(line) {
                if seen.insert(m.id.clone()) {
                    m.from = from;
                    all.push(m);
                }
            }
        }
    }
    // Aynı saniyede yazılanlar eskiden rastgele kimliğe göre diziliyordu: hızlı yazınca "5, 7, 6" gibi
    // karışık görünüyordu. Artık aynı saniyede aynı kişinin mesajları dosyadaki (yazılış) sırasıyla.
    let mut sirali: Vec<(usize, ChatMessage)> = all.into_iter().enumerate().collect();
    sirali.sort_by(|(i, a), (j, b)| (a.at, a.from, *i).cmp(&(b.at, b.from, *j)));
    sirali.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod sira_testi {
    use super::*;

    #[test]
    fn ayni_saniyedeki_mesajlar_yazilis_sirasinda() {
        let d = tempfile::tempdir().unwrap();
        let me = [7u8; 32];
        for i in 0..40 {
            append_chat_with(d.path(), me, &format!("m{i}"), None, 1_000).unwrap();
        }
        let v: Vec<String> = read_chat_raw(d.path()).into_iter().map(|m| m.text).collect();
        let beklenen: Vec<String> = (0..40).map(|i| format!("m{i}")).collect();
        assert_eq!(v, beklenen);
    }
}
