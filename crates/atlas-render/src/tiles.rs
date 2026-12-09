//! 本地 XYZ 瓦片底图。
//!
//! 目录按标准金字塔摆放（和 QGIS、奥维、各种切片下载器一致）：
//!
//! ```text
//! <dir>/<z>/<x>/<y>.png
//! <dir>/<z>/<x>/<y>.jpg
//! ```
//!
//! 只读本地文件，不发网络请求：管线沿线的高后果区图多半在无网环境出，而且
//! 在线瓦片服务基本都要密钥。用户拿下载器把瓦片备到本地再用。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atlas_core::BBox;

/// 解码后的一张贴图。RGB8，行优先。
pub struct TileImg {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

/// 一张贴图 + 它在地面上的位置（归一化 Mercator）。
pub struct TilePiece {
    pub bbox: BBox,
    pub img: Arc<TileImg>,
}

/// 解码缓存。缺图也缓存（`None`），否则每次绘制都要 stat 一遍磁盘。
type TileCache = Mutex<HashMap<(u32, u32), Option<Arc<TileImg>>>>;

/// 一个缩放级下的瓦片目录，带解码缓存。
///
/// 每帧都重新解 PNG 太慢（1080p 下一屏可能几十张），所以缓存解码结果；
/// 用 `Mutex` 而不是 `RefCell`，因为导出跑在另一个线程上，`ComposeInput`
/// 要能跨线程共享。
pub struct TileSet {
    pub dir: PathBuf,
    pub z: u8,
    cache: TileCache,
}

impl TileSet {
    pub fn new(dir: impl Into<PathBuf>, z: u8) -> Self {
        Self {
            dir: dir.into(),
            z,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// 覆盖 `extent` 的所有瓦片。缺图静默跳过 —— 边缘缺一两张是常态，
    /// 报错反而打断出图。
    pub fn pieces(&self, extent: &BBox) -> Vec<TilePiece> {
        if !extent.is_valid() {
            return Vec::new();
        }
        let n = f64::from(1u32 << self.z.min(24));
        // 归一化坐标 → 瓦片行列
        let tx0 = (extent.min_x.clamp(0.0, 1.0) * n).floor() as i64;
        let tx1 = (extent.max_x.clamp(0.0, 1.0) * n).floor() as i64;
        let ty0 = (extent.min_y.clamp(0.0, 1.0) * n).floor() as i64;
        let ty1 = (extent.max_y.clamp(0.0, 1.0) * n).floor() as i64;
        let (cols, rows) = (tx1 - tx0 + 1, ty1 - ty0 + 1);
        // 防爆：层级选太高时一屏就是几千张，逐张解码会把界面卡死。
        // 超了就什么都不画，让用户降层级，而不是假装画了一半。
        if cols <= 0 || rows <= 0 || cols * rows > 512 {
            return Vec::new();
        }

        let mut out = Vec::new();
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if tx < 0 || ty < 0 {
                    continue;
                }
                let Some(img) = self.get(tx as u32, ty as u32) else {
                    continue;
                };
                let x0 = tx as f64 / n;
                let y0 = ty as f64 / n;
                out.push(TilePiece {
                    bbox: BBox::new(x0, y0, (tx + 1) as f64 / n, (ty + 1) as f64 / n),
                    img,
                });
            }
        }
        out
    }

    fn get(&self, x: u32, y: u32) -> Option<Arc<TileImg>> {
        if let Ok(cache) = self.cache.lock()
            && let Some(hit) = cache.get(&(x, y))
        {
            return hit.clone();
        }
        let img = self.load(x, y).map(Arc::new);
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert((x, y), img.clone());
        }
        img
    }

    fn load(&self, x: u32, y: u32) -> Option<TileImg> {
        let base = self.dir.join(self.z.to_string()).join(x.to_string());
        for ext in ["png", "jpg", "jpeg", "webp"] {
            let p = base.join(format!("{y}.{ext}"));
            if !p.is_file() {
                continue;
            }
            if let Some(img) = decode(&p) {
                return Some(img);
            }
        }
        None
    }

    /// 目录里实际有哪几层。给界面做提示，避免用户把 z 填成目录里没有的层级。
    pub fn zoom_levels(dir: &Path) -> Vec<u8> {
        let mut levels = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if let Some(name) = e.file_name().to_str()
                    && let Ok(z) = name.parse::<u8>()
                    && e.path().is_dir()
                {
                    levels.push(z);
                }
            }
        }
        levels.sort_unstable();
        levels
    }
}

/// 在目录已有的层级里，挑一个"够细又不至于一屏几百张"的。
///
/// 判据是整幅数据在该层占多少张瓦片：超过 `budget` 就降一级。用户随时可以
/// 在界面上改，这里只是别让他一打开就看到空白。
pub fn best_zoom(levels: &[u8], extent: &BBox, budget: i64) -> u8 {
    if levels.is_empty() {
        return 0;
    }
    let area = (extent.width() * extent.height()).max(1e-12);
    let mut chosen = levels[0];
    for &z in levels {
        let n = f64::from(1u32 << z.min(24));
        // 覆盖整幅数据要多少张：面积比 × 总瓦片数
        let count = (area * n * n) as i64;
        if count <= budget {
            chosen = z;
        } else {
            break;
        }
    }
    chosen
}

fn decode(path: &Path) -> Option<TileImg> {
    let img = image::open(path).ok()?.to_rgb8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some(TileImg {
        w,
        h,
        rgb: img.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_skip_missing_tiles() {
        // 目录是空的：不 panic，返回空表
        let set = TileSet::new("不存在的目录", 3);
        assert!(set.pieces(&BBox::new(0.75, 0.4, 0.76, 0.41)).is_empty());
    }

    #[test]
    fn huge_zoom_does_not_explode() {
        // 同一块小范围在 z=24 下会覆盖上百张瓦片，必须被上限挡掉
        let set = TileSet::new("不存在的目录", 24);
        assert!(set.pieces(&BBox::new(0.0, 0.0, 1.0, 1.0)).is_empty());
    }

    #[test]
    fn zoom_levels_reads_numeric_dirs() {
        let dir = std::env::temp_dir().join("rustatlas_tiles_z");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("3")).unwrap();
        std::fs::create_dir_all(dir.join("10")).unwrap();
        std::fs::create_dir_all(dir.join("缓存")).unwrap();
        assert_eq!(TileSet::zoom_levels(&dir), vec![3, 10]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
