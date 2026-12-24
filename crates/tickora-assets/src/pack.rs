use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use tickora_core::hash::StateHasher;

use crate::error::{AssetError, Problem};
use crate::path::AssetPath;
use crate::set::AssetSet;
use crate::source::{AssetSource, Found, is_below};

pub const MAGIC: [u8; 8] = *b"TICKPACK";
pub const VERSION: u32 = 1;
pub const HEADER_BYTES: usize = 32;
const CHECKSUM_AT: usize = 24;
const LABEL: &str = "asset pack";
const ASSET_ENDINGS: [&str; 3] = [".glb", ".png", ".wav"];

#[derive(Clone, Debug)]
pub struct Pack {
    bytes: Cow<'static, [u8]>,
    files: BTreeMap<AssetPath, Range<usize>>,
}

impl Pack {
    pub fn parse(bytes: impl Into<Cow<'static, [u8]>>) -> Result<Pack, AssetError> {
        let bytes = bytes.into();
        let files = read_index(&bytes).map_err(|reason| AssetError::malformed(LABEL, reason))?;
        Ok(Pack { bytes, files })
    }

    pub fn files(&self) -> impl Iterator<Item = (&AssetPath, &[u8])> {
        self.files
            .iter()
            .map(|(path, range)| (path, &self.bytes[range.clone()]))
    }

    pub fn checksum(&self) -> u64 {
        checksum(&self.bytes)
    }
}

impl AssetSource for Pack {
    fn label(&self) -> String {
        LABEL.to_string()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        self.files
            .get(file)
            .map(|range| Cow::Borrowed(&self.bytes[range.clone()]))
            .ok_or_else(|| AssetError::new(file, Problem::Missing, "does not exist"))
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        Ok(self
            .files
            .keys()
            .filter(|path| path.folder() == folder)
            .cloned()
            .collect())
    }

    fn find(&self, folder: &str) -> Found {
        let files = self.files.keys().filter(|path| is_below(path, folder));
        Found {
            files: files.cloned().collect(),
            unusable: Vec::new(),
        }
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(&bytes[..CHECKSUM_AT]);
    hasher.write_bytes(&bytes[HEADER_BYTES..]);
    hasher.finish()
}

fn read_index(bytes: &[u8]) -> Result<BTreeMap<AssetPath, Range<usize>>, String> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.take(MAGIC.len())? != MAGIC {
        return Err("does not start like an asset pack".to_string());
    }
    let version = u32::from_le_bytes(reader.array()?);
    if version != VERSION {
        return Err(format!(
            "is version {version}, this build reads version {VERSION}"
        ));
    }
    let count = u32::from_le_bytes(reader.array()?);
    let declared = u64::from_le_bytes(reader.array()?);
    if declared != bytes.len() as u64 {
        return Err(format!(
            "holds {} bytes where its header declares {declared}",
            bytes.len()
        ));
    }
    let expected = u64::from_le_bytes(reader.array()?);
    let found = checksum(bytes);
    if found != expected {
        return Err(format!(
            "has checksum {found:016x} where its header declares {expected:016x}"
        ));
    }
    let mut sizes: Vec<(AssetPath, usize)> = Vec::new();
    for _ in 0..count {
        let length = usize::from(u16::from_le_bytes(reader.array()?));
        let text = std::str::from_utf8(reader.take(length)?)
            .map_err(|_| "has a file name that is not UTF-8".to_string())?;
        let path = AssetPath::new(text)?;
        if sizes.last().is_some_and(|(before, _)| *before >= path) {
            return Err(format!("lists {path} out of order"));
        }
        let size = usize::try_from(u64::from_le_bytes(reader.array()?))
            .map_err(|_| format!("declares an impossible size for {path}"))?;
        sizes.push((path, size));
    }
    let mut files = BTreeMap::new();
    for (path, size) in sizes {
        let start = reader.at;
        reader.take(size)?;
        files.insert(path, start..reader.at);
    }
    if reader.at != bytes.len() {
        return Err(format!(
            "has {} bytes after its last file",
            bytes.len() - reader.at
        ));
    }
    Ok(files)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let taken = self
            .at
            .checked_add(count)
            .and_then(|end| self.bytes.get(self.at..end))
            .ok_or_else(|| format!("ends early, at byte {}", self.bytes.len()))?;
        self.at += count;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
}

pub fn write(files: &BTreeMap<AssetPath, Vec<u8>>) -> Result<Vec<u8>, AssetError> {
    let count = u32::try_from(files.len())
        .map_err(|_| AssetError::malformed(LABEL, "has too many files"))?;
    let mut body = Vec::new();
    for (path, bytes) in files {
        let length = u16::try_from(path.as_str().len())
            .map_err(|_| AssetError::new(path, Problem::BadPath, "has too long a name"))?;
        body.extend_from_slice(&length.to_le_bytes());
        body.extend_from_slice(path.as_str().as_bytes());
        body.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    }
    for bytes in files.values() {
        body.extend_from_slice(bytes);
    }
    let mut out = Vec::with_capacity(HEADER_BYTES + body.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&((HEADER_BYTES + body.len()) as u64).to_le_bytes());
    out.extend_from_slice(&[0; HEADER_BYTES - CHECKSUM_AT]);
    out.extend_from_slice(&body);
    let sum = checksum(&out);
    out[CHECKSUM_AT..HEADER_BYTES].copy_from_slice(&sum.to_le_bytes());
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct Built {
    pub bytes: Vec<u8>,
    pub set: AssetSet,
    pub unlisted: Vec<AssetPath>,
}

pub fn build(source: &dyn AssetSource) -> Result<Built, AssetError> {
    let recorder = Recorder {
        source,
        files: RefCell::default(),
    };
    let set = AssetSet::load(&recorder)?;
    let files = recorder.files.into_inner();
    let folders: BTreeSet<&str> = files.keys().map(AssetPath::folder).collect();
    let mut unlisted = Vec::new();
    for folder in folders {
        unlisted.extend(source.list(folder)?.into_iter().filter(|path| {
            let asset = ASSET_ENDINGS
                .iter()
                .any(|ending| path.as_str().ends_with(ending));
            asset && !files.contains_key(path)
        }));
    }
    Ok(Built {
        bytes: write(&files)?,
        set,
        unlisted,
    })
}

struct Recorder<'a> {
    source: &'a dyn AssetSource,
    files: RefCell<BTreeMap<AssetPath, Vec<u8>>>,
}

impl AssetSource for Recorder<'_> {
    fn label(&self) -> String {
        self.source.label()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        let bytes = self.source.read(file)?;
        self.files.borrow_mut().insert(file.clone(), bytes.to_vec());
        Ok(bytes)
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        self.source.list(folder)
    }

    fn find(&self, folder: &str) -> Found {
        self.source.find(folder)
    }
}
