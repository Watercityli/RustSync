//! Takım alanı: üye listesi, paylaşılan klasörler ve sohbet.
//!
//! Takım alanı, uygulamanın kendi yönettiği ve diğer klasörler gibi senkronlanan gizli bir klasördür.
//! Çakışma çıkmasın diye her kayıt ayrı bir dosyadır ve her dosyayı tek bir üye yazar:
//! - `name.txt`                      takım adı (ilk boş olmayan satır)
//! - `members/<node>.json`           üye (davet eden yazar)
//! - `removed/<node>`                çıkarılan üye (mezar taşı)
//! - `folders/<uuid>.json`           paylaşılan klasör (paylaşan yazar)
//! - `chat/<node>.jsonl`             sohbet (her üye sadece kendi dosyasına ekler)
//!
//! Okuyucular hoşgörülüdür: birleştirmede iki kayıt yan yana gelirse ilki, bozuk satırlar atlanır.

use std::collections::HashSet;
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    #[serde(skip)]
    pub from: [u8; 32],
    pub at: i64,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct TeamView {
    pub name: String,
    pub members: Vec<Member>,
    pub removed: HashSet<[u8; 32]>,
    pub folders: Vec<SharedFolder>,
}

impl TeamView {
    pub fn is_member(&self, node: &[u8; 32]) -> bool {
        !self.removed.contains(node) && self.members.iter().any(|m| &m.node == node)
    }
    pub fn member(&self, node: &[u8; 32]) -> Option<&Member> {
        self.members.iter().find(|m| &m.node == node)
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
    let tmp = abs.with_extension("tmp-otonomsync");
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

/// Kendi sohbet dosyasına bir mesaj ekler.
pub fn append_chat(root: &Path, me: [u8; 32], text: &str, at: i64) -> Result<(PathBuf, ChatMessage)> {
    let text: String = text.trim().chars().take(MAX_CHAT_CHARS).collect();
    if text.is_empty() {
        anyhow::bail!("boş mesaj gönderilemez");
    }
    let msg = ChatMessage { id: format!("{:016x}", rand::random::<u64>()), from: me, at, text };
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
    let removed: HashSet<[u8; 32]> = list(&root.join("removed")).iter().filter_map(|(n, _)| unhex(n)).collect();
    let mut members: Vec<Member> = list(&root.join("members"))
        .into_iter()
        .filter_map(|(n, p)| {
            let node = unhex(n.strip_suffix(".json")?)?;
            let mut m: Member = first_json(&p)?;
            m.node = node;
            Some(m)
        })
        .filter(|m| !removed.contains(&m.node))
        .collect();
    members.sort_by_key(|m| (m.joined_at, m.node));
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
    TeamView { name, members, removed, folders }
}

/// Son `limit` mesaj, zamana göre sıralı.
pub fn read_chat(root: &Path, limit: usize) -> Vec<ChatMessage> {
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
    all.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    let skip = all.len().saturating_sub(limit);
    all.split_off(skip)
}
