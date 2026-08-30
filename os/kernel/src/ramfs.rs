//! Tiny in-kernel ramfs for early bring-up (capability-shaped later).
//! Paths are stored as full strings (`a`, `a/b`); parents must be dirs.

const MAX_FILES: usize = 16;
const MAX_NAME: usize = 24;
const MAX_BYTES: usize = 512;

#[derive(Clone, Copy)]
struct File {
    used: bool,
    is_dir: bool,
    name: [u8; MAX_NAME],
    name_len: usize,
    data: [u8; MAX_BYTES],
    len: usize,
}

impl File {
    const fn empty() -> Self {
        Self {
            used: false,
            is_dir: false,
            name: [0; MAX_NAME],
            name_len: 0,
            data: [0; MAX_BYTES],
            len: 0,
        }
    }
}

/// Fixed-capacity ramfs.
pub struct RamFs {
    files: [File; MAX_FILES],
    cwd: [u8; MAX_NAME],
    cwd_len: usize,
}

impl RamFs {
    pub const fn new() -> Self {
        Self {
            files: [File::empty(); MAX_FILES],
            cwd: [0; MAX_NAME],
            cwd_len: 0,
        }
    }

    /// Current working directory path without leading `/` (empty = root).
    pub fn cwd(&self) -> &str {
        core::str::from_utf8(&self.cwd[..self.cwd_len]).unwrap_or("")
    }

    /// Resolve `path` (absolute if starts with `/`, else relative to cwd) into `buf`.
    pub fn resolve_into<'a>(
        &self,
        path: &str,
        buf: &'a mut [u8; MAX_NAME],
    ) -> Result<&'a str, &'static str> {
        let path = path.trim();
        let absolute = path.starts_with('/');
        let path = trim_slashes(path);
        let mut len = 0usize;
        if !absolute {
            len = self.cwd_len;
            buf[..len].copy_from_slice(&self.cwd[..len]);
        }
        if path.is_empty() {
            return core::str::from_utf8(&buf[..len]).map_err(|_| "bad name");
        }
        for comp in path.split('/') {
            if comp.is_empty() || comp == "." {
                continue;
            }
            if comp == ".." {
                if let Some(i) = buf[..len].iter().rposition(|&b| b == b'/') {
                    len = i;
                } else {
                    len = 0;
                }
                continue;
            }
            if !comp.bytes().all(|b| b != 0) {
                return Err("bad name");
            }
            let need = if len == 0 {
                comp.len()
            } else {
                len + 1 + comp.len()
            };
            if need > MAX_NAME {
                return Err("too long");
            }
            if len > 0 {
                buf[len] = b'/';
                len += 1;
            }
            buf[len..len + comp.len()].copy_from_slice(comp.as_bytes());
            len += comp.len();
        }
        core::str::from_utf8(&buf[..len]).map_err(|_| "bad name")
    }

    /// Change cwd to a directory (`.` / `..` / relative / absolute supported).
    pub fn chdir(&mut self, path: &str) -> Result<(), &'static str> {
        let mut buf = [0u8; MAX_NAME];
        let resolved = self.resolve_into(path, &mut buf)?;
        if resolved.is_empty() {
            self.cwd_len = 0;
            return Ok(());
        }
        if !self.is_dir(resolved) {
            return Err("not a dir");
        }
        self.cwd_len = resolved.len();
        self.cwd[..self.cwd_len].copy_from_slice(resolved.as_bytes());
        Ok(())
    }

    fn alloc_slot(&mut self) -> Result<usize, &'static str> {
        self.files
            .iter()
            .position(|f| !f.used)
            .ok_or("ramfs full")
    }

    fn put_entry(&mut self, name: &str, is_dir: bool, contents: &[u8]) -> Result<usize, &'static str> {
        if name.is_empty() || name.len() > MAX_NAME {
            return Err("bad name");
        }
        if contents.len() > MAX_BYTES {
            return Err("too large");
        }
        if self.find(name).is_some() {
            return Err("exists");
        }
        let slot = self.alloc_slot()?;
        let f = &mut self.files[slot];
        f.used = true;
        f.is_dir = is_dir;
        f.name_len = name.len();
        f.name[..name.len()].copy_from_slice(name.as_bytes());
        f.len = contents.len();
        if !contents.is_empty() {
            f.data[..contents.len()].copy_from_slice(contents);
        }
        Ok(slot)
    }

    pub fn create(&mut self, name: &str, contents: &[u8]) -> Result<usize, &'static str> {
        if let Some(parent) = parent_path(name) {
            if !self.is_dir(parent) {
                return Err("no parent");
            }
        }
        self.put_entry(name, false, contents)
    }

    /// Create directory at `path`, creating missing parent dirs (`a/b` → `a` then `a/b`).
    pub fn mkdir(&mut self, path: &str) -> Result<usize, &'static str> {
        let path = trim_slashes(path);
        if path.is_empty() || path.len() > MAX_NAME {
            return Err("bad name");
        }
        let bytes = path.as_bytes();
        let mut end = 0usize;
        let mut last = 0usize;
        while end < bytes.len() {
            while end < bytes.len() && bytes[end] != b'/' {
                end += 1;
            }
            let prefix = core::str::from_utf8(&bytes[..end]).map_err(|_| "bad name")?;
            if prefix.is_empty() {
                return Err("bad name");
            }
            if let Some(id) = self.find(prefix) {
                if !self.files[id].is_dir {
                    return Err("not a dir");
                }
                last = id;
            } else {
                last = self.put_entry(prefix, true, &[])?;
            }
            if end == bytes.len() {
                break;
            }
            end += 1; // skip '/'
        }
        Ok(last)
    }

    pub fn is_dir(&self, name: &str) -> bool {
        self.find(name)
            .map(|i| self.files[i].is_dir)
            .unwrap_or(false)
    }

    pub fn dir_count(&self) -> usize {
        self.files.iter().filter(|f| f.used && f.is_dir).count()
    }

    /// Remove a file or empty dir by name (does not cascade children).
    pub fn remove(&mut self, name: &str) -> Result<(), &'static str> {
        let id = self.find(name).ok_or("missing")?;
        self.files[id] = File::empty();
        Ok(())
    }

    /// Overwrite file contents (must exist, not a dir).
    pub fn write(&mut self, name: &str, contents: &[u8]) -> Result<(), &'static str> {
        let id = self.find(name).ok_or("missing")?;
        let f = &mut self.files[id];
        if f.is_dir {
            return Err("is dir");
        }
        if contents.len() > MAX_BYTES {
            return Err("too large");
        }
        f.len = contents.len();
        f.data[..contents.len()].copy_from_slice(contents);
        Ok(())
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|f| {
            f.used
                && f.name_len == name.len()
                && &f.name[..f.name_len] == name.as_bytes()
        })
    }

    pub fn read(&self, id: usize, buf: &mut [u8]) -> Result<usize, &'static str> {
        let f = self.files.get(id).ok_or("bad id")?;
        if !f.used {
            return Err("missing");
        }
        let n = core::cmp::min(buf.len(), f.len);
        buf[..n].copy_from_slice(&f.data[..n]);
        Ok(n)
    }

    pub fn file_count(&self) -> usize {
        self.files.iter().filter(|f| f.used).count()
    }

    /// Call `f(name, is_dir)` for each used entry.
    pub fn for_each_entry(&self, mut f: impl FnMut(&str, bool)) {
        for file in &self.files {
            if file.used {
                if let Ok(name) = core::str::from_utf8(&file.name[..file.name_len]) {
                    f(name, file.is_dir);
                }
            }
        }
    }

    /// Call `f(name)` for each used file (order = slot order).
    pub fn for_each_name(&self, mut f: impl FnMut(&str)) {
        self.for_each_entry(|name, _| f(name));
    }

    /// Read file by name into `buf`; returns bytes copied.
    pub fn read_name(&self, name: &str, buf: &mut [u8]) -> Result<usize, &'static str> {
        let id = self.find(name).ok_or("missing")?;
        self.read(id, buf)
    }

    /// Read entire file by name into a Vec (requires alloc, but available when
    //  `alloc` feature is enabled, otherwise use with a pre-allocated buffer).
    /// Returns the file contents, or error if not found.
    #[cfg(feature = "alloc")]
    pub fn read_file(&self, name: &str) -> Result<Vec<u8>, &'static str> {
        let id = self.find(name).ok_or("missing")?;
        let mut buf = vec![0u8; self.files[id].len];
        self.read(id, &mut buf)?;
        Ok(buf)
    }

    /// Convenience: read file contents by name into a fixed-size buffer.
    /// Returns `Ok(len)` bytes copied, or error. Caller must ensure buffer
    /// is at least `MAX_BYTES` large.
    pub fn read_into(&self, name: &str, buf: &mut [u8]) -> Result<usize, &'static str> {
        let id = self.find(name).ok_or("missing")?;
        self.read(id, buf)
    }
}

fn trim_slashes(path: &str) -> &str {
    path.trim_matches('/')
}

fn parent_path(name: &str) -> Option<&str> {
    let name = trim_slashes(name);
    name.rfind('/').map(|i| &name[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_read_roundtrip() {
        let mut fs = RamFs::new();
        let id = fs.create("hello.txt", b"Valknut").unwrap();
        let mut buf = [0u8; 16];
        let n = fs.read(id, &mut buf).unwrap();
        assert_eq!(&buf[..n], b"Valknut");
        assert_eq!(fs.file_count(), 1);
    }

    #[test]
    fn list_and_read_name() {
        let mut fs = RamFs::new();
        fs.create("ok.txt", b"Valknut").unwrap();
        fs.create("blk0", b"ValknutBlk").unwrap();
        let mut i = 0;
        fs.for_each_name(|_| i += 1);
        assert_eq!(i, 2);
        let mut buf = [0u8; 16];
        assert_eq!(fs.read_name("ok.txt", &mut buf).unwrap(), 7);
    }

    #[test]
    fn mkdir_marks_dir() {
        let mut fs = RamFs::new();
        fs.mkdir("tmp").unwrap();
        assert!(fs.is_dir("tmp"));
        assert_eq!(fs.dir_count(), 1);
    }

    #[test]
    fn mkdir_nested() {
        let mut fs = RamFs::new();
        fs.mkdir("a/b").unwrap();
        assert!(fs.is_dir("a"));
        assert!(fs.is_dir("a/b"));
        assert_eq!(fs.dir_count(), 2);
        fs.create("a/b/f.txt", b"x").unwrap();
        assert!(fs.find("a/b/f.txt").is_some());
    }

    #[test]
    fn chdir_relative() {
        let mut fs = RamFs::new();
        fs.mkdir("a/b").unwrap();
        fs.chdir("a").unwrap();
        assert_eq!(fs.cwd(), "a");
        fs.chdir("b").unwrap();
        assert_eq!(fs.cwd(), "a/b");
        fs.chdir("..").unwrap();
        assert_eq!(fs.cwd(), "a");
        fs.chdir("/").unwrap();
        assert_eq!(fs.cwd(), "");
    }
}
